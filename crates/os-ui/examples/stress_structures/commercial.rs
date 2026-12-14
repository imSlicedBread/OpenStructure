use super::*;
pub(super) mod career;
pub(super) mod development;
pub(super) mod warehouses;
use early_studies::rectangular_post;
use fittings::Fittings;

struct Premises<'a> {
    a: &'a mut Assembly,
    level: Id,
    shell: Id,
    lining: Id,
    timber: Id,
    steel: Id,
    glass: Id,
    stone: Id,
    ceramic: Id,
    entry: Id,
    staff: Id,
    display: Id,
    sash: Id,
}

impl<'a> Premises<'a> {
    fn new(
        a: &'a mut Assembly,
        level: Id,
        shell: (&str, f64, [u8; 3]),
        timber: (&str, [u8; 3]),
        metal: (&str, [u8; 3]),
    ) -> Self {
        let shell = a.material(shell.0, shell.1, shell.2);
        let lining = a.material("Warm plaster", 1520., [227, 218, 199]);
        let timber = a.material(timber.0, 660., timber.1);
        let steel = a.material(metal.0, 7800., metal.1);
        let glass = a.material("Clear shop glass", 2500., [159, 199, 201]);
        let stone = a.material("Honed aggregate", 2350., [197, 184, 161]);
        let ceramic = a.material("White ceramic", 2350., [235, 231, 217]);
        let entry = OpeningType::new(
            "core.opening_type",
            OpeningTypeParams {
                name: "Paired glazed entrance".into(),
                kind: OpeningKind::Door,
                width: 1.60,
                height: 2.40,
                sill: 0.0,
                window_operation: WindowOperation::Fixed,
                pane_position: WindowPanePosition::Center,
                family: OpeningFamily {
                    door_leaves: DoorLeaves::Paired {
                        active_fraction: 0.5,
                    },
                    panel_material: Some(glass),
                    frame_material: Some(steel),
                    frame_width: 0.065,
                    ..Default::default()
                },
            },
        );
        let entry_id = entry.id();
        a.commands.push(Command::AddOpeningType(entry));
        let staff = a.opening_type(
            "Flush service door",
            OpeningKind::Door,
            [1.04, 2.18, 0.],
            WindowOperation::Fixed,
            timber,
            steel,
        );
        let display = a.opening_type(
            "Display glazing",
            OpeningKind::Window,
            [2.9, 2.33, 0.34],
            WindowOperation::Fixed,
            glass,
            steel,
        );
        let sash = a.opening_type(
            "Paired workroom light",
            OpeningKind::Window,
            [1.85, 1.42, 0.99],
            WindowOperation::PairedCasement {
                start_fraction: 0.5,
                mullion_width: 0.055,
            },
            glass,
            steel,
        );
        Self {
            a,
            level,
            shell,
            lining,
            timber,
            steel,
            glass,
            stone,
            ceramic,
            entry: entry_id,
            staff,
            display,
            sash,
        }
    }
    fn wall(
        &mut self,
        name: &str,
        from: [f64; 2],
        to: [f64; 2],
        height: f64,
        material: Id,
        openings: &[(&str, f64, Id)],
    ) {
        let host = self.a.wall(
            name,
            self.level,
            straight(p(from[0], from[1]), p(to[0], to[1])),
            height,
            material,
        );
        for &(mark, offset, ty) in openings {
            self.a
                .opening(mark, host, offset, ty, OpeningState::Default);
        }
    }
    fn slab(&mut self, name: &str, b: [f64; 4], top: f64, depth: f64, material: Id) {
        self.a.layer(
            name,
            self.level,
            rectangle(b[0], b[1], b[2], b[3]),
            vec![],
            material,
            (top, depth),
        );
    }
    fn lid(
        &mut self,
        name: &str,
        boundary: Vec<Point2>,
        holes: Vec<Vec<Point2>>,
        top: f64,
        thickness: f64,
        material: Id,
    ) {
        self.a.commands.push(Command::AddRoof(Roof::new(
            "core.roof",
            RoofParams {
                name: name.into(),
                level: self.level,
                material: Some(material),
                boundary,
                holes,
                top_offset: top,
                thickness,
                slope_start: p(0., 0.),
                slope_end: p(0., 1.),
                rise_per_run: 0.0,
            },
        )));
    }
    fn parts(&mut self, bay: &'static str, label: &str, mat: Id, size: [f64; 3], at: &[[f64; 3]]) {
        Fittings {
            a: self.a,
            level: self.level,
            bay,
        }
        .members(label, mat, size, at);
    }
    fn post(&mut self, name: String, at: [f64; 2], size: [f64; 3], mat: Id) {
        rectangular_post(self.a, self.level, name, p(at[0], at[1]), size, 0.0, mat);
    }
    fn washroom(&mut self, x: f64, y: f64) {
        self.parts(
            "Washroom",
            "WC base",
            self.ceramic,
            [0.38, 0.63, 0.40],
            &[[x, y, 0.0]],
        );
        self.parts(
            "Washroom",
            "cistern",
            self.ceramic,
            [0.45, 0.16, 0.38],
            &[[x, y + 0.22, 0.40]],
        );
        let bowl = rectangle(x + 0.74, y - 0.12, x + 1.09, y + 0.12);
        self.a.layer(
            "Washroom / basin rim",
            self.level,
            rectangle(x + 0.62, y - 0.23, x + 1.21, y + 0.24),
            vec![bowl.clone()],
            self.ceramic,
            (0.84, 0.14),
        );
        self.a.layer(
            "Washroom / basin bottom",
            self.level,
            bowl,
            vec![],
            self.ceramic,
            (0.72, 0.02),
        );
    }
}

