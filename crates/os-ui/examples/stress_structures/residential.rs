use super::*;
use early_studies::rectangular_post;
use os_core::Error;
use std::collections::BTreeMap;

// Opening offsets are measured from the first endpoint of each wall.
type Aperture<'a> = (&'a str, f64, Id);

struct House<'a> {
    a: &'a mut Assembly,
    level: Id,
    head: f64,
    shell: Id,
    plaster: Id,
    oak: Id,
    metal: Id,
    glass: Id,
    stone: Id,
    cloth: Id,
    ceramic: Id,
    door: Id,
    entry: Id,
    garden: Id,
    sash: Id,
    picture: Id,
    high: Id,
    narrow: Id,
    types: BTreeMap<(String, [u64; 3], Id), Id>,
}

pub(super) fn lime_court(a: &mut Assembly, ground: Id) -> Result<()> {
    let mut h = House::new(
        a,
        ground,
        ("Limewashed masonry", [229, 217, 188], 1950.0),
        ("Oiled cedar", [166, 115, 72]),
        ("Bronze joinery", [91, 76, 60]),
    );
    let clay = h.a.material("Terracotta coping", 2050.0, [183, 99, 66]);
    let gravel = h.a.material("Garden gravel", 1680.0, [162, 151, 119]);
    let roof = h.a.material("Warm mineral roof", 1750.0, [201, 190, 163]);
    // Open south edge; the slab, walls and roof all follow the U around the garden.
    let footprint = |outer: f64, inner: f64| {
        vec![
            p(-outer, -outer),
            p(5.30 + inner, -outer),
            p(5.30 + inner, 5.80 - inner),
            p(9.90 - inner, 5.80 - inner),
            p(9.90 - inner, -outer),
            p(14.40 + outer, -outer),
            p(14.40 + outer, 11.00 + outer),
            p(-outer, 11.00 + outer),
        ]
    };
    h.a.layer(
        "Continuous limestone house floor",
        ground,
        footprint(0.12, 0.12),
        vec![],
        h.stone,
        (0.0, 0.24),
    );
    h.wall(
        "West garden wing",
        [0., 0.],
        [0., 11.],
        true,
        &[
            ("West bedroom casement", 1.28, h.sash),
            ("Guest casement", 5.30, h.sash),
            ("Bath light", 9.13, h.high),
        ],
    );
    h.wall(
        "North living wall",
        [0., 11.],
        [14.4, 11.],
        true,
        &[
            ("Living north light", 4.68, h.picture),
            ("Dining north light", 9.83, h.picture),
        ],
    );
    h.wall(
        "East kitchen wing",
        [14.4, 0.],
        [14.4, 11.],
        true,
        &[
            ("Kitchen casement", 2.22, h.sash),
            ("Dining east light", 7.41, h.picture),
        ],
    );
    h.wall(
        "Entry front",
        [0., 0.],
        [5.30, 0.],
        true,
        &[
            ("Primary south light", 0.81, h.sash),
            ("Entry", 4.00, h.entry),
        ],
    );
    h.wall(
        "Kitchen front",
        [9.9, 0.],
        [14.4, 0.],
        true,
        &[("Kitchen south light", 1.02, h.picture)],
    );
    h.wall(
        "West passage to court",
        [5.30, 0.],
        [5.30, 5.80],
        true,
        &[("Passage garden light", 1.43, h.picture)],
    );
    h.wall(
        "Dining edge of court",
        [5.30, 5.80],
        [9.90, 5.80],
        true,
        &[("Living garden doors", 1.38, h.garden)],
    );
    h.wall(
        "Kitchen edge of court",
        [9.90, 0.],
        [9.90, 5.80],
        true,
        &[("Kitchen garden doors", 1.98, h.garden)],
    );
    h.wall(
        "Night wing spine",
        [3.75, 0.],
        [3.75, 11.],
        false,
        &[
            ("Primary bedroom door", 0.72, h.door),
            ("Guest bedroom door", 4.65, h.door),
            ("Bathroom door", 9.35, h.door),
        ],
    );
    h.wall("Between bedrooms", [0., 4.], [3.75, 4.], false, &[]);
    h.wall("Bath partition", [0., 8.], [3.75, 8.], false, &[]);
    h.divide([3.75, 5.8], [5.30, 5.8]);
    h.divide([9.9, 5.8], [14.4, 5.8]);
    h.rooms(&[
        ("01", "Entry passage", 4.45, 2.25),
        ("02", "Living and dining", 8.31, 8.61),
        ("03", "Kitchen", 12.05, 3.73),
        ("04", "Primary bedroom", 1.80, 2.22),
        ("05", "Guest bedroom", 1.76, 6.15),
        ("06", "Bathroom", 2.19, 9.64),
    ])?;
    h.flat(
        "Garden house roof",
        footprint(0.21, 0.20),
        vec![],
        2.99,
        0.19,
        roof,
    );
    // A slim fired-clay edge follows both wings into the court.
    for (i, b) in [
        [-0.21, -0.21, 5.50, -0.07],
        [9.70, -0.21, 14.61, -0.07],
        [-0.21, 11.07, 14.61, 11.21],
        [-0.21, -0.07, -0.07, 11.07],
        [14.47, -0.07, 14.61, 11.07],
        [5.36, -0.07, 5.50, 5.60],
        [9.70, -0.07, 9.84, 5.60],
        [5.36, 5.60, 9.84, 5.74],
    ]
    .into_iter()
    .enumerate()
    {
        h.floor(
            &format!("Terracotta roof edge {}", i + 1),
            b,
            clay,
            3.09,
            0.10,
        );
    }
    h.floor(
        "Court paving",
        [5.42, -0.12, 9.78, 5.68],
        h.stone,
        -0.015,
        0.16,
    );
    h.floor(
        "Entrance walk",
        [3.76, -2.16, 5.36, -0.12],
        h.stone,
        -0.02,
        0.14,
    );
    h.a.layer(
        "Court planting trough",
        ground,
        rectangle(7.88, 0.51, 9.14, 2.61),
        vec![rectangle(8.00, 0.63, 9.02, 2.49)],
        clay,
        (0.355, 0.37),
    );
    h.floor(
        "Court gravel bed",
        [8.0, 0.63, 9.02, 2.49],
        gravel,
        0.28,
        0.295,
    );
    for x in [5.60, 9.60] {
        h.post(
            &format!("Pergola post {x}"),
            x,
            3.63,
            -0.015,
            2.355,
            0.13,
            h.oak,
        );
    }
    for y in [3.63, 5.70] {
        h.fit(
            &format!("Pergola ledger {y}"),
            "Pergola ledger",
            [7.60, y, 2.34],
            [4.36, 0.16, 0.20],
            h.oak,
        );
    }
    for i in 0..14 {
        let x = 5.53 + 0.32 * f64::from(i);
        h.fit(
            &format!("Pergola rafter {}", i + 1),
            "Pergola rafter",
            [x, 4.63, 2.54],
            [0.105, 2.20, 0.15],
            h.oak,
        );
    }
    h.bed("Primary", 1.72, 2.55, 1.62);
    h.bed("Guest", 1.54, 6.58, 1.18);
    h.bath(0.29, 8.20);
    h.basin(0.62, 10.55);
    h.kitchen(12.16, 0.52);
    h.fit(
        "Kitchen / island",
        "Kitchen island",
        [12.34, 3.22, 0.0],
        [0.90, 1.85, 0.90],
        h.oak,
    );
    h.sofa(6.0, 9.95, [6.0, 8.87]);
    h.table(11.54, 8.43);
    Ok(())
}

