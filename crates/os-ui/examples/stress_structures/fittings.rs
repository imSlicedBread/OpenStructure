use super::*;

// Panels on one pitch share a plane, including their glazing bars and flashings.
pub(super) struct RoofPlane {
    pub(super) level: Id,
    pub(super) origin: Point2,
    pub(super) elevation: f64,
    pub(super) gradient: Point2,
}

impl RoofPlane {
    pub(super) fn height(&self, x: f64, y: f64) -> f64 {
        self.elevation
            + (x - self.origin.x) * self.gradient.x
            + (y - self.origin.y) * self.gradient.y
    }

    pub(super) fn panel(
        &self,
        a: &mut Assembly,
        name: &str,
        material: Id,
        bounds: [f64; 4],
        holes: Vec<Vec<Point2>>,
        section: (f64, f64),
    ) {
        let [left, bottom, right, top] = bounds;
        self.polygon(
            a,
            name,
            material,
            rectangle(left, bottom, right, top),
            holes,
            section,
        );
    }

    pub(super) fn polygon(
        &self,
        a: &mut Assembly,
        name: &str,
        material: Id,
        boundary: Vec<Point2>,
        holes: Vec<Vec<Point2>>,
        section: (f64, f64),
    ) {
        let (offset, thickness) = section;
        a.commands.push(Command::AddRoof(Roof::new(
            "core.roof",
            RoofParams {
                name: name.into(),
                level: self.level,
                material: Some(material),
                boundary,
                holes,
                thickness,
                slope_start: self.origin,
                slope_end: p(
                    self.origin.x + self.gradient.x,
                    self.origin.y + self.gradient.y,
                ),
                top_offset: self.elevation + offset,
                rise_per_run: self.gradient.x.hypot(self.gradient.y),
            },
        )));
    }
}

pub(super) struct FramedGlass {
    panel: Id,
    mullion: Id,
}

impl FramedGlass {
    pub(super) fn from_system(system: &CurtainSystem) -> Self {
        Self {
            panel: system.parameters.panel_type,
            mullion: system.parameters.mullion_type,
        }
    }

    pub(super) fn new(a: &mut Assembly, glass: Id, bronze: Id) -> Self {
        let panel = CurtainPanelType::new(
            "core.curtain_panel_type",
            CurtainPanelTypeParams {
                name: "Clear laminated glass".into(),
                kind: CurtainPanelKind::Glazing,
                thickness: 0.025,
                material: Some(glass),
            },
        );
        let mullion = CurtainMullionType::new(
            "core.curtain_mullion_type",
            CurtainMullionTypeParams {
                name: "Bronze glazing channel".into(),
                width: 0.046,
                depth: 0.065,
                material: Some(bronze),
            },
        );
        let types = Self {
            panel: panel.id(),
            mullion: mullion.id(),
        };
        a.commands.push(Command::AddCurtainPanelType(panel));
        a.commands.push(Command::AddCurtainMullionType(mullion));
        types
    }

    pub(super) fn screen(
        &self,
        a: &mut Assembly,
        level: Id,
        name: String,
        ends: [Point2; 2],
        base: f64,
        height: f64,
    ) -> Result<()> {
        let [start, end] = ends;
        let length = (end.x - start.x).hypot(end.y - start.y);
        let bays = (length / 1.45).ceil() as u32;
        let grids = |count: u32, span: f64| {
            (0..=count)
                .map(|i| CurtainGrid {
                    id: Id::new(),
                    position: span * f64::from(i) / f64::from(count),
                })
                .collect()
        };
        let mut screen = CurtainSystemParams {
            name,
            level,
            start,
            end,
            base_offset: base,
            height,
            normal_flip: false,
            panel_type: self.panel,
            mullion_type: self.mullion,
            vertical: grids(bays, length),
            horizontal: grids(1, height),
            panels: vec![],
            mullions: vec![],
        };
        screen.reconcile()?;
        a.commands
            .push(Command::AddCurtainSystem(CurtainSystem::new(
                "core.curtain_system",
                screen,
            )));
        Ok(())
    }
}

pub(super) struct Fittings<'a> {
    pub(super) a: &'a mut Assembly,
    pub(super) level: Id,
    pub(super) bay: &'static str,
}

impl Fittings<'_> {
    // Members in a repeated family share one editable casework type.
    pub(super) fn members(
        &mut self,
        label: &str,
        material: Id,
        size: [f64; 3],
        positions: &[[f64; 3]],
    ) {
        let name = format!("{} / {label}", self.bay);
        let ty = joinery_type(self.a, &name, size, material);
        for (i, &[x, y, z]) in positions.iter().enumerate() {
            let instance = if positions.len() == 1 {
                name.clone()
            } else {
                format!("{name} {}", i + 1)
            };
            joinery(self.a, &instance, self.level, ty, p(x, y), z, 0.0);
        }
    }
}

pub(super) fn joinery_type(a: &mut Assembly, name: &str, size: [f64; 3], material: Id) -> Id {
    let [width, depth, height] = size;
    let ty = CaseworkType::new(
        "core.casework_type",
        CaseworkTypeParams {
            name: name.into(),
            width,
            depth,
            height,
            material: Some(material),
        },
    );
    let id = ty.id();
    a.commands.push(Command::AddCaseworkType(ty));
    id
}

pub(super) fn joinery(
    a: &mut Assembly,
    name: &str,
    level: Id,
    ty: Id,
    center: Point2,
    base_offset: f64,
    yaw: f64,
) {
    a.commands.push(Command::AddCasework(Casework::new(
        "core.casework",
        CaseworkParams {
            name: name.into(),
            type_id: ty,
            level,
            center,
            yaw,
            base_offset,
        },
    )));
}