pub(super) fn bakehouse(a: &mut Assembly, level: Id) -> Result<()> {
    let mut b = Premises::new(
        a,
        level,
        ("Buff Roman brick", 1850., [186, 126, 86]),
        ("Oiled oak", [181, 139, 89]),
        ("Dark bronze", [87, 72, 58]),
    );
    let clay = b.a.material("Red quarry tile", 2020., [165, 88, 62]);
    let zinc = b.a.material("Charcoal zinc", 7120., [100, 107, 103]);
    let oven = b.a.material("Brushed steel", 7800., [153, 160, 154]);
    let mut ring = vec![p(0., 0.), p(1., 0.)];
    for i in 0..=12 {
        let angle = std::f64::consts::PI * f64::from(i) / 12.0;
        ring.push(p(0.5 + 0.5 * angle.cos(), 0.56 + 0.44 * angle.sin()));
    }
    let arch = OpeningType::new(
        "core.opening_type",
        OpeningTypeParams {
            name: "Round-headed shop light".into(),
            kind: OpeningKind::Window,
            width: 2.70,
            height: 3.07,
            sill: 0.28,
            window_operation: WindowOperation::Fixed,
            pane_position: WindowPanePosition::Center,
            family: OpeningFamily {
                host_cut: OpeningHostCut::Profile,
                cut_profile: ring.clone(),
                profile: ring,
                panel_material: Some(b.glass),
                frame_material: Some(b.steel),
                frame_width: 0.0,
                ..Default::default()
            },
        },
    );
    let light = arch.id();
    b.a.commands.push(Command::AddOpeningType(arch));
    b.slab(
        "Shop and bake floor",
        [-0.12, -0.12, 14.12, 10.62],
        0.,
        0.24,
        b.stone,
    );
    b.slab(
        "Tile forecourt",
        [-0.12, -2.05, 14.12, -0.12],
        -0.015,
        0.13,
        clay,
    );
    b.wall(
        "Three-arch shopfront",
        [0., 0.],
        [14., 0.],
        3.70,
        b.shell,
        &[
            ("West arch", 0.70, light),
            ("Middle arch", 4.20, light),
            ("East arch", 7.70, light),
            ("Street entrance", 11.56, b.entry),
        ],
    );
    b.wall(
        "Lane flank",
        [0., 0.],
        [0., 10.5],
        3.70,
        b.shell,
        &[
            ("Corner window", 1.95, b.display),
            ("Baker's light", 7.16, b.sash),
        ],
    );
    b.wall(
        "Service flank",
        [14., 0.],
        [14., 10.5],
        3.70,
        b.shell,
        &[
            ("Entrance side light", 0.72, b.sash),
            ("Stock light", 7.40, b.sash),
        ],
    );
    b.wall(
        "Loading lane",
        [0., 10.5],
        [14., 10.5],
        3.70,
        b.shell,
        &[
            ("Bake room light", 4.15, b.sash),
            ("Flour delivery", 11.32, b.staff),
        ],
    );
    b.wall(
        "Bake room screen",
        [0., 6.],
        [14., 6.],
        3.70,
        b.lining,
        &[
            ("Baking window", 1.30, b.display),
            ("Counter service door", 8.65, b.staff),
        ],
    );
    b.wall(
        "Store partition",
        [10.4, 6.],
        [10.4, 10.5],
        3.70,
        b.lining,
        &[("Flour store door", 1.15, b.staff)],
    );
    b.wall(
        "WC return",
        [11.4, 3.32],
        [11.4, 6.],
        3.1,
        b.lining,
        &[("Customer WC", 0.48, b.staff)],
    );
    b.wall("WC front", [11.4, 3.32], [14., 3.32], 3.1, b.lining, &[]);
    let flues = [1.33, 2.11]
        .map(|x| rectangle(x - 0.27, 9.34, x + 0.27, 9.90))
        .to_vec();
    b.lid(
        "Bakehouse roof",
        rectangle(-0.21, -0.18, 14.21, 10.71),
        flues,
        3.90,
        0.20,
        zinc,
    );
    b.lid(
        "WC ceiling slab",
        rectangle(11.28, 3.20, 13.88, 5.88),
        vec![],
        3.21,
        0.11,
        b.lining,
    );
    for (i, bounds) in [
        [-0.20, -0.18, 14.20, 0.09],
        [-0.20, 10.41, 14.20, 10.69],
        [-0.20, 0.09, 0.08, 10.41],
        [13.92, 0.09, 14.20, 10.41],
    ]
    .into_iter()
    .enumerate()
    {
        b.slab(
            &format!("Brick parapet {}", i + 1),
            bounds,
            4.12,
            0.22,
            b.shell,
        );
    }
    for x in [2.05, 5.55, 9.05] {
        b.parts(
            "Shopfront",
            &format!("arch mullion {x}"),
            b.steel,
            [0.047, 0.070, 3.04],
            &[[x, -0.045, 0.28]],
        );
        b.parts(
            "Shopfront",
            &format!("spring rail {x}"),
            b.steel,
            [2.69, 0.070, 0.047],
            &[[x, -0.045, 1.98]],
        );
        b.slab(
            &format!("Stone arch sill {x}"),
            [x - 1.41, -0.255, x + 1.41, -0.07],
            0.28,
            0.10,
            b.stone,
        );
    }
    let hood = RoofPlane {
        level,
        origin: p(12.36, -0.11),
        elevation: 2.94,
        gradient: p(0., 0.095),
    };
    hood.panel(
        b.a,
        "Bronze entrance hood",
        b.steel,
        [10.94, -1.47, 13.78, -0.11],
        vec![],
        (0., 0.09),
    );
    for x in [11.17, 13.55] {
        hood.panel(
            b.a,
            &format!("Door hood arm {x}"),
            b.timber,
            [x - 0.055, -1.35, x + 0.055, -0.11],
            vec![],
            (-0.09, 0.10),
        );
    }
    b.parts(
        "Sales counter",
        "tile plinth",
        clay,
        [5.58, 0.74, 0.85],
        &[[6.83, 4.26, 0.0]],
    );
    b.parts(
        "Sales counter",
        "stone top",
        b.stone,
        [5.72, 0.86, 0.06],
        &[[6.83, 4.26, 0.85]],
    );
    b.parts(
        "Sales counter",
        "oak display shelf",
        b.timber,
        [3.12, 0.40, 0.045],
        &[[6.02, 4.36, 1.18]],
    );
    b.parts(
        "Sales counter",
        "shelf standard",
        b.steel,
        [0.04, 0.38, 0.27],
        &[[4.54, 4.36, 0.91], [7.50, 4.36, 0.91]],
    );
    for (i, x) in [2.05, 5.55, 9.05].into_iter().enumerate() {
        b.parts(
            "Coffee tables",
            &format!("pedestal {}", i + 1),
            b.steel,
            [0.12, 0.32, 0.70],
            &[[x, 1.39, 0.]],
        );
        b.parts(
            "Coffee tables",
            &format!("oak top {}", i + 1),
            b.timber,
            [0.78, 0.76, 0.045],
            &[[x, 1.39, 0.70]],
        );
        b.parts(
            "Coffee tables",
            &format!("stool {}", i + 1),
            b.timber,
            [0.36, 0.37, 0.44],
            &[[x - 0.63, 1.39, 0.], [x + 0.63, 1.39, 0.]],
        );
    }
    b.parts(
        "Bake room",
        "worktable end",
        b.timber,
        [0.10, 0.85, 0.84],
        &[[4.75, 8.05, 0.], [7.45, 8.05, 0.]],
    );
    b.parts(
        "Bake room",
        "kneading table",
        b.timber,
        [3.04, 1.05, 0.075],
        &[[6.10, 8.05, 0.84]],
    );
    b.parts(
        "Bake room",
        "deck oven",
        oven,
        [2.56, 1.34, 1.98],
        &[[1.72, 9.52, 0.]],
    );
    b.parts(
        "Bake room",
        "oven face",
        b.steel,
        [2.18, 0.045, 0.28],
        &[[1.72, 8.83, 0.61], [1.72, 8.83, 1.29]],
    );
    b.parts(
        "Bake room",
        "flue",
        clay,
        [0.54, 0.56, 3.46],
        &[[1.33, 9.62, 1.98], [2.11, 9.62, 1.98]],
    );
    b.parts(
        "Bake room",
        "flue cap",
        b.steel,
        [0.65, 0.67, 0.095],
        &[[1.33, 9.62, 5.44], [2.11, 9.62, 5.44]],
    );
    b.parts(
        "Flour store",
        "rack upright",
        b.steel,
        [0.05, 0.55, 1.86],
        &[[13.48, 6.55, 0.], [13.48, 9.61, 0.]],
    );
    b.parts(
        "Flour store",
        "rack shelf",
        b.timber,
        [0.55, 3.08, 0.045],
        &[
            [13.48, 8.08, 0.16],
            [13.48, 8.08, 0.82],
            [13.48, 8.08, 1.48],
        ],
    );
    b.washroom(12.02, 5.47);
    b.a.rooms(
        level,
        &[
            ("01", "Shop and coffee room", 7.25, 2.70),
            ("02", "Bake room", 5.62, 9.22),
            ("03", "Flour store", 12.02, 8.2),
            ("04", "Customer WC", 12.65, 4.32),
        ],
    )
}