pub(super) fn lantern_stair(a: &mut Assembly, ground: Id, building: Id) -> Result<()> {
    let mut h = House::new(
        a,
        ground,
        ("Umber brick", [178, 96, 70], 1920.0),
        ("White oak", [184, 146, 99]),
        ("Blackened steel", [73, 82, 81]),
    );
    let zinc = h.a.material("Blue-grey zinc", 7150.0, [115, 140, 147]);
    let upper = h.level("Bedroom floor", building, 3.04);
    h.floor(
        "Ground floor",
        [-0.12, -0.12, 6.52, 13.32],
        h.oak,
        0.0,
        0.24,
    );
    h.wall(
        "Street front",
        [0., 0.],
        [6.4, 0.],
        true,
        &[
            ("Street picture light", 0.56, h.picture),
            ("Front door", 4.75, h.entry),
        ],
    );
    h.wall(
        "Garden front",
        [0., 13.2],
        [6.4, 13.2],
        true,
        &[
            ("Kitchen garden light", 0.58, h.sash),
            ("Dining garden doors", 3.83, h.garden),
        ],
    );
    // The living hall meets this elevation on either side of the recessed WC.
    // Separate runs give those disjoint room edges their own wall identities.
    h.wall("West living wall", [0., 0.], [0., 4.45], true, &[]);
    h.wall(
        "West powder room wall",
        [0., 4.45],
        [0., 7.08],
        true,
        &[("Powder room light", 1.06, h.high)],
    );
    h.wall("West dining wall", [0., 7.08], [0., 13.2], true, &[]);
    h.wall(
        "East ground flank",
        [6.4, 0.],
        [6.4, 13.2],
        true,
        &[("Stair side light", 5.63, h.narrow)],
    );
    h.wall("WC south", [0., 4.45], [2.04, 4.45], false, &[]);
    h.wall("WC north", [0., 7.08], [2.04, 7.08], false, &[]);
    h.wall(
        "WC passage",
        [2.04, 4.45],
        [2.04, 7.08],
        false,
        &[("Ground WC door", 0.94, h.door)],
    );
    h.divide([0., 8.92], [6.40, 8.92]);
    h.rooms(&[
        ("01", "Living hall", 2.47, 2.66),
        ("02", "Kitchen and dining", 3.16, 11.30),
        ("03", "WC", 0.97, 5.64),
    ])?;
    h.sofa(1.72, 3.37, [1.72, 2.29]);
    h.table(4.64, 11.29);
    h.kitchen(1.96, 12.69);
    h.fit(
        "WC / pan",
        "WC pan",
        [0.68, 4.97, 0.0],
        [0.43, 0.62, 0.43],
        h.ceramic,
    );
    h.basin(0.57, 6.71);
    h.floor(
        "Street stoop",
        [4.28, -1.13, 6.13, -0.12],
        h.stone,
        -0.02,
        0.16,
    );
    h.floor(
        "Garden terrace",
        [0.34, 13.32, 6.06, 15.10],
        h.stone,
        -0.025,
        0.16,
    );
    h.flat(
        "Entrance hood",
        rectangle(4.16, -1.04, 6.24, 0.06),
        vec![],
        2.51,
        0.12,
        zinc,
    );
    h.stair(
        "Oak stair",
        ground,
        upper,
        p(5.02, 4.21),
        p(5.02, 9.14),
        1.16,
        18,
    );
    h.level = upper;
    h.a.layer(
        "Bedroom floor around stair",
        upper,
        rectangle(-0.12, -0.12, 6.52, 13.32),
        vec![rectangle(4.35, 4.18, 5.69, 9.14)],
        h.oak,
        (0.0, 0.24),
    );
    h.wall(
        "Upper street front",
        [0., 0.],
        [6.4, 0.],
        true,
        &[
            ("Street light A", 0.68, h.narrow),
            ("Street light B", 2.78, h.narrow),
            ("Street light C", 4.88, h.narrow),
        ],
    );
    h.wall(
        "Upper garden front",
        [0., 13.2],
        [6.4, 13.2],
        true,
        &[
            ("Back bedroom casement", 0.91, h.sash),
            ("Garden reading light", 4.32, h.sash),
        ],
    );
    h.wall(
        "Upper west flank",
        [0., 0.],
        [0., 13.2],
        true,
        &[("Upper bath light", 5.16, h.high)],
    );
    h.wall(
        "Upper east flank",
        [6.4, 0.],
        [6.4, 13.2],
        true,
        &[("Landing casement", 7.09, h.sash)],
    );
    h.wall(
        "Front bedroom enclosure",
        [0., 3.96],
        [6.4, 3.96],
        false,
        &[("Front bedroom door", 2.82, h.door)],
    );
    h.wall(
        "Back bedroom enclosure",
        [0., 10.26],
        [6.4, 10.26],
        false,
        &[("Back bedroom door", 4.74, h.door)],
    );
    h.wall(
        "Upper bath east",
        [2.50, 3.96],
        [2.50, 7.37],
        false,
        &[("Upper bath door", 1.72, h.door)],
    );
    h.wall("Upper bath north", [0., 7.37], [2.50, 7.37], false, &[]);
    h.rooms(&[
        ("11", "Street bedroom", 2.55, 2.07),
        ("12", "Landing", 3.55, 8.50),
        ("13", "Bathroom", 1.43, 5.76),
        ("14", "Garden bedroom", 2.49, 11.67),
    ])?;
    h.bed("Street room", 1.54, 2.41, 1.58);
    h.bed("Garden room", 2.06, 11.89, 1.48);
    h.bath(0.22, 4.21);
    h.basin(0.66, 6.94);
    let glazing = FramedGlass::new(h.a, h.glass, h.metal);
    for (i, (start, end)) in [
        (p(4.30, 4.14), p(4.30, 9.13)),
        (p(5.74, 4.14), p(5.74, 9.13)),
        (p(4.30, 4.14), p(5.74, 4.14)),
    ]
    .into_iter()
    .enumerate()
    {
        glazing.screen(
            h.a,
            upper,
            format!("Landing guard {}", i + 1),
            [start, end],
            0.0,
            1.02,
        )?;
    }
    let well = rectangle(4.11, 4.00, 5.93, 9.30);
    h.flat(
        "Roof around stair lantern",
        rectangle(-0.19, -0.18, 6.59, 13.38),
        vec![well.clone()],
        3.00,
        0.20,
        zinc,
    );
    h.flat(
        "Lantern curb",
        rectangle(4.0, 3.89, 6.04, 9.41),
        vec![well],
        3.16,
        0.16,
        h.metal,
    );
    for (i, (s, e)) in [
        (p(4.05, 3.95), p(5.99, 3.95)),
        (p(5.99, 3.95), p(5.99, 9.35)),
        (p(5.99, 9.35), p(4.05, 9.35)),
        (p(4.05, 9.35), p(4.05, 3.95)),
    ]
    .into_iter()
    .enumerate()
    {
        glazing.screen(
            h.a,
            upper,
            format!("Lantern glazing {}", i + 1),
            [s, e],
            3.16,
            0.73,
        )?;
    }
    h.flat(
        "Lantern cap",
        rectangle(3.83, 3.71, 6.21, 9.59),
        vec![],
        4.03,
        0.14,
        zinc,
    );
    h.flat(
        "Street window eyebrow",
        rectangle(0.38, -0.59, 5.99, 0.03),
        vec![],
        2.46,
        0.12,
        h.stone,
    );
    for x in [0.58, 2.68, 4.78] {
        h.fit(
            &format!("Street reveal {x}"),
            "Brick reveal",
            [x, -0.235, 0.43],
            [0.14, 0.25, 1.91],
            h.shell,
        );
    }
    Ok(())
}

