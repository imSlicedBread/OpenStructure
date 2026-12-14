//! Serializable semantic model. Geometry is deliberately absent.
use os_core::{Id, Point2, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const SCHEMA_VERSION: u32 = 119;
mod pins;
mod project_links;
pub use project_links::*;
mod project_link_mapping;
pub use project_link_mapping::*;
mod groups;
pub use groups::*;
mod drafting;
pub use drafting::*;
mod text_notes;
pub use text_notes::*;
mod section_callouts;
pub use section_callouts::*;
mod callouts;
pub use callouts::*;
mod material_patterns;
pub use material_patterns::*;
mod railings;
pub use railings::*;
mod curtain_systems;
pub use curtain_systems::*;
mod parameter_formulas;
pub use parameter_formulas::*;
mod opening_lengths;
pub use opening_lengths::*;
mod opening_marks;
pub use opening_marks::validate_opening_mark;
mod opening_clearances;
mod opening_conflicts;
pub use opening_clearances::*;
mod wall_path;
pub use wall_path::*;
mod phases;
pub use phases::*;
mod opening_tags;
pub use opening_tags::*;
mod plan_element_graphics;
mod plan_graphics;
mod plan_graphics_rules;
pub use plan_graphics_rules::*;
mod plan_hidden_openings;
mod plan_hidden_project_links;
pub use plan_element_graphics::*;
pub use plan_graphics::*;
pub use plan_hidden_project_links::deserialize_project_link_set as deserialize_hidden_link_set;
mod columns;
pub use columns::*;
mod casework;
pub use casework::*;
mod wall_types;
pub use wall_types::*;
mod wall_joins;
pub use wall_joins::*;
mod detail_lines;
pub use detail_lines::*;
mod schedules;
pub use schedules::*;
mod drawing_issues;
pub use drawing_issues::*;
mod sheets;
pub use sheets::*;
mod sections;
pub use sections::*;
mod perspectives;
pub use perspectives::*;
mod elevations;
mod facades;
pub use elevations::*;
pub use facades::*;
mod floors;
pub use floors::*;
mod stairs;
pub use stairs::*;
mod ramps;
pub use ramps::*;
mod ceilings;
pub use ceilings::*;
mod roofs;
pub use roofs::*;
mod dimensions;
pub use dimensions::*;
mod elevation_dimensions;
mod room_separation_lines;
mod section_dimensions;
pub use room_separation_lines::*;
mod rooms;
pub use rooms::*;
mod room_tags;
pub use room_tags::*;
mod openings;
pub use openings::*;
mod opening_family;
pub use opening_family::*;
mod extensions;
mod grids;
mod length_display;
mod memory;
pub use length_display::LengthDisplay;
mod plan_underlay;
pub use plan_underlay::*;
mod plans;
pub use extensions::*;
pub use grids::*;
pub use plans::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Header {
    pub id: Id,
    pub type_id: String,
    pub schema_version: u32,
    pub properties: BTreeMap<String, serde_json::Value>,
    /// Additional typed relationships beyond the parameter parent references.
    pub relationships: BTreeMap<String, Vec<Id>>,
}
impl Header {
    pub fn new(type_id: &str) -> Self {
        Self {
            id: Id::new(),
            type_id: type_id.into(),
            schema_version: SCHEMA_VERSION,
            properties: BTreeMap::new(),
            relationships: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entity<T> {
    pub header: Header,
    pub parameters: T,
}
impl<T> Entity<T> {
    pub fn new(type_id: &str, parameters: T) -> Self {
        Self {
            header: Header::new(type_id),
            parameters,
        }
    }
    pub fn id(&self) -> Id {
        self.header.id
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectParams {
    pub name: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SiteParams {
    pub name: String,
    pub project: Id,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BuildingParams {
    pub name: String,
    pub site: Id,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LevelParams {
    pub name: String,
    pub elevation: f64,
    pub building: Id,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaterialParams {
    pub name: String,
    pub density_kg_m3: f64,
    /// Opaque display RGB bytes, independent of density and material identity.
    pub color: [u8; 3],
    /// None retains the solid cut fill. References a project-owned pattern.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cut_pattern: Option<Id>,
}
/// Frozen pre-schema-34 display swatch, also used for unassigned layer fallback.
pub fn legacy_surface_color(id: Id) -> [u8; 3] {
    let b = id.0.as_bytes();
    [140 + b[0] % 80, 140 + b[1] % 80, 140 + b[2] % 80]
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ViewParams {
    /// Standalone 3D phase intent; required only for Perspective views.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub perspective: Option<PerspectiveViewSettings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drafting: Option<DraftingViewSettings>,
    pub name: String,
    pub kind: ViewKind,
    pub level: Option<Id>,
    /// Host-managed state version; document revision also guards undo/redo.
    pub settings_revision: u64,
    pub plan: Option<PlanSettings>,
    /// Persisted section plane and vertical range for native Section views.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<SectionViewSettings>,
    /// Linked native straight-wall elevation; absent for other view kinds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub elevation: Option<ElevationViewSettings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub facade: Option<FacadeViewSettings>,
}
impl ViewParams {
    pub fn perspective(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: ViewKind::Perspective,
            perspective: Some(PerspectiveViewSettings::default()),
            level: None,
            settings_revision: 0,
            drafting: None,
            plan: None,
            section: None,
            elevation: None,
            facade: None,
        }
    }

    pub fn drafting(name: impl Into<String>) -> Self {
        Self {
            perspective: None,
            name: name.into(),
            kind: ViewKind::Drafting,
            level: None,
            settings_revision: 0,
            plan: None,
            section: None,
            elevation: None,
            facade: None,
            drafting: Some(DraftingViewSettings::default()),
        }
    }
    pub fn reflected_ceiling_plan(name: impl Into<String>, level: Id) -> Self {
        Self {
            plan: Some(PlanSettings::reflected_ceiling()),
            ..Self::floor_plan(name, level)
        }
    }

    pub fn floor_plan(name: impl Into<String>, level: Id) -> Self {
        Self {
            perspective: None,
            drafting: None,
            name: name.into(),
            kind: ViewKind::Plan,
            level: Some(level),
            settings_revision: 0,
            plan: Some(PlanSettings::default()),
            section: None,
            facade: None,
            elevation: None,
        }
    }
    pub fn validate(&self) -> Result<()> {
        if self.kind == ViewKind::Perspective {
            ensure(self.perspective.is_some(), "perspective settings missing")?;
            return ensure(
                self.level.is_none()
                    && self.plan.is_none()
                    && self.section.is_none()
                    && self.drafting.is_none()
                    && self.elevation.is_none()
                    && self.facade.is_none(),
                "Perspective view cannot have a level or other typed view settings",
            );
        }
        ensure(
            self.perspective.is_none(),
            "perspective settings require a Perspective view",
        )?;
        if self.kind == ViewKind::Drafting {
            ensure(
                self.level.is_none()
                    && self.plan.is_none()
                    && self.section.is_none()
                    && self.elevation.is_none()
                    && self.facade.is_none(),
                "Drafting view cannot have a level or model projection settings",
            )?;
            ensure(
                !self.name.trim().is_empty()
                    && self.name.len() <= 256
                    && !self.name.chars().any(char::is_control),
                "invalid drafting view name",
            )?;
            return self
                .drafting
                .ok_or_else(|| os_core::Error::Invalid("drafting settings missing".into()))?
                .validate();
        }
        ensure(
            self.drafting.is_none(),
            "drafting settings require a Drafting view",
        )?;
        if self.kind == ViewKind::Facade {
            ensure(
                self.plan.is_none()
                    && self.section.is_none()
                    && self.elevation.is_none()
                    && self.level.is_some(),
                "facade requires a marker level and no other view settings",
            )?;
            return self
                .facade
                .ok_or_else(|| os_core::Error::Invalid("facade settings missing".into()))?
                .validate();
        }
        ensure(
            self.facade.is_none(),
            "facade settings require a Facade view",
        )?;
        if self.kind == ViewKind::Elevation {
            ensure(
                self.plan.is_none() && self.section.is_none(),
                "plan/section settings cannot be attached to an Elevation view",
            )?;
            return self
                .elevation
                .as_ref()
                .ok_or_else(|| os_core::Error::Invalid("elevation settings missing".into()))?
                .validate();
        }
        ensure(
            self.elevation.is_none(),
            "elevation settings require an Elevation view",
        )?;
        match (self.kind, self.plan, self.section) {
            (ViewKind::Plan, Some(plan), None) => plan.validate(),
            (ViewKind::Plan, None, _) => Err(os_core::Error::Invalid(
                "floor plan settings missing".into(),
            )),
            (ViewKind::Plan, Some(_), Some(_)) => Err(os_core::Error::Invalid(
                "section settings cannot be attached to a Plan view".into(),
            )),
            (ViewKind::Section, None, Some(section)) => {
                ensure(self.level.is_some(), "section view needs a marker level")?;
                section.validate()
            }
            (ViewKind::Section, None, None) => Ok(()),
            (ViewKind::Section, Some(_), _) => Err(os_core::Error::Invalid(
                "plan settings cannot be attached to a Section view".into(),
            )),
            (
                ViewKind::Perspective | ViewKind::Elevation | ViewKind::Facade | ViewKind::Drafting,
                _,
                _,
            ) => unreachable!(),
        }
    }
    /// New/edited views must be usable. Loaded legacy unassigned/unnamed views
    /// remain preservable and can be repaired explicitly, never guessed on open.
    pub fn validate_edit(&self) -> Result<()> {
        self.validate()?;
        ensure(
            !self.name.trim().is_empty()
                && self.name.len() <= 256
                && !self.name.chars().any(char::is_control),
            "view name must be 1-256 bytes without control characters",
        )?;
        ensure(
            self.kind != ViewKind::Plan || self.level.is_some(),
            "floor plan needs an associated level",
        )?;
        ensure(
            self.kind != ViewKind::Section || (self.level.is_some() && self.section.is_some()),
            "section view needs a marker level and section definition",
        )
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ViewKind {
    Drafting,
    Perspective,
    Plan,
    Section,
    Elevation,
    Facade,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WallParams {
    pub name: String,
    pub path: WallPath,
    pub thickness: f64,
    pub height: f64,
    pub level: Id,
    pub material: Option<Id>,
}
impl WallParams {
    pub fn start(&self) -> Point2 {
        self.path.start()
    }
    pub fn end(&self) -> Point2 {
        self.path.end()
    }
    pub fn length(&self) -> f64 {
        self.path.length()
    }
    pub fn validate(&self) -> Result<()> {
        self.path.validate(self.thickness)?;
        ensure(
            self.thickness.is_finite() && self.thickness > 1e-6,
            "wall thickness must be positive",
        )?;
        ensure(
            self.height.is_finite() && self.height > 1e-6,
            "wall height must be positive",
        )?;
        ensure(!self.name.trim().is_empty(), "wall name is empty")
    }
    /// Change length while retaining the start point and direction.
    pub fn with_length(&self, length: f64) -> Result<Self> {
        self.validate()?;
        ensure(length.is_finite() && length > 1e-6, "invalid wall length")?;
        let mut result = self.clone();
        let scale = length / self.length();
        result.path = match self.path {
            WallPath::Straight { start, end } => WallPath::Straight {
                start,
                end: Point2::new(
                    start.x + (end.x - start.x) * scale,
                    start.y + (end.y - start.y) * scale,
                ),
            },
            WallPath::CircularArc {
                center,
                radius,
                start_angle_rad,
                signed_sweep_rad,
            } => WallPath::CircularArc {
                center,
                radius,
                start_angle_rad,
                signed_sweep_rad: signed_sweep_rad * scale,
            },
        };
        result.validate()?;
        Ok(result)
    }
}
pub type Project = Entity<ProjectParams>;
pub type Site = Entity<SiteParams>;
pub type Building = Entity<BuildingParams>;
pub type Level = Entity<LevelParams>;
pub type Wall = Entity<WallParams>;
pub type Material = Entity<MaterialParams>;
pub type View = Entity<ViewParams>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub project_links: BTreeMap<Id, ProjectLink>,
    /// Attachment instances propagate when this model is linked. All other instances are overlays.
    #[serde(
        default,
        skip_serializing_if = "BTreeSet::is_empty",
        deserialize_with = "plan_hidden_project_links::deserialize_project_link_set"
    )]
    pub project_link_attachments: BTreeSet<Id>,
    pub group_definitions: BTreeMap<Id, GroupDefinition>,
    pub group_instances: BTreeMap<Id, GroupInstance>,
    pub text_notes: BTreeMap<Id, TextNote>,
    pub section_callouts: BTreeMap<Id, SectionCallout>,
    pub plan_callouts: BTreeMap<Id, PlanCallout>,
    pub schema_version: u32,
    pub project: Project,
    pub sites: BTreeMap<Id, Site>,
    pub buildings: BTreeMap<Id, Building>,
    pub levels: BTreeMap<Id, Level>,
    pub walls: BTreeMap<Id, Wall>,
    #[serde(
        default,
        skip_serializing_if = "BTreeSet::is_empty",
        deserialize_with = "rooms::deserialize_non_bounding_walls"
    )]
    pub non_room_bounding_walls: BTreeSet<Id>,
    pub wall_types: BTreeMap<Id, WallType>,
    pub wall_type_assignments: BTreeMap<Id, WallTypeAssignment>,
    pub wall_joins: BTreeMap<Id, WallJoin>,
    pub floors: BTreeMap<Id, Floor>,
    pub stairs: BTreeMap<Id, Stair>,
    pub ramps: BTreeMap<Id, Ramp>,
    pub railings: BTreeMap<Id, StairRailing>,
    pub railing_types: BTreeMap<Id, StairRailingType>,
    pub curtain_systems: BTreeMap<Id, CurtainSystem>,
    pub curtain_panel_types: BTreeMap<Id, CurtainPanelType>,
    pub curtain_mullion_types: BTreeMap<Id, CurtainMullionType>,
    pub roofs: BTreeMap<Id, Roof>,
    pub ceilings: BTreeMap<Id, Ceiling>,
    pub columns: BTreeMap<Id, Column>,
    pub casework_types: BTreeMap<Id, CaseworkType>,
    pub casework: BTreeMap<Id, Casework>,
    pub openings: BTreeMap<Id, Opening>,
    /// Saved instance identifiers, independent of display names and types.
    pub opening_marks: BTreeMap<Id, String>,
    /// At most one host-end clearance constraint per native opening.
    pub opening_clearances: BTreeMap<Id, OpeningClearance>,
    pub opening_types: BTreeMap<Id, OpeningType>,
    pub length_parameters: BTreeMap<Id, LengthParameter>,
    pub opening_type_length_bindings: BTreeMap<Id, OpeningTypeLengthBindings>,
    pub rooms: BTreeMap<Id, Room>,
    pub room_separation_lines: BTreeMap<Id, RoomSeparationLine>,
    pub phases: BTreeMap<Id, Phase>,
    pub element_lifecycles: BTreeMap<Id, ElementLifecycle>,
    pub room_tags: BTreeMap<Id, RoomTag>,
    pub opening_tags: BTreeMap<Id, OpeningTag>,
    pub detail_lines: BTreeMap<Id, DetailLine>,
    pub dimensions: BTreeMap<Id, Dimension>,
    pub grids: BTreeMap<Id, Grid>,
    pub materials: BTreeMap<Id, Material>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub material_patterns: BTreeMap<Id, MaterialPattern>,
    pub views: BTreeMap<Id, View>,
    pub plan_graphics_templates: BTreeMap<Id, PlanGraphicsTemplate>,
    pub plan_graphics: BTreeMap<Id, PlanGraphicsBinding>,
    #[serde(deserialize_with = "plan_element_graphics::deserialize")]
    pub plan_element_graphics_overrides: BTreeMap<Id, BTreeMap<Id, PlanElementGraphicsOverride>>,
    #[serde(deserialize_with = "plan_graphics_rules::deserialize")]
    pub plan_graphics_rules: BTreeMap<Id, Vec<PlanGraphicsRule>>,
    #[serde(deserialize_with = "plan_hidden_openings::deserialize")]
    pub plan_hidden_openings: BTreeMap<Id, BTreeSet<Id>>,
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        deserialize_with = "plan_hidden_project_links::deserialize"
    )]
    pub plan_hidden_project_links: BTreeMap<Id, BTreeSet<Id>>,
    pub sheets: BTreeMap<Id, Sheet>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sheet_sets: BTreeMap<Id, SheetSet>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub drawing_issues: BTreeMap<Id, DrawingIssue>,
    pub schedules: BTreeMap<Id, Schedule>,
    pub extensions: BTreeMap<Id, ExtensionEntity>,
    pub plugin_requirements: BTreeMap<String, PluginRequirement>,
}
impl Model {
    /// Bootstrap is only exposed through Document::new in application workflows.
    pub fn new(name: &str) -> Self {
        let project = Project::new("core.project", ProjectParams { name: name.into() });
        let site = Site::new(
            "core.site",
            SiteParams {
                name: "Site".into(),
                project: project.id(),
            },
        );
        let building = Building::new(
            "core.building",
            BuildingParams {
                name: "Building".into(),
                site: site.id(),
            },
        );
        let level = Level::new(
            "core.level",
            LevelParams {
                name: "Ground".into(),
                elevation: 0.0,
                building: building.id(),
            },
        );
        let view = View::new("core.view", ViewParams::perspective("3D"));
        let existing_phase = new_phase("Existing", 0);
        let new_construction_phase = new_phase("New Construction", 1);
        Self {
            schema_version: SCHEMA_VERSION,
            project_links: BTreeMap::new(),
            project_link_attachments: BTreeSet::new(),
            group_definitions: BTreeMap::new(),
            group_instances: BTreeMap::new(),
            text_notes: BTreeMap::new(),
            section_callouts: BTreeMap::new(),
            plan_callouts: BTreeMap::new(),
            project,
            sites: BTreeMap::from([(site.id(), site)]),
            buildings: BTreeMap::from([(building.id(), building)]),
            levels: BTreeMap::from([(level.id(), level)]),
            walls: BTreeMap::new(),
            non_room_bounding_walls: BTreeSet::new(),
            wall_types: BTreeMap::new(),
            wall_type_assignments: BTreeMap::new(),
            wall_joins: BTreeMap::new(),
            floors: BTreeMap::new(),
            stairs: BTreeMap::new(),
            ramps: BTreeMap::new(),
            railings: BTreeMap::new(),
            railing_types: BTreeMap::new(),
            curtain_systems: BTreeMap::new(),
            curtain_panel_types: BTreeMap::new(),
            curtain_mullion_types: BTreeMap::new(),
            roofs: BTreeMap::new(),
            ceilings: BTreeMap::new(),
            columns: BTreeMap::new(),
            casework_types: BTreeMap::new(),
            casework: BTreeMap::new(),
            openings: BTreeMap::new(),
            opening_marks: BTreeMap::new(),
            opening_clearances: BTreeMap::new(),
            opening_types: BTreeMap::new(),
            length_parameters: BTreeMap::new(),
            opening_type_length_bindings: BTreeMap::new(),
            rooms: BTreeMap::new(),
            room_separation_lines: BTreeMap::new(),
            phases: BTreeMap::from([
                (existing_phase.id(), existing_phase),
                (new_construction_phase.id(), new_construction_phase),
            ]),
            element_lifecycles: BTreeMap::new(),
            room_tags: BTreeMap::new(),
            opening_tags: BTreeMap::new(),
            detail_lines: BTreeMap::new(),
            dimensions: BTreeMap::new(),
            grids: BTreeMap::new(),
            materials: BTreeMap::new(),
            material_patterns: BTreeMap::new(),
            views: BTreeMap::from([(view.id(), view)]),
            plan_graphics_templates: BTreeMap::new(),
            plan_graphics: BTreeMap::new(),
            plan_element_graphics_overrides: BTreeMap::new(),
            plan_graphics_rules: BTreeMap::new(),
            plan_hidden_openings: BTreeMap::new(),
            plan_hidden_project_links: BTreeMap::new(),
            sheets: BTreeMap::new(),
            sheet_sets: BTreeMap::new(),
            drawing_issues: BTreeMap::new(),
            schedules: BTreeMap::new(),
            extensions: BTreeMap::new(),
            plugin_requirements: BTreeMap::new(),
        }
    }

    pub fn validate(&self) -> Result<()> {
        ensure(
            self.schema_version == SCHEMA_VERSION,
            "unsupported model schema",
        )?;
        let mut ids = BTreeSet::new();
        let mut headers = Vec::new();
        let mut check = |key: Id, h: &Header, expected: &str| -> Result<()> {
            ensure(key == h.id && !h.id.0.is_nil(), "invalid entity identity")?;
            ensure(ids.insert(h.id), "duplicate entity identity")?;
            ensure(
                h.type_id == expected,
                format!("expected entity type {expected}"),
            )?;
            ensure(
                h.schema_version == SCHEMA_VERSION,
                "unsupported entity schema",
            )
        };
        check(self.project.id(), &self.project.header, "core.project")?;
        headers.push(&self.project.header);
        macro_rules! check_map {
            ($field:ident, $type:literal) => {
                for (id, e) in &self.$field {
                    check(*id, &e.header, $type)?;
                    headers.push(&e.header);
                }
            };
        }
        check_map!(project_links, "core.project_link");
        project_links::validate(self)?;
        check_map!(sites, "core.site");
        check_map!(group_definitions, "core.group_definition");
        check_map!(group_instances, "core.group_instance");
        check_map!(buildings, "core.building");
        check_map!(levels, "core.level");
        check_map!(columns, "core.column");
        check_map!(casework_types, "core.casework_type");
        check_map!(casework, "core.casework");
        check_map!(grids, "core.grid");
        check_map!(walls, "org.openstructure.walls.wall");
        rooms::validate_non_bounding_walls(self)?;
        check_map!(wall_types, "core.wall_type");
        ensure(
            self.wall_types.len() <= MAX_WALL_TYPES,
            "wall type limit exceeded",
        )?;
        for ty in self.wall_types.values() {
            ty.parameters.validate(self)?;
        }
        for id in self.wall_type_assignments.keys() {
            ensure(
                self.walls.contains_key(id),
                "wall type assignment wall missing",
            )?;
            self.resolve_wall(*id)?;
        }
        check_map!(wall_joins, "core.wall_join");
        validate_wall_joins(self)?;
        check_map!(openings, "core.opening");
        check_map!(opening_types, "core.opening_type");
        opening_marks::validate(self)?;
        check_map!(length_parameters, "core.length_parameter");
        self.validate_opening_lengths()?;
        self.validate_opening_clearances()?;
        check_map!(rooms, "core.room");
        check_map!(room_separation_lines, "core.room_separation_line");
        check_map!(phases, "core.phase");
        self.validate_phases()?;
        room_separation_lines::validate(self)?;
        check_map!(room_tags, "core.room_tag");
        check_map!(opening_tags, "core.opening_tag");
        check_map!(text_notes, "core.text_note");
        text_notes::validate(self)?;
        check_map!(detail_lines, "core.detail_line");
        detail_lines::validate(self)?;
        check_map!(floors, "core.floor");
        check_map!(stairs, "core.stair");
        check_map!(ramps, "core.ramp");
        check_map!(railings, "core.railing");
        check_map!(railing_types, "core.railing_type");
        ensure(
            self.railings.len() <= MAX_STAIR_RAILINGS
                && self.railing_types.len() <= MAX_STAIR_RAILINGS,
            "railing collection limit exceeded",
        )?;
        for ty in self.railing_types.values() {
            ty.parameters.validate_in(self)?;
        }
        let mut railing_sides = BTreeSet::new();
        for railing in self.railings.values() {
            railing.parameters.validate_in(self)?;
            ensure(
                railing_sides.insert((
                    railing.parameters.stair,
                    railing.parameters.side == StairRailingSide::Left,
                )),
                "a stair may have at most one railing per side",
            )?;
        }
        check_map!(curtain_systems, "core.curtain_system");
        check_map!(curtain_panel_types, "core.curtain_panel_type");
        check_map!(curtain_mullion_types, "core.curtain_mullion_type");
        check_map!(roofs, "core.roof");
        check_map!(ceilings, "core.ceiling");
        check_map!(dimensions, "core.dimension");
        check_map!(materials, "core.material");
        check_map!(material_patterns, "core.material_pattern");
        ensure(
            self.material_patterns.len() <= MAX_MATERIAL_PATTERNS,
            "too many material patterns",
        )?;
        for pattern in self.material_patterns.values() {
            pattern.parameters.validate()?;
        }
        check_map!(views, "core.view");
        check_map!(section_callouts, "core.section_callout");
        check_map!(plan_callouts, "core.plan_callout");
        check_map!(plan_graphics_templates, "core.plan_graphics_template");
        self.validate_plan_graphics()?;
        self.validate_plan_element_graphics()?;
        self.validate_plan_graphics_rules()?;
        self.validate_plan_hidden_openings()?;
        self.validate_plan_hidden_project_links()?;
        check_map!(sheets, "core.sheet");
        check_map!(schedules, "core.schedule");
        schedules::validate(self)?;
        sheets::validate(self, &mut ids)?;
        self.validate_section_callouts()?;
        self.validate_callouts()?;
        drawing_issues::validate(self, &mut ids)?;
        curtain_systems::validate(self, &mut ids)?;
        extensions::validate(self, &mut ids)?;
        for ty in self.wall_types.values() {
            for layer in &ty.parameters.layers {
                ensure(ids.insert(layer.id), "wall layer identity already in use")?;
            }
        }
        self.validate_groups(&mut ids)?;
        self.validate_position_pins()?;
        for h in headers {
            for targets in h.relationships.values() {
                for target in targets {
                    ensure(ids.contains(target), "dangling relationship")?;
                }
            }
        }
        ensure(
            !self.project.parameters.name.trim().is_empty(),
            "project name is empty",
        )?;
        for e in self.sites.values() {
            ensure(
                e.parameters.project == self.project.id(),
                "site project missing",
            )?;
        }
        for e in self.buildings.values() {
            ensure(
                self.sites.contains_key(&e.parameters.site),
                "building site missing",
            )?;
        }
        for e in self.levels.values() {
            ensure(
                self.buildings.contains_key(&e.parameters.building),
                "level building missing",
            )?;
            ensure(
                e.parameters.elevation.is_finite(),
                "level elevation must be finite",
            )?;
            ensure(!e.parameters.name.trim().is_empty(), "level name is empty")?;
        }
        let mut grid_names = BTreeSet::new();
        for grid in self.grids.values() {
            grid.parameters.validate()?;
            ensure(
                self.buildings.contains_key(&grid.parameters.building),
                "grid building missing",
            )?;
            ensure(
                grid_names.insert((grid.parameters.building, grid.parameters.name.as_str())),
                "duplicate grid name in building",
            )?;
        }
        for e in self.walls.values() {
            e.parameters.validate()?;
            ensure(
                self.levels.contains_key(&e.parameters.level),
                "wall level missing",
            )?;
            if let Some(id) = e.parameters.material {
                ensure(self.materials.contains_key(&id), "wall material missing")?;
            }
        }
        openings::validate(self)?;
        for column in self.columns.values() {
            column.parameters.validate_in(self)?;
        }
        for casework_type in self.casework_types.values() {
            casework_type.parameters.validate_in(self)?;
        }
        for casework in self.casework.values() {
            casework
                .parameters
                .validate_in(self, &self.casework_types)?;
        }
        for stair in self.stairs.values() {
            stair.parameters.validate_in(self)?;
        }
        for ramp in self.ramps.values() {
            ramp.parameters.validate_in(self)?;
        }
        for ceiling in self.ceilings.values() {
            ceiling.parameters.validate_in(self)?;
        }
        for roof in self.roofs.values() {
            roof.parameters.validate_in(self)?;
        }
        for floor in self.floors.values() {
            let p = &floor.parameters;
            p.validate()?;
            let level = self
                .levels
                .get(&p.level)
                .ok_or_else(|| os_core::Error::Invalid("floor level missing".into()))?;
            let top = level.parameters.elevation + p.top_offset;
            ensure(
                top.is_finite() && (top - p.thickness).is_finite() && top - p.thickness < top,
                "floor elevation overflow",
            )?;
            if let Some(id) = p.material {
                ensure(self.materials.contains_key(&id), "floor material missing")?;
            }
        }
        dimensions::validate(self)?;
        room_tags::validate(self)?;
        opening_tags::validate(self)?;
        let mut room_numbers = BTreeSet::new();
        for room in self.rooms.values() {
            room.parameters.validate()?;
            for material in [
                room.parameters.floor_material,
                room.parameters.wall_material,
                room.parameters.ceiling_material,
            ]
            .into_iter()
            .flatten()
            {
                ensure(
                    self.materials.contains_key(&material),
                    "room material missing",
                )?;
            }
            ensure(
                self.levels.contains_key(&room.parameters.level),
                "room level missing",
            )?;
            ensure(
                room_numbers.insert((
                    room.parameters.level,
                    room.parameters.number.trim().to_ascii_lowercase(),
                )),
                "room number must be unique on its level",
            )?;
        }
        for e in self.materials.values() {
            if let Some(id) = e.parameters.cut_pattern {
                ensure(
                    self.material_patterns.contains_key(&id),
                    "material cut pattern missing",
                )?;
            }
            ensure(
                e.parameters.density_kg_m3.is_finite() && e.parameters.density_kg_m3 > 0.0,
                "invalid material density",
            )?;
        }
        for e in self.views.values() {
            e.parameters.validate()?;
            if let Some(section) = e.parameters.section {
                section.phase.resolve(self)?;
            }
            if let Some(elevation) = e.parameters.elevation {
                elevation.resolve_phase(self)?;
            }
            if let Some(facade) = e.parameters.facade {
                facade.resolve_phase(self)?;
            }
            if let Some(perspective) = e.parameters.perspective {
                perspective.resolve_phase(self)?;
            }
            if let Some(underlay) = e.parameters.plan.and_then(|plan| plan.underlay) {
                let level = e.parameters.level.ok_or_else(|| {
                    os_core::Error::Invalid("Underlay needs an associated plan level".into())
                })?;
                underlay.limits(self, level)?;
            }
            if let Some(phase) = e.parameters.plan.and_then(|plan| plan.target_phase) {
                ensure(
                    self.phases.contains_key(&phase),
                    "plan target phase missing",
                )?;
            }
            if let Some(id) = e.parameters.level {
                ensure(self.levels.contains_key(&id), "view level missing")?;
                if let Some(settings) = e.parameters.plan {
                    settings.range.at_level_for_view(
                        settings.view_type,
                        self.levels[&id].parameters.elevation,
                    )?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_corrupt_graphs_and_retains_identity() {
        let mut model = Model::new("Test");
        model.validate().unwrap();
        let encoded = serde_json::to_string(&model).unwrap();
        assert_eq!(model, serde_json::from_str::<Model>(&encoded).unwrap());
        model
            .levels
            .values_mut()
            .next()
            .unwrap()
            .parameters
            .building = Id::new();
        assert!(model.validate().is_err());
    }
    #[test]
    fn validates_wall_and_preserves_direction() {
        let wall = WallParams {
            name: "W".into(),
            path: crate::WallPath::Straight {
                start: Point2::new(1.0, 2.0),
                end: Point2::new(4.0, 6.0),
            },
            thickness: 0.2,
            height: 3.0,
            level: Id::new(),
            material: None,
        };
        let resized = wall.with_length(10.0).unwrap();
        assert_eq!(resized.end(), Point2::new(7.0, 10.0));
        for value in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(wall.with_length(value).is_err());
        }
        let mut bad = wall.clone();
        *bad.path.straight_end_mut().unwrap() = bad.start();
        assert!(bad.validate().is_err());
        bad = wall;
        bad.thickness = -0.2;
        assert!(bad.validate().is_err());
    }
}