pub(super) fn cycles(a: &mut Assembly, level: Id) -> Result<()> {
    let mut b = Premises::new(
        a,
        level,
        ("Petrol-blue steel", 7800., [65, 92, 105]),
        ("Birch plywood", [194, 161, 109]),
        ("Graphite steel", [68, 76, 74]),
    );
    let yellow = b.a.material("Ochre enamel", 2000., [216, 161, 58]);
    let zinc = b.a.material("Galvanized sheet", 7100., [152, 163, 159]);
    let concrete = b.a.material("Yard concrete", 2350., [169, 166, 149]);
    let outline = |e: f64| {
        vec![
            p(-e, 3.2 - e),
            p(10. - e, 3.2 - e),
            p(10. - e, -e),
            p(18. + e, -e),
            p(18. + e, 11. + e),
            p(-e, 11. + e),
        ]
    };
    b.a.layer(
        "Shop and workshop floor",
        level,
        outline(0.12),
        vec![],
        b.stone,
        (0., 0.25),
    );
    b.slab(
        "Service yard",
        [-0.12, -1.96, 9.88, 3.08],
        -0.012,
        0.17,
        concrete,
    );
    b.wall(
        "Showroom to yard",
        [0., 3.2],
        [10., 3.2],
        3.65,
        b.shell,
        &[
            ("Display west", 0.52, b.display),
            ("Showroom doors", 4.03, b.entry),
            ("Display east", 6.36, b.display),
        ],
    );
    b.wall(
        "Workshop return",
        [10., 0.],
        [10., 3.2],
        3.65,
        b.shell,
        &[("Yard service doors", 0.72, b.entry)],
    );
    b.wall(
        "Workshop front",
        [10., 0.],
        [18., 0.],
        3.65,
        b.shell,
        &[
            ("Repair window west", 0.60, b.display),
            ("Repair window east", 4.49, b.display),
        ],
    );
    b.wall(
        "East wall",
        [18., 0.],
        [18., 11.],
        3.65,
        b.shell,
        &[
            ("Bench light", 2.65, b.sash),
            ("Parts delivery", 8.91, b.staff),
        ],
    );
    b.wall(
        "Back wall",
        [0., 11.],
        [18., 11.],
        3.65,
        b.shell,
        &[
            ("Staff light", 1.01, b.sash),
            ("Rear exit", 6.25, b.staff),
            ("Wheel store light", 14.11, b.sash),
        ],
    );
    b.wall(
        "Showroom flank",
        [0., 3.2],
        [0., 11.],
        3.65,
        b.shell,
        &[("Side display", 1.0, b.display)],
    );
    b.wall(
        "Workshop screen",
        [10., 3.2],
        [10., 11.],
        3.65,
        b.lining,
        &[
            ("Service desk door", 1.20, b.staff),
            ("Workshop viewing light", 3.02, b.display),
        ],
    );
    b.wall(
        "Parts room",
        [10., 8.],
        [18., 8.],
        3.65,
        b.lining,
        &[("Parts door", 5.45, b.staff)],
    );
    b.wall(
        "Staff room front",
        [0., 8.1],
        [5.8, 8.1],
        3.65,
        b.lining,
        &[
            ("Staff room door", 0.68, b.staff),
            ("Shop WC", 4.28, b.staff),
        ],
    );
    b.wall(
        "Staff room end",
        [5.8, 8.1],
        [5.8, 11.],
        3.65,
        b.lining,
        &[],
    );
    b.wall("WC partition", [3.6, 8.1], [3.6, 11.], 3.65, b.lining, &[]);
    let well = rectangle(11.42, 2.54, 16.57, 6.65);
    b.lid(
        "Workshop roof",
        outline(0.20),
        vec![well.clone()],
        3.85,
        0.20,
        zinc,
    );
    b.a.layer(
        "Lantern curb",
        level,
        rectangle(11.29, 2.41, 16.70, 6.78),
        vec![well],
        b.shell,
        (4.02, 0.17),
    );
    let framing = FramedGlass::new(b.a, b.glass, b.steel);
    let corners = rectangle(11.355, 2.475, 16.635, 6.715);
    for i in 0..4 {
        framing.screen(
            b.a,
            level,
            format!("Workshop lantern / side {}", i + 1),
            [corners[i], corners[(i + 1) % 4]],
            4.02,
            0.74,
        )?;
    }
    b.lid(
        "Lantern cap",
        rectangle(11.06, 2.18, 16.93, 7.01),
        vec![],
        4.91,
        0.15,
        b.shell,
    );
    let valley = 4.90;
    for (side, x0, x1, slope) in [("west", -0.31, valley, -0.19), ("east", valley, 9.88, 0.19)] {
        let plane = RoofPlane {
            level,
            origin: p(valley, 0.),
            elevation: 2.96,
            gradient: p(slope, 0.),
        };
        plane.panel(
            b.a,
            &format!("Yard canopy / {side} fold"),
            b.shell,
            [x0, -1.82, x1, 3.08],
            vec![],
            (0., 0.10),
        );
        for (i, y) in [-1.53, 2.77].into_iter().enumerate() {
            plane.panel(
                b.a,
                &format!("Yard canopy / {side} beam {}", i + 1),
                yellow,
                [x0, y - 0.07, x1, y + 0.07],
                vec![],
                (-0.10, 0.15),
            );
            let x = if slope < 0. { 0.16 } else { 9.62 };
            b.post(
                format!("Yard canopy / {side} post {}", i + 1),
                [x, y],
                [0.13, 0.14, plane.height(x, y) - 0.25],
                yellow,
            );
        }
        for i in 1..7 {
            let x = x0 + (x1 - x0) * f64::from(i) / 7.;
            plane.panel(
                b.a,
                &format!("Yard canopy / {side} seam {i}"),
                b.steel,
                [x - 0.015, -1.82, x + 0.015, 3.08],
                vec![],
                (0.032, 0.032),
            );
        }
    }
    b.parts(
        "Yard",
        "valley outlet",
        b.steel,
        [0.12, 0.12, 2.87],
        &[[valley, -1.63, -0.012]],
    );
    for (i, x) in [1.20, 2.10, 3.0, 3.90].into_iter().enumerate() {
        b.parts(
            "Cycle stands",
            &format!("hoop {} legs", i + 1),
            b.steel,
            [0.055, 0.055, 0.73],
            &[[x, 0.04, -0.012], [x, 0.81, -0.012]],
        );
        b.parts(
            "Cycle stands",
            &format!("hoop {} rail", i + 1),
            b.steel,
            [0.055, 0.825, 0.055],
            &[[x, 0.425, 0.718]],
        );
    }
    b.parts(
        "Showroom",
        "display deck",
        b.timber,
        [4.78, 1.05, 0.15],
        &[[3.3, 5.23, 0.0]],
    );
    b.parts(
        "Showroom",
        "wheel cradle",
        b.steel,
        [0.075, 0.70, 0.15],
        &[
            [1.48, 5.23, 0.15],
            [1.59, 5.23, 0.15],
            [3.23, 5.23, 0.15],
            [3.34, 5.23, 0.15],
            [4.98, 5.23, 0.15],
            [5.09, 5.23, 0.15],
        ],
    );
    b.parts(
        "Showroom",
        "service counter",
        b.timber,
        [1.04, 2.78, 0.94],
        &[[8.42, 7.32, 0.0]],
    );
    b.parts(
        "Repair shop",
        "bench plinth",
        b.timber,
        [0.86, 4.6, 0.86],
        &[[17.26, 4.50, 0.]],
    );
    b.parts(
        "Repair shop",
        "bench worktop",
        zinc,
        [0.99, 4.7, 0.065],
        &[[17.22, 4.50, 0.86]],
    );
    for (i, y) in [2.95, 5.78].into_iter().enumerate() {
        b.parts(
            "Repair shop",
            &format!("stand {} base", i + 1),
            b.steel,
            [0.88, 0.72, 0.08],
            &[[14.2, y, 0.]],
        );
        b.parts(
            "Repair shop",
            &format!("stand {} upright", i + 1),
            yellow,
            [0.13, 0.13, 1.32],
            &[[14.2, y, 0.08]],
        );
        b.parts(
            "Repair shop",
            &format!("stand {} clamp", i + 1),
            b.steel,
            [0.56, 0.13, 0.11],
            &[[14.40, y, 1.40]],
        );
    }
    b.parts(
        "Parts store",
        "shelf upright",
        b.steel,
        [0.065, 0.61, 1.96],
        &[[11.22, 10.39, 0.], [14., 10.39, 0.], [16.78, 10.39, 0.]],
    );
    b.parts(
        "Parts store",
        "shelf",
        b.timber,
        [5.65, 0.61, 0.04],
        &[[14., 10.39, 0.20], [14., 10.39, 0.79], [14., 10.39, 1.4]],
    );
    b.parts(
        "Staff room",
        "locker bank",
        b.timber,
        [2.23, 0.49, 1.78],
        &[[1.84, 10.55, 0.]],
    );
    b.washroom(4.08, 10.45);
    b.a.rooms(
        level,
        &[
            ("01", "Showroom", 6.24, 6.33),
            ("02", "Repair workshop", 12.61, 4.53),
            ("03", "Parts store", 14.42, 9.22),
            ("04", "Staff room", 1.88, 9.36),
            ("05", "WC", 4.69, 9.36),
        ],
    )
}