pub(super) fn reedbank(a: &mut Assembly, ground: Id, building: Id) -> Result<()> {
    let mut h = House::new(
        a,
        ground,
        ("Weathered cedar", [136, 127, 102], 550.0),
        ("Honey larch", [182, 134, 82]),
        ("Oxide steel", [92, 74, 59]),
    );
    let zinc = h.a.material("Folded zinc", 7140.0, [113, 142, 146]);
    let ballast = h.a.material("River gravel", 1600.0, [165, 158, 133]);
    let level = h.level("Cabin floor", building, 1.26);
    h.floor(
        "Gravel beneath the house",
        [-0.44, -2.53, 11.84, 5.78],
        ballast,
        0.0,
        0.16,
    );
    h.floor(
        "Arrival path",
        [-4.10, -1.79, -0.44, -0.49],
        h.stone,
        0.0,
        0.16,
    );
    let xs = [0.42, 3.82, 7.54, 10.98];
    for x in xs {
        for y in [-2.01, 0.22, 5.10] {
            h.post(&format!("Pier {x} {y}"), x, y, 0.0, 0.86, 0.26, h.stone);
        }
    }
    for y in [-2.01, 0.22, 5.10] {
        h.floor(
            &format!("Long bearer {y}"),
            [-0.12, y - 0.10, 11.52, y + 0.10],
            h.oak,
            1.04,
            0.18,
        );
    }
    h.stair(
        "Boardwalk stair",
        ground,
        level,
        p(-2.44, -1.16),
        p(-0.12, -1.16),
        1.12,
        7,
    );
    h.level = level;
    h.head = 2.64;
    h.floor("Cabin floor", [-0.12, -0.12, 11.52, 5.52], h.oak, 0.0, 0.22);
    h.floor(
        "River veranda",
        [-0.12, -2.35, 11.52, -0.12],
        h.oak,
        0.0,
        0.22,
    );
    h.wall(
        "Veranda wall",
        [0., 0.],
        [11.4, 0.],
        true,
        &[
            ("Bed veranda casement", 0.61, h.sash),
            ("Studio light", 3.98, h.sash),
            ("Veranda doors", 7.54, h.garden),
        ],
    );
    h.wall(
        "Back wall",
        [0., 5.4],
        [11.4, 5.4],
        true,
        &[
            ("Bed north light", 1.01, h.sash),
            ("Bath privacy light", 4.26, h.high),
            ("Galley light", 7.65, h.picture),
        ],
    );
    h.wall(
        "West end",
        [0., 0.],
        [0., 5.4],
        true,
        &[("Bed end light", 2.01, h.sash)],
    );
    h.wall(
        "River end",
        [11.4, 0.],
        [11.4, 5.4],
        true,
        &[("Writing room picture light", 1.28, h.picture)],
    );
    h.wall(
        "Bedroom partition",
        [3.62, 0.],
        [3.62, 5.4],
        false,
        &[("Cabin bedroom door", 0.50, h.door)],
    );
    h.wall(
        "Bath east",
        [6.02, 2.56],
        [6.02, 5.4],
        false,
        &[("Cabin bathroom door", 0.48, h.door)],
    );
    h.wall("Bath south", [3.62, 2.56], [6.02, 2.56], false, &[]);
    h.rooms(&[
        ("01", "Bedroom", 1.83, 2.46),
        ("02", "Bathroom", 4.84, 4.30),
        ("03", "Living and galley", 8.22, 2.68),
    ])?;
    h.bed("Cabin", 1.78, 3.48, 1.59);
    h.bath(3.81, 4.29);
    h.basin(4.13, 2.91);
    h.sofa(5.09, 2.03, [6.63, 2.34]);
    h.kitchen(8.81, 4.91);
    h.table(8.05, 2.35);
    h.fit(
        "Studio / writing desk",
        "Window desk",
        [10.93, 2.72, 0.72],
        [0.54, 1.70, 0.055],
        h.oak,
    );
    for y in [2.09, 3.35] {
        h.fit(
            &format!("Studio / desk cheek {y}"),
            "Desk cheek",
            [10.93, y, 0.0],
            [0.48, 0.06, 0.72],
            h.oak,
        );
    }
    h.fit(
        "Studio / stool",
        "Writing stool",
        [10.22, 2.75, 0.0],
        [0.38, 0.38, 0.45],
        h.oak,
    );
    h.flat(
        "Insulated cabin lid",
        rectangle(-0.16, -0.16, 11.56, 5.56),
        vec![],
        2.80,
        0.16,
        h.shell,
    );
    let front = RoofPlane {
        level,
        origin: p(0.0, 1.35),
        elevation: 4.00,
        gradient: p(0.0, 0.30),
    };
    let back = RoofPlane {
        level,
        origin: p(0.0, 1.35),
        elevation: 4.00,
        gradient: p(0.0, -0.19),
    };
    for (label, plane, y0, y1) in [
        ("veranda", &front, -2.79, 1.35),
        ("land", &back, 1.35, 5.91),
    ] {
        plane.panel(
            h.a,
            &format!("Fly roof / {label} pitch"),
            zinc,
            [-0.56, y0, 11.98, y1],
            vec![],
            (0.0, 0.12),
        );
        for x in xs {
            plane.panel(
                h.a,
                &format!("Fly roof / {label} rafter {x}"),
                h.oak,
                [x - 0.075, y0, x + 0.075, y1],
                vec![],
                (-0.12, 0.15),
            );
        }
        for i in 0..19 {
            let x = -0.38 + 0.67 * f64::from(i);
            plane.panel(
                h.a,
                &format!("Fly roof / {label} seam {}", i + 1),
                zinc,
                [x - 0.012, y0, x + 0.012, y1],
                vec![],
                (0.036, 0.036),
            );
        }
    }
    for x in xs {
        h.post(
            &format!("Veranda standard {x}"),
            x,
            -2.01,
            0.0,
            front.height(x, -2.01) - 0.27,
            0.14,
            h.oak,
        );
        for (y, plane) in [(0.22, &front), (5.10, &back)] {
            h.post(
                &format!("Fly roof packer {x} {y}"),
                x,
                y,
                2.80,
                plane.height(x, y) - 0.27 - 2.80,
                0.14,
                h.oak,
            );
        }
    }
    let guards = FramedGlass::new(h.a, h.glass, h.metal);
    for (i, (s, e)) in [
        (p(-0.06, -2.27), p(11.43, -2.27)),
        (p(11.43, -2.27), p(11.43, -0.16)),
        (p(-0.06, -2.27), p(-0.06, -1.77)),
        (p(-0.06, -0.55), p(-0.06, -0.16)),
    ]
    .into_iter()
    .enumerate()
    {
        guards.screen(
            h.a,
            level,
            format!("Veranda guard {}", i + 1),
            [s, e],
            0.0,
            1.02,
        )?;
    }
    Ok(())
}

impl<'a> House<'a> {
    fn new(
        a: &'a mut Assembly,
        level: Id,
        siding: (&str, [u8; 3], f64),
        timber: (&str, [u8; 3]),
        steel: (&str, [u8; 3]),
    ) -> Self {
        let shell = a.material(siding.0, siding.2, siding.1);
        let plaster = a.material("Chalk plaster", 1550.0, [232, 226, 211]);
        let oak = a.material(timber.0, 680.0, timber.1);
        let metal = a.material(steel.0, 7800.0, steel.1);
        let glass = a.material("Clear window glass", 2500.0, [159, 199, 201]);
        let stone = a.material("Honed limestone", 2450.0, [207, 191, 160]);
        let cloth = a.material("Woven linen", 390.0, [217, 208, 187]);
        let ceramic = a.material("Ivory ceramic", 2350.0, [237, 234, 219]);
        let door = a.opening_type(
            "Internal timber door",
            OpeningKind::Door,
            [0.90, 2.10, 0.0],
            WindowOperation::Fixed,
            oak,
            oak,
        );
        let entry = a.opening_type(
            "Entrance door",
            OpeningKind::Door,
            [1.04, 2.22, 0.0],
            WindowOperation::Fixed,
            oak,
            metal,
        );
        let garden_type = OpeningType::new(
            "core.opening_type",
            OpeningTypeParams {
                name: "Paired garden doors".into(),
                kind: OpeningKind::Door,
                width: 1.80,
                height: 2.28,
                sill: 0.0,
                window_operation: WindowOperation::Fixed,
                pane_position: WindowPanePosition::Center,
                family: OpeningFamily {
                    panel_material: Some(glass),
                    frame_material: Some(metal),
                    frame_width: 0.065,
                    door_leaves: DoorLeaves::Paired {
                        active_fraction: 0.5,
                    },
                    ..Default::default()
                },
            },
        );
        let garden = garden_type.id();
        a.commands.push(Command::AddOpeningType(garden_type));
        let sash = a.opening_type(
            "Bedroom casement",
            OpeningKind::Window,
            [1.48, 1.45, 0.79],
            WindowOperation::PairedCasement {
                start_fraction: 0.5,
                mullion_width: 0.055,
            },
            glass,
            metal,
        );
        let picture = a.opening_type(
            "Living picture window",
            OpeningKind::Window,
            [2.56, 1.80, 0.48],
            WindowOperation::Fixed,
            glass,
            metal,
        );
        let high = a.opening_type(
            "High privacy light",
            OpeningKind::Window,
            [0.85, 0.68, 1.55],
            WindowOperation::Fixed,
            glass,
            metal,
        );
        let narrow = a.opening_type(
            "Tall stair light",
            OpeningKind::Window,
            [0.78, 1.79, 0.48],
            WindowOperation::Casement,
            glass,
            metal,
        );
        Self {
            a,
            level,
            head: 2.80,
            shell,
            plaster,
            oak,
            metal,
            glass,
            stone,
            cloth,
            ceramic,
            door,
            entry,
            garden,
            sash,
            picture,
            high,
            narrow,
            types: BTreeMap::new(),
        }
    }
    fn wall(
        &mut self,
        name: &str,
        start: [f64; 2],
        end: [f64; 2],
        exterior: bool,
        openings: &[Aperture<'_>],
    ) {
        let path = straight(p(start[0], start[1]), p(end[0], end[1]));
        let id = if exterior {
            self.a.wall(name, self.level, path, self.head, self.shell)
        } else {
            let w = Wall::new(
                os_walls::WALL_TYPE,
                WallParams {
                    name: name.into(),
                    level: self.level,
                    path,
                    height: self.head,
                    thickness: 0.14,
                    material: Some(self.plaster),
                },
            );
            let id = w.id();
            self.a.commands.push(Command::AddWall(w));
            id
        };
        for &(mark, offset, ty) in openings {
            let state = if ty == self.entry {
                OpeningState::DoorAngle(35.0)
            } else {
                OpeningState::Default
            };
            self.a.opening(mark, id, offset, ty, state);
        }
    }
    fn divide(&mut self, start: [f64; 2], end: [f64; 2]) {
        self.a
            .commands
            .push(Command::AddRoomSeparationLine(RoomSeparationLine::new(
                "core.room_separation_line",
                RoomSeparationLineParams {
                    level: self.level,
                    start: p(start[0], start[1]),
                    end: p(end[0], end[1]),
                },
            )));
    }
    fn rooms(&mut self, labels: &[(&str, &str, f64, f64)]) -> Result<()> {
        let paths: Vec<_> = self
            .a
            .commands
            .iter()
            .filter_map(|cmd| match cmd {
                Command::AddWall(w) if w.parameters.level == self.level => {
                    Some((w.id(), w.parameters.path.clone()))
                }
                Command::AddRoomSeparationLine(s) if s.parameters.level == self.level => {
                    Some((s.id(), straight(s.parameters.start, s.parameters.end)))
                }
                _ => None,
            })
            .collect();
        let faces = os_geometry::rooms::derive_path_faces(&paths)
            .map_err(|e| Error::Invalid(format!("Residential room graph: {e:?}")))?;
        let mut occupied = std::collections::BTreeSet::new();
        for &(number, name, x, y) in labels {
            let seed = p(x, y);
            let face = faces
                .assign_seed(seed)
                .map_err(|e| Error::Invalid(format!("{name}: {e:?}")))?;
            let signature = face.key.host_signature();
            ensure(
                occupied.insert(signature.clone()),
                "Two residential rooms occupy one face",
            )?;
            let parameters = RoomParams {
                number: number.into(),
                name: name.into(),
                level: self.level,
                seed,
                boundary_signature: signature,
                floor_finish: None,
                wall_finish: None,
                ceiling_finish: None,
                floor_material: None,
                wall_material: None,
                ceiling_material: None,
            };
            parameters
                .validate()
                .map_err(|e| Error::Invalid(format!("{name}: {e}")))?;
            self.a
                .commands
                .push(Command::AddRoom(Room::new("core.room", parameters)));
        }
        Ok(())
    }
    fn floor(&mut self, name: &str, bounds: [f64; 4], mat: Id, top: f64, depth: f64) {
        let [x0, y0, x1, y1] = bounds;
        self.a.layer(
            name,
            self.level,
            rectangle(x0, y0, x1, y1),
            vec![],
            mat,
            (top, depth),
        );
    }
    fn flat(
        &mut self,
        name: &str,
        outline: Vec<Point2>,
        holes: Vec<Vec<Point2>>,
        top: f64,
        depth: f64,
        mat: Id,
    ) {
        self.a.commands.push(Command::AddRoof(Roof::new(
            "core.roof",
            RoofParams {
                name: name.into(),
                level: self.level,
                boundary: outline,
                holes,
                top_offset: top,
                thickness: depth,
                material: Some(mat),
                slope_start: p(0.0, 0.0),
                slope_end: p(0.0, 1.0),
                rise_per_run: 0.0,
            },
        )));
    }
    fn fit(&mut self, instance: &str, kind: &str, at: [f64; 3], size: [f64; 3], mat: Id) {
        let key = (kind.to_string(), size.map(f64::to_bits), mat);
        let ty = *self
            .types
            .entry(key)
            .or_insert_with(|| joinery_type(self.a, kind, size, mat));
        joinery(
            self.a,
            instance,
            self.level,
            ty,
            p(at[0], at[1]),
            at[2],
            0.0,
        );
    }
    fn post(&mut self, name: &str, x: f64, y: f64, base: f64, height: f64, width: f64, mat: Id) {
        rectangular_post(
            self.a,
            self.level,
            name.into(),
            p(x, y),
            [width, width, height],
            base,
            mat,
        );
    }
    fn bed(&mut self, name: &str, x: f64, y: f64, width: f64) {
        self.fit(
            &format!("{name} / bed base"),
            "Bed base",
            [x, y, 0.0],
            [width, 2.08, 0.28],
            self.oak,
        );
        self.fit(
            &format!("{name} / mattress"),
            "Mattress",
            [x, y, 0.28],
            [width - 0.04, 2.02, 0.20],
            self.cloth,
        );
        self.fit(
            &format!("{name} / headboard"),
            "Headboard",
            [x, y + 1.09, 0.0],
            [width + 0.06, 0.10, 0.85],
            self.oak,
        );
        let pillows = if width > 1.25 { 2 } else { 1 };
        for i in 0..pillows {
            let w = (width - 0.12) / f64::from(pillows);
            self.fit(
                &format!("{name} / pillow {}", i + 1),
                "Pillow",
                [
                    x + (f64::from(i) + 0.5 - f64::from(pillows) / 2.0) * w,
                    y + 0.72,
                    0.48,
                ],
                [w - 0.04, 0.40, 0.08],
                self.ceramic,
            );
        }
    }
    fn sofa(&mut self, x: f64, y: f64, table: [f64; 2]) {
        self.fit(
            "Living / sofa plinth",
            "Sofa plinth",
            [x, y, 0.0],
            [2.00, 0.76, 0.20],
            self.oak,
        );
        self.fit(
            "Living / cushions",
            "Sofa cushions",
            [x, y, 0.20],
            [2.12, 0.88, 0.24],
            self.cloth,
        );
        self.fit(
            "Living / back",
            "Sofa back",
            [x, y + 0.38, 0.44],
            [2.12, 0.13, 0.38],
            self.cloth,
        );
        self.fit(
            "Living / low table",
            "Occasional table",
            [table[0], table[1], 0.0],
            [0.90, 0.46, 0.32],
            self.oak,
        );
    }
    fn table(&mut self, x: f64, y: f64) {
        for dx in [-0.56, 0.56] {
            self.fit(
                &format!("Dining / trestle {dx}"),
                "Table trestle",
                [x + dx, y, 0.0],
                [0.09, 0.62, 0.71],
                self.oak,
            );
        }
        self.fit(
            "Dining / top",
            "Dining table",
            [x, y, 0.71],
            [1.62, 0.84, 0.05],
            self.oak,
        );
        for dx in [-0.45, 0.45] {
            for dy in [-0.74, 0.74] {
                self.fit(
                    &format!("Dining / stool {dx} {dy}"),
                    "Dining stool",
                    [x + dx, y + dy, 0.0],
                    [0.38, 0.38, 0.44],
                    self.oak,
                );
            }
        }
    }
    fn kitchen(&mut self, x: f64, y: f64) {
        self.fit(
            "Kitchen / base cabinets",
            "Kitchen carcase",
            [x, y, 0.0],
            [3.32, 0.63, 0.85],
            self.oak,
        );
        let top = rectangle(x - 1.70, y - 0.35, x + 1.70, y + 0.35);
        let sink = rectangle(x - 1.30, y - 0.21, x - 0.68, y + 0.21);
        self.a.layer(
            "Kitchen / counter and sink cutout",
            self.level,
            top,
            vec![sink],
            self.stone,
            (0.90, 0.05),
        );
        self.fit(
            "Kitchen / sink liner",
            "Sink base",
            [x - 0.99, y, 0.85],
            [0.62, 0.42, 0.012],
            self.metal,
        );
        self.fit(
            "Kitchen / cooktop",
            "Cooktop",
            [x + 0.91, y, 0.90],
            [0.60, 0.48, 0.018],
            self.metal,
        );
    }
    fn bath(&mut self, x: f64, y: f64) {
        self.floor(
            "Bath / shower tray",
            [x, y, x + 0.88, y + 0.90],
            self.ceramic,
            0.065,
            0.065,
        );
        self.fit(
            "Bath / shower screen",
            "Shower glass",
            [x + 0.86, y + 0.45, 0.065],
            [0.022, 0.89, 1.84],
            self.glass,
        );
        self.fit(
            "Bath / WC",
            "WC pan",
            [x + 1.40, y + 0.36, 0.0],
            [0.42, 0.62, 0.42],
            self.ceramic,
        );
        self.fit(
            "Bath / cistern",
            "WC cistern",
            [x + 1.40, y + 0.11, 0.42],
            [0.44, 0.16, 0.36],
            self.ceramic,
        );
    }
    fn basin(&mut self, x: f64, y: f64) {
        self.fit(
            "Bath / vanity",
            "Vanity",
            [x, y, 0.0],
            [0.65, 0.44, 0.78],
            self.oak,
        );
        self.fit(
            "Bath / basin",
            "Basin",
            [x, y, 0.78],
            [0.66, 0.45, 0.10],
            self.ceramic,
        );
    }
    fn level(&mut self, name: &str, building: Id, elevation: f64) -> Id {
        let l = Level::new(
            "core.level",
            LevelParams {
                name: name.into(),
                building,
                elevation,
            },
        );
        let id = l.id();
        self.a.commands.push(Command::AddLevel(l));
        id
    }
    fn stair(
        &mut self,
        name: &str,
        lower: Id,
        upper: Id,
        start: Point2,
        end: Point2,
        width: f64,
        risers: u32,
    ) {
        let rail = StairRailingType::new(
            "core.railing_type",
            StairRailingTypeParams {
                name: format!("{name} handrail"),
                top_rail_height: 0.98,
                top_rail_width: 0.06,
                top_rail_depth: 0.06,
                post_width: 0.035,
                post_depth: 0.035,
                max_post_spacing: 0.72,
                material: Some(self.metal),
            },
        );
        let ty = rail.id();
        self.a.commands.push(Command::AddRailingType(rail));
        let flight = Stair::new(
            "core.stair",
            StairParams {
                name: name.into(),
                lower_level: lower,
                upper_level: upper,
                start,
                end,
                width,
                riser_count: risers,
                structural_thickness: 0.15,
                material: Some(self.oak),
            },
        );
        let id = flight.id();
        self.a.commands.push(Command::AddStair(flight));
        for side in [StairRailingSide::Left, StairRailingSide::Right] {
            self.a.commands.push(Command::AddRailing(StairRailing::new(
                "core.railing",
                StairRailingParams {
                    name: format!("{name} / {side:?}"),
                    stair: id,
                    railing_type: ty,
                    side,
                },
            )));
        }
    }
}