// Each wing has four editable roof faces. The ridges lean toward the entrance court.
fn hipped_wing(b: &mut Premises<'_>, name: &str, x0: f64, x1: f64, ridge: f64, roof: Id) {
    let y0 = -0.27;
    let y1 = 11.67;
    let eave = 3.44;
    let rise = 1.58;
    let eaves = rectangle(x0, y0, x1, y1);
    let south = p(ridge, 2.38);
    let north = p(ridge, 9.02);
    for (label, outline) in [
        ("street hip", vec![eaves[0], eaves[1], south]),
        ("east pitch", vec![eaves[1], eaves[2], north, south]),
        ("garden hip", vec![eaves[2], eaves[3], north]),
        ("west pitch", vec![eaves[3], eaves[0], south, north]),
    ] {
        let (u, v, peak) = (outline[0], outline[1], outline[2]);
        let len = u.distance(v);
        let normal = p((u.y - v.y) / len, (v.x - u.x) / len);
        let run = normal.x * (peak.x - u.x) + normal.y * (peak.y - u.y);
        let plane = RoofPlane {
            level: b.level,
            origin: u,
            elevation: eave,
            gradient: p(normal.x * rise / run, normal.y * rise / run),
        };
        if outline.len() == 4 {
            let lerp =
                |a: Point2, z: Point2, t: f64| p(a.x + t * (z.x - a.x), a.y + t * (z.y - a.y));
            for i in 1..13 {
                let t = f64::from(i) / 13.;
                let half = 0.012 / len;
                plane.polygon(
                    b.a,
                    &format!("{name} / {label} seam {i}"),
                    roof,
                    vec![
                        lerp(u, v, t - half),
                        lerp(u, v, t + half),
                        lerp(outline[3], peak, t + half),
                        lerp(outline[3], peak, t - half),
                    ],
                    vec![],
                    (0.027, 0.027),
                );
            }
        }
        plane.polygon(
            b.a,
            &format!("{name} / {label}"),
            roof,
            outline,
            vec![],
            (0., 0.12),
        );
    }
    b.lid(
        &format!("{name} / eaves"),
        rectangle(x0, y0, x1, y1),
        vec![],
        3.32,
        0.08,
        b.timber,
    );
}

pub(super) fn offices(a: &mut Assembly, level: Id) -> Result<()> {
    let mut b = Premises::new(
        a,
        level,
        ("Pale sand brick", 1930., [209, 194, 158]),
        ("Thermally treated ash", [157, 116, 76]),
        ("Deep green steel", [65, 86, 75]),
    );
    let roof =
        b.a.material("Sage standing-seam zinc", 7100., [116, 147, 132]);
    let gravel = b.a.material("Court gravel", 1660., [162, 151, 126]);
    let soil = b.a.material("Planting soil", 1450., [96, 82, 58]);
    let sedum = b.a.material("Ground cover", 520., [117, 134, 87]);
    let end = 11.4;
    b.slab(
        "West wing floor",
        [-0.12, -0.12, 5.62, 11.52],
        0.,
        0.23,
        b.stone,
    );
    b.slab(
        "East wing floor",
        [10.38, -0.12, 16.12, 11.52],
        0.,
        0.23,
        b.stone,
    );
    b.slab(
        "Reception floor",
        [5.62, 4.48, 10.38, 7.32],
        0.,
        0.23,
        b.stone,
    );
    b.slab(
        "Shared washroom floor",
        [6.65, 7.32, 9.35, 9.70],
        0.,
        0.23,
        b.stone,
    );
    for (label, x) in [("West", 0.0), ("East", 10.5)] {
        b.wall(
            &format!("{label} street gable"),
            [x, 0.],
            [x + 5.5, 0.],
            3.24,
            b.shell,
            &[(&format!("{label} street light"), 1.30, b.display)],
        );
        b.wall(
            &format!("{label} rear gable"),
            [x, end],
            [x + 5.5, end],
            3.24,
            b.shell,
            &[(&format!("{label} garden light"), 1.81, b.sash)],
        );
        let flank = if x == 0.0 { 0.0 } else { 16.0 };
        b.wall(
            &format!("{label} outer flank"),
            [flank, 0.],
            [flank, end],
            3.24,
            b.shell,
            &[
                (&format!("{label} desk light 1"), 1.05, b.sash),
                (&format!("{label} desk light 2"), 5.24, b.sash),
                (&format!("{label} rear side light"), 8.88, b.sash),
            ],
        );
        let inner = if x == 0.0 { 5.5 } else { 10.5 };
        b.wall(
            &format!("{label} court wall"),
            [inner, 0.],
            [inner, end],
            3.24,
            b.shell,
            &[
                (&format!("{label} forecourt light"), 0.94, b.display),
                (&format!("{label} lobby door"), 5.38, b.staff),
                (&format!("{label} rear casement"), 8.64, b.sash),
            ],
        );
        b.wall(
            &format!("{label} workroom partition"),
            [x, 8.16],
            [x + 5.5, 8.16],
            3.24,
            b.lining,
            &[(&format!("{label} inner door"), 3.97, b.staff)],
        );
        for (j, y) in [2.38, 5.78].into_iter().enumerate() {
            let cx = x + 2.67;
            b.parts(
                "Worktables",
                &format!("{label} top {}", j + 1),
                b.timber,
                [2.44, 1.29, 0.055],
                &[[cx, y, 0.725]],
            );
            b.parts(
                "Worktables",
                &format!("{label} legs {}", j + 1),
                b.steel,
                [0.085, 0.91, 0.725],
                &[[cx - 0.94, y, 0.], [cx + 0.94, y, 0.]],
            );
            b.parts(
                "Worktables",
                &format!("{label} seats {}", j + 1),
                b.timber,
                [0.44, 0.44, 0.075],
                &[[cx - 0.58, y - 0.92, 0.41], [cx + 0.58, y + 0.92, 0.41]],
            );
            b.parts(
                "Worktables",
                &format!("{label} seat bases {}", j + 1),
                b.steel,
                [0.29, 0.31, 0.41],
                &[[cx - 0.58, y - 0.92, 0.], [cx + 0.58, y + 0.92, 0.]],
            );
        }
    }
    b.wall(
        "Reception entrance",
        [5.5, 4.6],
        [10.5, 4.6],
        3.02,
        b.shell,
        &[("Court entry", 1.70, b.entry)],
    );
    b.wall(
        "Reception back",
        [5.5, 7.2],
        [10.5, 7.2],
        3.02,
        b.shell,
        &[("Shared WC door", 1.98, b.staff)],
    );
    b.wall(
        "WC west cheek",
        [6.77, 7.2],
        [6.77, 9.58],
        2.81,
        b.shell,
        &[],
    );
    b.wall(
        "WC east cheek",
        [9.23, 7.2],
        [9.23, 9.58],
        2.81,
        b.shell,
        &[],
    );
    b.wall("WC rear", [6.77, 9.58], [9.23, 9.58], 2.81, b.shell, &[]);
    b.lid(
        "Reception canopy",
        rectangle(5.55, 4.18, 10.45, 7.54),
        vec![],
        3.22,
        0.20,
        b.steel,
    );
    b.lid(
        "Washroom roof",
        rectangle(6.55, 7.32, 9.45, 9.80),
        vec![],
        3.01,
        0.20,
        roof,
    );
    hipped_wing(&mut b, "West studio roof", -0.26, 5.76, 3.38, roof);
    hipped_wing(&mut b, "East studio roof", 10.24, 16.26, 12.62, roof);
    b.slab(
        "Gravel forecourt",
        [5.62, -0.12, 10.38, 4.48],
        -0.07,
        0.15,
        gravel,
    );
    b.slab(
        "Entrance walk",
        [7.09, -0.92, 8.91, 4.48],
        -0.012,
        0.058,
        b.stone,
    );
    let west_planter_x = 6_280.0 / 1_000.0;
    for (side, x) in [("west", west_planter_x), ("east", 9.72)] {
        let bed = rectangle(x - 0.52, 0.40, x + 0.52, 3.08);
        let inside = rectangle(x - 0.45, 0.47, x + 0.45, 3.01);
        b.a.layer(
            &format!("Court / {side} planter"),
            level,
            bed,
            vec![inside.clone()],
            b.stone,
            (0.34, 0.41),
        );
        b.a.layer(
            &format!("Court / {side} soil"),
            level,
            inside,
            vec![],
            soil,
            (0.26, 0.33),
        );
        for (i, y) in [0.85, 1.66, 2.47].into_iter().enumerate() {
            let patch: Vec<_> = (0..10)
                .map(|n| {
                    let angle = f64::from(n) * std::f64::consts::TAU / 10.;
                    p(x + 0.35 * angle.cos(), y + 0.36 * angle.sin())
                })
                .collect();
            b.a.layer(
                &format!("Court / {side} planting {}", i + 1),
                level,
                patch,
                vec![],
                sedum,
                (0.39, 0.13),
            );
        }
    }
    b.parts(
        "Court trellis",
        "crossbeam",
        b.timber,
        [4.76, 0.15, 0.20],
        &[[8., 0.68, 2.66], [8., 3.88, 2.66]],
    );
    for i in 0..12 {
        let x = 5.75 + 0.41 * f64::from(i);
        b.parts(
            "Court trellis",
            &format!("slat {}", i + 1),
            b.timber,
            [0.075, 3.65, 0.13],
            &[[x, 2.28, 2.86]],
        );
    }
    for x in [5.72, 10.28] {
        for y in [0.68, 3.88] {
            b.post(
                format!("Court trellis / post {x} {y}"),
                [x, y],
                [0.12, 0.13, 2.66],
                b.steel,
            );
        }
    }
    b.parts(
        "Meeting room",
        "table pedestal",
        b.steel,
        [0.13, 0.72, 0.72],
        &[[1.61, 9.61, 0.], [3.43, 9.61, 0.]],
    );
    b.parts(
        "Meeting room",
        "table",
        b.timber,
        [2.65, 1.03, 0.055],
        &[[2.52, 9.61, 0.72]],
    );
    for y in [8.73, 10.49] {
        b.parts(
            "Meeting room",
            &format!("bench {y}"),
            b.timber,
            [2.45, 0.36, 0.075],
            &[[2.52, y, 0.385]],
        );
        b.parts(
            "Meeting room",
            &format!("bench feet {y}"),
            b.steel,
            [0.10, 0.30, 0.385],
            &[[1.62, y, 0.], [3.42, y, 0.]],
        );
    }
    b.parts(
        "Project room",
        "samples island",
        b.timber,
        [2.30, 0.88, 0.90],
        &[[12.85, 9.64, 0.]],
    );
    b.parts(
        "Reception",
        "sign-in shelf",
        b.timber,
        [1.10, 0.38, 0.065],
        &[[6.42, 6.83, 0.90]],
    );
    b.parts(
        "Reception",
        "shelf support",
        b.steel,
        [0.06, 0.28, 0.90],
        &[[6.0, 6.83, 0.0], [6.84, 6.83, 0.0]],
    );
    b.washroom(7.38, 9.04);
    b.a.rooms(
        level,
        &[
            ("01", "Reception", 8.04, 5.93),
            ("02", "West studio", 2.74, 4.13),
            ("03", "Meeting room", 2.73, 10.04),
            ("04", "East studio", 13.3, 4.13),
            ("05", "Project room", 13.4, 9.80),
            ("06", "Shared WC", 8.0, 8.42),
        ],
    )
}
