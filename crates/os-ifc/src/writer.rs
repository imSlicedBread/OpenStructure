use crate::{
    Exchange,
    step::{guid, quote},
};
use os_core::{Id, Result, ensure};
use os_model::{
    DoorHinge, DoorLeaves, DoorSwing, Model, OpeningFamily, OpeningKind, WindowPanePosition,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
};

#[cfg(test)]
mod floor_tests {
    use super::*;
    #[test]
    fn horizontal_floors_export_exact_closed_rings_without_void_elements() {
        for with_hole in [false, true] {
            let mut model = Model::new("Floors");
            let ring = |min: f64, max: f64| {
                vec![
                    os_core::Point2::new(min, min),
                    os_core::Point2::new(max, min),
                    os_core::Point2::new(max, max),
                    os_core::Point2::new(min, max),
                ]
            };
            let floor = os_model::Floor::new(
                "core.floor",
                os_model::FloorParams {
                    name: "Slab".into(),
                    level: *model.levels.keys().next().unwrap(),
                    material: None,
                    boundary: ring(0., 4.),
                    holes: if with_hole {
                        vec![ring(1., 2.)]
                    } else {
                        Vec::new()
                    },
                    thickness: 0.2,
                    top_offset: 0.35,
                },
            );
            let id = floor.id();
            model.floors.insert(id, floor);
            let report = export(&model).unwrap();
            let entities = crate::step::parse(&report.value).unwrap();
            let slab = entities.values().find(|e| e.kind == "IFCSLAB").unwrap();
            assert_eq!(slab.at(0).unwrap().text().unwrap(), guid(id));
            assert_eq!(
                slab.at(8).unwrap(),
                &crate::step::Value::Enum("FLOOR".into())
            );
            assert!(!entities.values().any(|e| e.kind == "IFCOPENINGELEMENT"));
            assert_eq!(
                entities
                    .values()
                    .filter(|e| e.kind == "IFCPOLYLINE")
                    .count(),
                if with_hole { 2 } else { 1 }
            );
            let profile = if with_hole {
                "IFCARBITRARYPROFILEDEFWITHVOIDS"
            } else {
                "IFCARBITRARYCLOSEDPROFILEDEF"
            };
            assert_eq!(entities.values().filter(|e| e.kind == profile).count(), 1);
            for curve in entities.values().filter(|e| e.kind == "IFCPOLYLINE") {
                let points = curve.at(0).unwrap().list().unwrap();
                assert_eq!(points.len(), 5);
                assert_eq!(points.first(), points.last());
            }
        }
    }

    #[test]
    fn ordered_phases_preserve_ids_without_phase_loss_acknowledgement() {
        for custom in [false, true] {
            let mut model = Model::new("Phased project");
            model.views.clear();
            if custom {
                let phase = os_model::new_phase("Renovation", 2);
                model.phases.insert(phase.id(), phase);
            }
            let report = crate::WallIfc.export_report(&model).unwrap();
            assert!(
                !report
                    .warnings
                    .iter()
                    .any(|warning| warning.contains("phases"))
            );
            let text = String::from_utf8(report.value).unwrap();
            assert!(text.contains(&quote(crate::PHASE_SET_NAME)));
            assert_eq!(text.matches("=IFCPROPERTYSET(").count(), 1);
            assert_eq!(text.matches("=IFCRELDEFINESBYPROPERTIES(").count(), 1);
            for phase in model.ordered_phases() {
                assert!(text.contains(&format!(
                    "{},{},IFCINTEGER({}),$",
                    quote(&phase.parameters.name),
                    quote(&crate::phase_description(phase.id())),
                    phase.parameters.order,
                )));
            }
            assert!(crate::IfcAdapter::export(&crate::WallIfc, &model).is_ok());
        }
    }
}

#[derive(Default)]
struct Writer {
    rows: Vec<String>,
    bytes: usize,
    values: usize,
    materials: BTreeMap<Id, u32>,
    material_styles: BTreeMap<Id, u32>,
    material_colors: BTreeMap<Id, [u8; 3]>,
}
impl Writer {
    fn add(&mut self, kind: &str, args: String) -> u32 {
        let id = self.rows.len() as u32 + 1;
        let row = format!("#{id}={kind}({args});\n");
        self.bytes = self.bytes.saturating_add(row.len());
        // Each list contributes its own value and at most one first child;
        // commas account for the remaining children. Punctuation inside quoted
        // text only overcounts, so this bounds the strict parser's node count.
        self.values = row.bytes().fold(self.values, |count, byte| {
            count.saturating_add(match byte {
                b'(' => 2,
                b',' => 1,
                _ => 0,
            })
        });
        self.rows.push(row);
        id
    }
    fn check_budget(&self) -> Result<()> {
        ensure(
            self.rows.len() <= 100_000,
            "IFC export exceeds entity limit",
        )?;
        ensure(
            self.values.saturating_add(128) <= 1_000_000,
            "IFC export exceeds value complexity limit",
        )?;
        // The fixed STEP header and section/file terminators fit in 1024 bytes;
        // the 128-value allowance above also covers all three header records.
        ensure(
            self.bytes.saturating_add(1024) <= 16 * 1024 * 1024,
            "IFC export exceeds 16 MiB limit",
        )
    }
    fn material(&mut self, id: Id, parameters: &os_model::MaterialParams) -> Result<()> {
        let material = self.add(
            "IFCMATERIAL",
            format!(
                "{},{},$",
                quote(&parameters.name),
                quote(&crate::material_description(id, parameters)),
            ),
        );
        self.materials.insert(id, material);
        self.material_colors.insert(id, parameters.color);
        self.check_budget()
    }
    fn material_style(&mut self, id: Id) -> Result<u32> {
        if let Some(style) = self.material_styles.get(&id) {
            return Ok(*style);
        }
        // Assigned roles may have no visible solid (for example a single door's
        // Frame). Keep their materials, but emit styles only for actual faces.
        let color = *self.material_colors.get(&id).ok_or_else(|| {
            os_core::Error::Invalid("IFC filling material has no exported color".into())
        })?;
        let [r, g, b] = color.map(|channel| f64::from(channel) / 255.);
        let rgb = self.add("IFCCOLOURRGB", format!("$,{r:?},{g:?},{b:?}"));
        let shading = self.add("IFCSURFACESTYLESHADING", format!("#{rgb},$"));
        let style = self.add("IFCSURFACESTYLE", format!("$,.BOTH.,(#{shading})"));
        self.material_styles.insert(id, style);
        self.check_budget()?;
        Ok(style)
    }
    fn direct_material(&mut self, owner: u32, solid: u32, material: Option<Id>) -> Result<()> {
        if let Some(material_id) = material {
            let style = self.material_style(material_id)?;
            self.add("IFCSTYLEDITEM", format!("#{solid},(#{style}),$"));
            let material = self.materials[&material_id];
            self.add(
                "IFCRELASSOCIATESMATERIAL",
                format!("'{}',$,$,$,(#{owner}),#{material}", guid(Id::new())),
            );
        }
        self.check_budget()
    }
    fn type_materials(&mut self, opening_type: u32, family: &OpeningFamily) -> Result<()> {
        let mut roles = String::new();
        let mut assignments: Vec<_> = [
            ("Panel", family.panel_material),
            ("Frame", family.frame_material),
            (
                "Lite",
                family.side_lite.as_ref().and_then(|lite| lite.material),
            ),
        ]
        .into_iter()
        .map(|(name, material)| (name.to_owned(), material))
        .collect();
        assignments.extend(family.extrusions.iter().filter_map(|accessory| {
            accessory
                .material
                .map(|material| (crate::accessory_role_name(accessory.id), Some(material)))
        }));
        ensure(
            assignments.len() <= 3 + OpeningFamily::MAX_EXTRUSIONS,
            "IFC opening material role limit exceeded",
        )?;
        let mut names = BTreeSet::new();
        for (name, material) in assignments {
            if let Some(material) = material {
                ensure(
                    names.insert(name.clone()),
                    "duplicate IFC opening material role",
                )?;
                // Roles remain distinct even when they reference the same material.
                let material = self.materials[&material];
                let role = self.add(
                    "IFCMATERIALCONSTITUENT",
                    format!("'{name}',$,#{material},$,$"),
                );
                if !roles.is_empty() {
                    roles.push(',');
                }
                write!(roles, "#{role}").expect("writing to a String cannot fail");
            }
        }
        if !roles.is_empty() {
            let set = self.add("IFCMATERIALCONSTITUENTSET", format!("$,$,({roles})"));
            self.add(
                "IFCRELASSOCIATESMATERIAL",
                format!("'{}',$,$,$,(#{opening_type}),#{set}", guid(Id::new())),
            );
        }
        self.check_budget()
    }
    fn filling_body(
        &mut self,
        context: u32,
        opening: &os_model::ResolvedOpening,
        host: &os_model::WallParams,
    ) -> Result<u32> {
        let meshes = crate::filling_meshes(opening, host)?;
        ensure(!meshes.is_empty(), "IFC filling has no native solids")?;
        self.tessellated_body(context, meshes, None)
    }
    fn tessellated_body(
        &mut self,
        context: u32,
        meshes: Vec<os_geometry::Mesh>,
        material: Option<Id>,
    ) -> Result<u32> {
        ensure(!meshes.is_empty(), "IFC member Body has no native solids")?;
        let mut items = String::new();
        for mesh in meshes {
            self.check_budget()?;
            mesh.validate()?;
            let mut coordinates = String::from("(");
            for (index, vertex) in mesh.vertices.iter().enumerate() {
                if index != 0 {
                    coordinates.push(',');
                }
                write!(
                    coordinates,
                    "({:?},{:?},{:?})",
                    vertex.x, vertex.y, vertex.z
                )
                .expect("writing to a String cannot fail");
            }
            coordinates.push(')');
            let points = self.add("IFCCARTESIANPOINTLIST3D", coordinates);
            let mut faces = String::from("(");
            for (index, triangle) in mesh.triangles.iter().enumerate() {
                if index != 0 {
                    faces.push(',');
                }
                // The shared native helper uses zero-based indices; IFC uses one-based.
                write!(
                    faces,
                    "({},{},{})",
                    u64::from(triangle[0]) + 1,
                    u64::from(triangle[1]) + 1,
                    u64::from(triangle[2]) + 1,
                )
                .expect("writing to a String cannot fail");
            }
            faces.push(')');
            let solid = self.add(
                "IFCTRIANGULATEDFACESET",
                format!("#{points},$,.T.,{faces},$"),
            );
            if let Some(material) =
                material.or_else(|| mesh.surfaces.first().and_then(|surface| surface.material))
            {
                let style = self.material_style(material)?;
                self.add("IFCSTYLEDITEM", format!("#{solid},(#{style}),$"));
            }
            if !items.is_empty() {
                items.push(',');
            }
            write!(items, "#{solid}").expect("writing to a String cannot fail");
            self.check_budget()?;
        }
        let shape = self.add(
            "IFCSHAPEREPRESENTATION",
            format!("#{context},'Body','Tessellation',({items})"),
        );
        let definition = self.add("IFCPRODUCTDEFINITIONSHAPE", format!("$,$,(#{shape})"));
        self.check_budget()?;
        Ok(definition)
    }
    fn point(&mut self, x: f64, y: f64, z: f64) -> u32 {
        self.add("IFCCARTESIANPOINT", format!("({x:?},{y:?},{z:?})"))
    }
    fn axis(&mut self, x: f64, y: f64, z: f64, dx: f64, dy: f64) -> u32 {
        let p = self.point(x, y, z);
        let direction = self.add("IFCDIRECTION", format!("({dx:?},{dy:?},0.)"));
        let up = self.add("IFCDIRECTION", "(0.,0.,1.)".into());
        self.add("IFCAXIS2PLACEMENT3D", format!("#{p},#{up},#{direction}"))
    }
    fn placement(&mut self, parent: Option<u32>, xyz: [f64; 3], xy: [f64; 2]) -> u32 {
        let a = self.axis(xyz[0], xyz[1], xyz[2], xy[0], xy[1]);
        self.add(
            "IFCLOCALPLACEMENT",
            format!("{},#{a}", parent.map_or("$".into(), |p| format!("#{p}"))),
        )
    }
    fn opening_body(
        &mut self,
        context: u32,
        width: f64,
        height: f64,
        depth: f64,
        family: &OpeningFamily,
    ) -> Result<u32> {
        // Profile XY is wall XZ; profile +Z points across the wall toward -Y.
        self.check_budget()?;
        let profile = if family.host_cut == os_model::OpeningHostCut::Profile {
            ensure(
                (3..=OpeningFamily::MAX_VERTICES).contains(&family.cut_profile.len()),
                "IFC opening cut profile needs 3-32 vertices",
            )?;
            let mut points = String::new();
            let mut first = None;
            for point in &family.cut_profile {
                // Check before and after each bounded point row, rather than
                // accumulating a profile after the file budget is exhausted.
                self.check_budget()?;
                let x = point.x * width;
                let y = point.y * height;
                ensure(
                    x.is_finite() && y.is_finite(),
                    "IFC opening cut point overflow",
                )?;
                let id = self.add("IFCCARTESIANPOINT", format!("({x:?},{y:?})"));
                self.check_budget()?;
                first.get_or_insert(id);
                if !points.is_empty() {
                    points.push(',');
                }
                write!(points, "#{id}").expect("writing to a String cannot fail");
            }
            write!(
                points,
                ",#{}",
                first.expect("validated nonempty cut profile")
            )
            .expect("writing to a String cannot fail");
            let curve = self.add("IFCPOLYLINE", format!("({points})"));
            self.add("IFCARBITRARYCLOSEDPROFILEDEF", format!(".AREA.,$,#{curve}"))
        } else {
            let center = self.add(
                "IFCCARTESIANPOINT",
                format!("({:?},{:?})", width / 2., height / 2.),
            );
            let pa = self.add("IFCAXIS2PLACEMENT2D", format!("#{center},$"));
            self.add(
                "IFCRECTANGLEPROFILEDEF",
                format!(".AREA.,$,#{pa},{width:?},{height:?}"),
            )
        };
        let origin = self.point(0., depth / 2., 0.);
        let across = self.add("IFCDIRECTION", "(0.,-1.,0.)".into());
        let along = self.add("IFCDIRECTION", "(1.,0.,0.)".into());
        let axis = self.add(
            "IFCAXIS2PLACEMENT3D",
            format!("#{origin},#{across},#{along}"),
        );
        let extrusion = self.add("IFCDIRECTION", "(0.,0.,1.)".into());
        let solid = self.add(
            "IFCEXTRUDEDAREASOLID",
            format!("#{profile},#{axis},#{extrusion},{depth:?}"),
        );
        let shape = self.add(
            "IFCSHAPEREPRESENTATION",
            format!("#{context},'Body','SweptSolid',(#{solid})"),
        );
        let definition = self.add("IFCPRODUCTDEFINITIONSHAPE", format!("$,$,(#{shape})"));
        self.check_budget()?;
        Ok(definition)
    }
    fn door_panel(&mut self, fraction: f64, position: &str) -> u32 {
        self.add(
            "IFCDOORPANELPROPERTIES",
            format!(
                "'{}',$,$,$,$,.SWINGING.,{fraction:?},.{position}.,$",
                guid(Id::new())
            ),
        )
    }
    fn window_panel(&mut self, operation: &str, position: &str) -> u32 {
        self.add(
            "IFCWINDOWPANELPROPERTIES",
            format!(
                "'{}',$,$,$,.{operation}.,.{position}.,$,$,$",
                guid(Id::new())
            ),
        )
    }
    fn paired_casement_lining(
        &mut self,
        width: f64,
        start_fraction: f64,
        mullion_width: f64,
        frame_width: f64,
    ) -> u32 {
        let offset = crate::paired_casement_mullion_offset(
            width,
            start_fraction,
            mullion_width,
            frame_width,
        );
        self.add(
            "IFCWINDOWLININGPROPERTIES",
            format!(
                "'{}',$,$,'OpenStructure.PairedCasement.v1;start_fraction={start_fraction:?}',$,$,$,{mullion_width:?},$,$,{offset:?},$,$,$,$,$",
                guid(Id::new())
            ),
        )
    }
    fn closed_curve(&mut self, ring: &[os_core::Point2], max_vertices: usize) -> Result<u32> {
        ensure(
            (3..=max_vertices).contains(&ring.len()) && ring.iter().all(|point| point.is_finite()),
            "IFC closed profile exceeds finite native vertex bounds",
        )?;
        let mut points = String::new();
        let mut first = None;
        for point in ring {
            self.check_budget()?;
            let id = self.add(
                "IFCCARTESIANPOINT",
                format!("({:?},{:?})", point.x, point.y),
            );
            first.get_or_insert(id);
            if !points.is_empty() {
                points.push(',');
            }
            write!(points, "#{id}").expect("writing to a String cannot fail");
            self.check_budget()?;
        }
        write!(
            points,
            ",#{}",
            first.expect("validated nonempty closed ring")
        )
        .expect("writing to a String cannot fail");
        let curve = self.add("IFCPOLYLINE", format!("({points})"));
        self.check_budget()?;
        Ok(curve)
    }
    fn flight_body(
        &mut self,
        context: u32,
        run: f64,
        rise: f64,
        thickness: f64,
        width: f64,
        risers: Option<u32>,
    ) -> Result<(u32, u32)> {
        let outline = crate::flight_outline(run, rise, thickness, risers);
        let max_vertices = risers.map_or(4, |n| 3 * n as usize + 4);
        let curve = self.closed_curve(&outline, max_vertices)?;
        let profile = self.add("IFCARBITRARYCLOSEDPROFILEDEF", format!(".AREA.,$,#{curve}"));
        // Section XY maps to flight X/Z, and local extrusion +Z maps to -Y.
        let origin = self.point(0., width / 2., 0.);
        let axis = self.add("IFCDIRECTION", "(0.,-1.,0.)".into());
        let along = self.add("IFCDIRECTION", "(1.,0.,0.)".into());
        let position = self.add("IFCAXIS2PLACEMENT3D", format!("#{origin},#{axis},#{along}"));
        let extrusion = self.add("IFCDIRECTION", "(0.,0.,1.)".into());
        let solid = self.add(
            "IFCEXTRUDEDAREASOLID",
            format!("#{profile},#{position},#{extrusion},{width:?}"),
        );
        let shape = self.add(
            "IFCSHAPEREPRESENTATION",
            format!("#{context},'Body','SweptSolid',(#{solid})"),
        );
        let representation = self.add("IFCPRODUCTDEFINITIONSHAPE", format!("$,$,(#{shape})"));
        self.check_budget()?;
        Ok((representation, solid))
    }
    fn grid_curve(&mut self, axis: &os_model::Grid) -> Result<u32> {
        self.check_budget()?;
        let start = self.add(
            "IFCCARTESIANPOINT",
            format!(
                "({:?},{:?})",
                axis.parameters.start.x, axis.parameters.start.y
            ),
        );
        let end = self.add(
            "IFCCARTESIANPOINT",
            format!("({:?},{:?})", axis.parameters.end.x, axis.parameters.end.y),
        );
        let curve = self.add("IFCPOLYLINE", format!("(#{start},#{end})"));
        self.check_budget()?;
        Ok(curve)
    }
    fn building_grids(
        &mut self,
        axes: &[&os_model::Grid],
        context: u32,
        building: u32,
        building_placement: u32,
    ) -> Result<()> {
        use crate::GridAxisRelation::{Parallel, Perpendicular};
        if axes.is_empty() {
            return Ok(());
        }
        let relation = |a: &os_model::Grid, b: &os_model::Grid| {
            crate::grid_axis_relation(
                a.parameters.start,
                a.parameters.end,
                b.parameters.start,
                b.parameters.end,
            )
        };
        // BTreeMap native order is stable. Each family's first axis is its
        // representative; never rotate, reverse, extend or fabricate axes.
        let mut families: Vec<Vec<&os_model::Grid>> = Vec::new();
        for &axis in axes {
            if let Some(family) = families
                .iter_mut()
                .find(|family| relation(family[0], axis) == Parallel)
            {
                family.push(axis);
            } else {
                families.push(vec![axis]);
            }
        }
        // Near-parallel classification need not be transitive. Verify every
        // within-family and cross-family pair before claiming an IFC grid.
        let consistent = families.len() == 2
            && families.iter().all(|family| {
                family
                    .iter()
                    .enumerate()
                    .all(|(i, a)| family[i + 1..].iter().all(|b| relation(a, b) == Parallel))
            })
            && families[0]
                .iter()
                .all(|a| families[1].iter().all(|b| relation(a, b) != Parallel));
        let mut contained = Vec::new();
        if consistent {
            let rectangular = families[0]
                .iter()
                .all(|a| families[1].iter().all(|b| relation(a, b) == Perpendicular));
            let mut curves = Vec::new();
            let mut groups = Vec::new();
            let mut identities = Vec::new();
            for family in &families {
                let mut group = Vec::new();
                for axis in family {
                    let curve = self.grid_curve(axis)?;
                    let grid_axis = self.add(
                        "IFCGRIDAXIS",
                        format!("{},#{curve},.T.", quote(&axis.parameters.name)),
                    );
                    curves.push(format!("#{curve}"));
                    group.push(format!("#{grid_axis}"));
                    identities.push(guid(axis.id()));
                    self.check_budget()?;
                }
                groups.push(group.join(","));
            }
            let curve_set = self.add("IFCGEOMETRICCURVESET", format!("({})", curves.join(",")));
            let shape = self.add(
                "IFCSHAPEREPRESENTATION",
                format!("#{context},'FootPrint','GeometricCurveSet',(#{curve_set})"),
            );
            let representation = self.add("IFCPRODUCTDEFINITIONSHAPE", format!("$,$,(#{shape})"));
            let placement = self.placement(Some(building_placement), [0., 0., 0.], [1., 0.]);
            let description = quote(&format!(
                "OpenStructure.BuildingGrid.v1;axes={}",
                identities.join(",")
            ));
            let predefined = if rectangular {
                "RECTANGULAR"
            } else {
                "IRREGULAR"
            };
            contained.push(self.add("IFCGRID", format!("'{}',$,'Architectural grids',{description},$,#{placement},#{representation},({}),({}),$,.{predefined}.", guid(Id::new()), groups[0], groups[1])));
        } else {
            for axis in axes {
                let curve = self.grid_curve(axis)?;
                let curve_set = self.add("IFCGEOMETRICCURVESET", format!("(#{curve})"));
                let shape = self.add(
                    "IFCSHAPEREPRESENTATION",
                    format!("#{context},'Annotation','Annotation2D',(#{curve_set})"),
                );
                let representation =
                    self.add("IFCPRODUCTDEFINITIONSHAPE", format!("$,$,(#{shape})"));
                let placement = self.placement(Some(building_placement), [0., 0., 0.], [1., 0.]);
                contained.push(self.add(
                    "IFCANNOTATION",
                    format!(
                        "'{}',$,{},$,'OpenStructure.GridDatum',#{placement},#{representation}",
                        guid(axis.id()),
                        quote(&axis.parameters.name)
                    ),
                ));
                self.check_budget()?;
            }
        }
        self.relation(building, &contained, true);
        self.check_budget()
    }
    fn property_set(&mut self, name: &str, owner: u32, properties: &[u32]) -> Result<()> {
        ensure(!properties.is_empty(), "IFC property set must not be empty")?;
        let properties = properties
            .iter()
            .map(|id| format!("#{id}"))
            .collect::<Vec<_>>()
            .join(",");
        let set = self.add(
            "IFCPROPERTYSET",
            format!("'{}',$,{},$,({properties})", guid(Id::new()), quote(name)),
        );
        self.add(
            "IFCRELDEFINESBYPROPERTIES",
            format!("'{}',$,$,$,(#{owner}),#{set}", guid(Id::new())),
        );
        self.check_budget()
    }
    fn relation(&mut self, parent: u32, children: &[u32], containment: bool) {
        if children.is_empty() {
            return;
        }
        let list = children
            .iter()
            .map(|n| format!("#{n}"))
            .collect::<Vec<_>>()
            .join(",");
        let tail = if containment {
            format!("({list}),#{parent}")
        } else {
            format!("#{parent},({list})")
        };
        self.add(
            if containment {
                "IFCRELCONTAINEDINSPATIALSTRUCTURE"
            } else {
                "IFCRELAGGREGATES"
            },
            format!("'{}',$,$,$,{tail}", guid(Id::new())),
        );
    }
}

// IFC4 swing is toward filling +Y. A 180-degree yaw reverses both X and Y,
// so the native jamb must be inverted when determining the IFC hinge side.
fn local_left(hinge: DoorHinge, swing: DoorSwing) -> bool {
    (hinge == DoorHinge::Start) != (swing == DoorSwing::Right)
}

fn operation(kind: OpeningKind, hinge: DoorHinge, swing: DoorSwing) -> &'static str {
    if kind == OpeningKind::Window {
        "SINGLE_PANEL"
    } else if local_left(hinge, swing) {
        "SINGLE_SWING_LEFT"
    } else {
        "SINGLE_SWING_RIGHT"
    }
}

fn validate_supported_family(
    family: &OpeningFamily,
    kind: OpeningKind,
    typed: bool,
    pane_position: WindowPanePosition,
) -> Result<()> {
    let mut supported = OpeningFamily::default();
    if typed {
        supported.panel_material = family.panel_material;
        supported.frame_material = family.frame_material;
        if kind == OpeningKind::Door {
            supported.door_leaves = family.door_leaves;
        }
        supported.profile = family.profile.clone();
        supported.cut_profile = family.cut_profile.clone();
        supported.host_cut = family.host_cut;
        supported.depth = family.depth;
        supported.frame_width = family.frame_width;
        supported.frame_depth = family.frame_depth;
        supported.side_lite = family.side_lite.clone();
        supported.extrusions = family.extrusions.clone();
    }
    let supported_alignment =
        (typed && kind == OpeningKind::Window) || pane_position == WindowPanePosition::Center;
    if *family != supported || !supported_alignment {
        return Err(os_core::Error::Unsupported("IFC hosted openings require the default family apart from supported typed profiles, construction, material roles, window alignment, side-lites, accessories and paired door leaves".into()));
    }
    Ok(())
}

mod scope;

fn validate_capture_budget(m: &Model) -> Result<()> {
    ensure(
        m.sites.len()
            + m.buildings.len()
            + m.levels.len()
            + m.walls.len()
            + m.floors.len()
            + m.columns.len()
            + m.stairs.len()
            + m.ramps.len()
            + m.railings.len()
            + m.railing_types.len()
            + m.grids.len()
            + m.phases.len()
            + m.element_lifecycles.len()
            + m.openings.len()
            + m.opening_types.len()
            + m.length_parameters.len()
            + m.wall_types.len()
            + m.wall_types
                .values()
                .map(|ty| ty.parameters.layers.len())
                .sum::<usize>()
            < 3000,
        "IFC subset supports fewer than 3000 spatial/wall/floor/column/flight/railing/grid/opening/type/layer/parameter/phase/lifecycle entities",
    )?;
    Ok(())
}

pub fn export_at_phase(m: &Model, target: Id) -> Result<Exchange<Vec<u8>>> {
    export_scoped(m, Some(target))
}

pub fn export(m: &Model) -> Result<Exchange<Vec<u8>>> {
    export_scoped(m, None)
}

fn export_scoped(m: &Model, target: Option<Id>) -> Result<Exchange<Vec<u8>>> {
    m.validate()?;
    // Phase capture must not evade the whole-source subset bound.
    if target.is_some() {
        validate_capture_budget(m)?;
    }
    let scope = scope::Occurrences::capture(m, target)?;
    let evaluated_parameters = os_model::evaluate_parameters(&m.length_parameters)?;
    let resolved_types: BTreeMap<_, _> = m
        .opening_types
        .keys()
        .map(|id| Ok((*id, m.resolve_opening_type(*id)?.parameters)))
        .collect::<Result<_>>()?;
    let mut parameter_names = BTreeSet::new();
    for parameter in m.length_parameters.values() {
        ensure(
            parameter.parameters.name.chars().count() <= 255,
            "IFC parameter Label names must not exceed 255 characters",
        )?;
        ensure(
            parameter_names.insert(parameter.parameters.name.as_str()),
            "IFC project parameter property names must be unique",
        )?;
    }
    if !m.wall_joins.is_empty() {
        return Err(os_core::Error::Unsupported(
            "IFC wall export cannot preserve explicit butt joins; keep the native .osb document"
                .into(),
        ));
    }
    if !m.casework.is_empty() || !m.casework_types.is_empty() {
        return Err(os_core::Error::Unsupported(
            "IFC export does not support native casework or types; keep the native .osb document"
                .into(),
        ));
    }
    if !m.curtain_systems.is_empty()
        || !m.curtain_panel_types.is_empty()
        || !m.curtain_mullion_types.is_empty()
    {
        return Err(os_core::Error::Unsupported(
            "IFC export cannot preserve curtain systems or types; keep the native .osb document"
                .into(),
        ));
    }
    if !m.roofs.is_empty() {
        return Err(os_core::Error::Unsupported(
            "IFC export does not support native roofs; keep the native .osb document".into(),
        ));
    }
    if !m.ceilings.is_empty() {
        return Err(os_core::Error::Unsupported(
            "IFC export does not support native ceilings; keep the native .osb document".into(),
        ));
    }
    if !m.ceilings.is_empty() {
        return Err(os_core::Error::Unsupported(
            "IFC export does not support native ceilings; keep the native .osb document".into(),
        ));
    }
    // Validate library types without inventing a host or fixture occurrence.
    for parameters in resolved_types.values() {
        validate_supported_family(
            &parameters.family,
            parameters.kind,
            true,
            parameters.pane_position,
        )?;
    }
    for owner in m.element_lifecycles.keys() {
        if !m.walls.contains_key(owner)
            && !m.openings.contains_key(owner)
            && !m.floors.contains_key(owner)
            && !m.columns.contains_key(owner)
            && !m.stairs.contains_key(owner)
            && !m.ramps.contains_key(owner)
            && !m.railings.contains_key(owner)
        {
            return Err(os_core::Error::Unsupported("IFC lifecycle owner must export as IFCWALL, IFCDOOR, IFCWINDOW, IFCSLAB, IFCCOLUMN, IFCSTAIRFLIGHT, IFCRAMPFLIGHT or IFCRAILING; keep the native .osb document".into()));
        }
    }
    let mut type_operations = BTreeMap::new();
    for e in m
        .openings
        .values()
        .filter(|opening| scope.includes(opening.id()))
    {
        let p = m.resolve_opening(&e.parameters)?;
        validate_supported_family(&p.family, p.kind, p.type_id.is_some(), p.pane_position)?;
        if let Some(id) = p.type_id {
            if p.family.side_lite.is_some() {
                // Sidelight types carry operation/layout in bounded metadata;
                // occurrence hinge and lite pins preserve native instance intent.
                type_operations.insert(id, ("USERDEFINED", None));
                continue;
            }
            if let os_model::WindowOperation::PairedCasement { start_fraction, .. } =
                p.window_operation
                && start_fraction != 0.5
                && p.width != resolved_types[&id].width
            {
                return Err(os_core::Error::Unsupported(
                    "IFC cannot preserve an off-center paired casement whose effective width differs from its type width".into(),
                ));
            }
            let layout = match p.family.door_leaves {
                DoorLeaves::Single => (operation(p.kind, p.hinge, p.swing), None),
                DoorLeaves::Paired { active_fraction } => {
                    let inactive = 1.0 - active_fraction;
                    let widths = if local_left(p.hinge, p.swing) {
                        [active_fraction, inactive]
                    } else {
                        [inactive, active_fraction]
                    };
                    ("DOUBLE_DOOR_SINGLE_SWING", Some(widths))
                }
            };
            if type_operations
                .insert(id, layout)
                .is_some_and(|old| old != layout)
            {
                return Err(os_core::Error::Unsupported("IFC shared door type requires one operation type; native instances require conflicting IFC hands or panel widths (type splitting is not supported)".into()));
            }
        }
    }
    let unplaced_types: BTreeSet<_> = m
        .opening_types
        .keys()
        .filter(|id| !type_operations.contains_key(*id))
        .copied()
        .collect();
    for id in &unplaced_types {
        let parameters = &resolved_types[id];
        let layout = if parameters.family.side_lite.is_some() {
            ("USERDEFINED", None)
        } else if let DoorLeaves::Paired { active_fraction } = parameters.family.door_leaves {
            (
                "DOUBLE_DOOR_SINGLE_SWING",
                Some([active_fraction, 1. - active_fraction]),
            )
        } else if parameters.kind == OpeningKind::Door {
            // An unplaced single door has no authored occurrence hand.
            ("NOTDEFINED", None)
        } else {
            ("SINGLE_PANEL", None)
        };
        type_operations.insert(*id, layout);
    }
    if !m.extensions.is_empty() {
        return Err(os_core::Error::Unsupported(format!(
            "IFC wall export has no mapping for {} plugin elements; keep the native .osb document",
            m.extensions.len()
        )));
    }
    let referenced_materials: BTreeSet<_> = m
        .opening_types
        .values()
        .flat_map(|ty| {
            [
                ty.parameters.family.panel_material,
                ty.parameters.family.frame_material,
                ty.parameters
                    .family
                    .side_lite
                    .as_ref()
                    .and_then(|lite| lite.material),
            ]
        })
        .flatten()
        .chain(m.opening_types.values().flat_map(|ty| {
            ty.parameters
                .family
                .extrusions
                .iter()
                .filter_map(|accessory| accessory.material)
        }))
        .chain(
            m.walls
                .values()
                .filter(|wall| scope.includes(wall.id()))
                .filter_map(|wall| wall.parameters.material),
        )
        .chain(
            m.railing_types
                .values()
                .filter_map(|ty| ty.parameters.material),
        )
        .chain(
            m.stairs
                .values()
                .filter(|flight| scope.includes(flight.id()))
                .filter_map(|flight| flight.parameters.material),
        )
        .chain(
            m.ramps
                .values()
                .filter(|flight| scope.includes(flight.id()))
                .filter_map(|flight| flight.parameters.material),
        )
        .chain(
            m.columns
                .values()
                .filter(|column| scope.includes(column.id()))
                .filter_map(|column| column.parameters.material),
        )
        .chain(
            m.floors
                .values()
                .filter(|floor| scope.includes(floor.id()))
                .filter_map(|floor| floor.parameters.material),
        )
        .chain(m.wall_types.values().flat_map(|ty| {
            ty.parameters
                .layers
                .iter()
                .filter_map(|layer| layer.material)
        }))
        .collect();
    for id in &referenced_materials {
        ensure(
            m.materials[id].parameters.name.chars().count() <= 255,
            "IFC material Label names must not exceed 255 characters",
        )?;
    }
    for name in std::iter::once(m.project.parameters.name.as_str())
        .chain(m.sites.values().map(|e| e.parameters.name.as_str()))
        .chain(m.buildings.values().map(|e| e.parameters.name.as_str()))
        .chain(m.levels.values().map(|e| e.parameters.name.as_str()))
        .chain(m.walls.values().map(|e| e.parameters.name.as_str()))
        .chain(m.floors.values().map(|e| e.parameters.name.as_str()))
        .chain(m.columns.values().map(|e| e.parameters.name.as_str()))
        .chain(m.stairs.values().map(|e| e.parameters.name.as_str()))
        .chain(m.ramps.values().map(|e| e.parameters.name.as_str()))
        .chain(m.railings.values().map(|e| e.parameters.name.as_str()))
        .chain(m.railing_types.values().map(|e| e.parameters.name.as_str()))
        .chain(m.grids.values().map(|e| e.parameters.name.as_str()))
        .chain(m.phases.values().map(|e| e.parameters.name.as_str()))
        .chain(m.openings.values().map(|e| e.parameters.name.as_str()))
        .chain(m.opening_types.values().map(|e| e.parameters.name.as_str()))
        .chain(m.wall_types.values().map(|ty| ty.parameters.name.as_str()))
        .chain(
            m.wall_types
                .values()
                .flat_map(|ty| ty.parameters.layers.iter().map(|layer| layer.name.as_str())),
        )
    {
        ensure(
            name.chars().count() <= 255,
            "IFC Label names must not exceed 255 characters",
        )?;
    }
    validate_capture_budget(m)?;
    let mut warnings = Vec::new();
    if !m.openings.is_empty() {
        warnings.push("Hosted opening voids, filling identity/dimensions/orientation and supported shared type operations are exported. Filling Body tessellation preserves geometry at the authored pose, with one face set per solid. Supported typed component/cut profiles, host-cut mode, panel/pane depth, frame width/depth and window default alignment are preserved in type metadata, with explicit occurrence pane pins retained. Profile-cut voids, tessellation and surface styles carry the actual supported construction and authored-pose geometry. Other native parametric family semantics are omitted; tessellation alone does not preserve an editable native family. Keep the native .osb document.".into());
    }
    if m.opening_types
        .values()
        .any(|ty| ty.parameters.family.side_lite.is_some())
    {
        warnings.push("Typed side-lites use the bounded OpenStructure.Sidelight USERDEFINED classification. Native side-lite/operation metadata and occurrence hinge/lite pins preserve intent; tessellation preserves actual component geometry. Explicit Lite material roles are exported, with Panel fallback when absent; generic IFC readers may not reconstruct this custom layout.".into());
    }
    if m.opening_types
        .values()
        .any(|ty| !ty.parameters.family.extrusions.is_empty())
    {
        warnings.push("Typed opening accessories preserve ordered native identities, names, profiles, dimensions and attachments in bounded type metadata, with explicit Accessory material roles. Checked filling Body tessellation carries their authored-pose geometry in native solid order. Raw accessory driver bindings and the project Length/Scalar graph are preserved; keep the native .osb document.".into());
    }
    if !unplaced_types.is_empty() {
        warnings.push(format!("{} unplaced opening type(s) are preserved with explicit OpenStructure unplaced metadata, editable family/material/driver data and effective type dimensions. No fixture Body or empty type relationship is exported; unplaced single doors have no occurrence hand.", unplaced_types.len()));
    }
    if !m.length_parameters.is_empty() {
        warnings.push("The complete bounded project Length/Scalar parameter graph, including unused parameters, exact literals/formulas and opening-type/accessory drivers, is exported in OpenStructure metadata. IFC property values contain checked evaluated measures; generic IFC readers may not reconstruct the native driver graph.".into());
    }
    if !m.opening_clearances.is_empty() {
        warnings.push("Host-end clearance locks are preserved in OpenStructure metadata and checked against IFC opening placement. Other IFC readers can use the placement and dimensions.".into());
    }
    if !m.wall_types.is_empty() {
        warnings.push("Compound straight wall types, ordered layer identities/functions/thicknesses/materials, assignment flips and dormant legacy base thickness/material are exported. Occurrence Body is a gross effective-thickness prism with a separate Axis; individual layer geometry and cut patterns are not represented. Keep the native .osb document.".into());
    }
    if !m.grids.is_empty() {
        warnings.push(format!("{} native architectural grid axes are exported in building-local coordinates. Consistent two-direction families use IFCGRID with native axis identities in OpenStructure metadata; single-direction, three-or-more-direction or ambiguous families use one OpenStructure.GridDatum annotation per native datum, without fabricated axes. Generic IFC readers may not reconstruct fallback annotations as editable grids.", m.grids.len()));
    }
    if !m.plugin_requirements.is_empty() {
        warnings.push("Native plugin requirement records are not exported.".into());
    }
    if !m.views.is_empty() {
        warnings.push("Native views are not exported; import creates a default 3D view.".into());
    }
    if !referenced_materials.is_empty() {
        warnings.push("Referenced railing-type, flight, column, floor, wall, wall-layer and dormant base materials and opening-type Panel/Frame/Lite/Accessory roles, with material identities, names, densities and RGB colors, are exported. Opaque surface styles apply to railing members, flight, column and floor solids, homogeneous uncut wall solids and filling tessellation; compound wall prisms have no single surface style. Other native material semantics are not represented; keep the native .osb document.".into());
    }
    let omitted_materials = m.materials.len() - referenced_materials.len();
    if omitted_materials != 0 {
        warnings.push(format!(
            "{omitted_materials} native material(s) not referenced by supported railing types, flights, columns, floors, walls, wall layers, dormant base metadata or opening-type Panel/Frame/Lite/Accessory roles are not exported; keep the native .osb document."
        ));
    }
    if !m.material_patterns.is_empty()
        || m.materials
            .values()
            .any(|material| material.parameters.cut_pattern.is_some())
    {
        warnings.push("Native material cut patterns and their assignments are not exported; keep the native .osb document.".into());
    }
    let headers = std::iter::once(&m.project.header)
        .chain(m.sites.values().map(|e| &e.header))
        .chain(m.buildings.values().map(|e| &e.header))
        .chain(m.levels.values().map(|e| &e.header))
        .chain(m.walls.values().map(|e| &e.header))
        .chain(m.floors.values().map(|e| &e.header))
        .chain(m.columns.values().map(|e| &e.header))
        .chain(m.stairs.values().map(|e| &e.header))
        .chain(m.ramps.values().map(|e| &e.header))
        .chain(m.railings.values().map(|e| &e.header))
        .chain(m.railing_types.values().map(|e| &e.header))
        .chain(m.grids.values().map(|e| &e.header))
        .chain(m.phases.values().map(|e| &e.header))
        .chain(m.openings.values().map(|e| &e.header))
        .chain(m.opening_types.values().map(|e| &e.header))
        .chain(m.length_parameters.values().map(|e| &e.header))
        .chain(m.wall_types.values().map(|e| &e.header))
        .chain(
            referenced_materials
                .iter()
                .map(|id| &m.materials[id].header),
        );
    if headers
        .into_iter()
        .any(|h| !h.properties.is_empty() || !h.relationships.is_empty())
    {
        warnings.push(
            "Extensible properties and additional named relationships are not exported.".into(),
        );
    }
    if let Some(target) = target {
        warnings.push(format!(
            "Physical phase snapshot: {} ({target}). Elements outside this phase, including dependents whose hosts are absent, are omitted; the full phase catalog and library metadata are retained. Keep the original .osb for all phases.",
            m.phases[&target].parameters.name
        ));
    }
    let mut w = Writer::default();
    for id in &referenced_materials {
        w.material(*id, &m.materials[id].parameters)?;
    }
    let world = w.axis(0., 0., 0., 1., 0.);
    let context = w.add(
        "IFCGEOMETRICREPRESENTATIONCONTEXT",
        format!("$,'Model',3,1.E-7,#{world},$"),
    );
    let metre = w.add("IFCSIUNIT", "*,.LENGTHUNIT.,$,.METRE.".into());
    let units = w.add("IFCUNITASSIGNMENT", format!("(#{metre})"));
    let project = w.add(
        "IFCPROJECT",
        format!(
            "'{}',$,{},$,$,$,$,(#{context}),#{units}",
            guid(m.project.id()),
            quote(&m.project.parameters.name)
        ),
    );
    if !m.length_parameters.is_empty() {
        let mut properties = String::new();
        for parameter in m.length_parameters.values() {
            w.check_budget()?;
            let effective = evaluated_parameters[&parameter.id()];
            ensure(
                effective.value.is_finite() && effective.unit == parameter.parameters.unit,
                "IFC evaluated parameter unit/value mismatch",
            )?;
            let measure = match effective.unit {
                os_model::LengthUnit::Metres => "IFCLENGTHMEASURE",
                os_model::LengthUnit::Scalar => "IFCREAL",
            };
            let property = w.add(
                "IFCPROPERTYSINGLEVALUE",
                format!(
                    "{},{},{measure}({:?}),$",
                    quote(&parameter.parameters.name),
                    quote(&crate::encode_length_parameter_description(
                        parameter.id(),
                        &parameter.parameters
                    )),
                    effective.value,
                ),
            );
            if !properties.is_empty() {
                properties.push(',');
            }
            write!(properties, "#{property}").expect("writing to a String cannot fail");
            w.check_budget()?;
        }
        let set = w.add(
            "IFCPROPERTYSET",
            format!(
                "'{}',$,{},$,({properties})",
                guid(Id::new()),
                quote(crate::LENGTH_SET_NAME)
            ),
        );
        w.add(
            "IFCRELDEFINESBYPROPERTIES",
            format!("'{}',$,$,$,(#{project}),#{set}", guid(Id::new())),
        );
        w.check_budget()?;
    }
    let mut phase_properties = Vec::new();
    for phase in m.ordered_phases() {
        w.check_budget()?;
        phase_properties.push(w.add(
            "IFCPROPERTYSINGLEVALUE",
            format!(
                "{},{},IFCINTEGER({}),$",
                quote(&phase.parameters.name),
                quote(&crate::phase_description(phase.id())),
                phase.parameters.order
            ),
        ));
        w.check_budget()?;
    }
    w.property_set(crate::PHASE_SET_NAME, project, &phase_properties)?;
    let mut entities = BTreeMap::from([(m.project.id(), project)]);
    let mut placements = BTreeMap::new();
    for e in m.sites.values() {
        let p = w.placement(None, [0., 0., 0.], [1., 0.]);
        placements.insert(e.id(), p);
        let id = w.add(
            "IFCSITE",
            format!(
                "'{}',$,{},$,$,#{p},$,$,.ELEMENT.,$,$,$,$,$",
                guid(e.id()),
                quote(&e.parameters.name)
            ),
        );
        entities.insert(e.id(), id);
    }
    for e in m.buildings.values() {
        let p = w.placement(Some(placements[&e.parameters.site]), [0., 0., 0.], [1., 0.]);
        placements.insert(e.id(), p);
        let id = w.add(
            "IFCBUILDING",
            format!(
                "'{}',$,{},$,$,#{p},$,$,.ELEMENT.,$,$,$",
                guid(e.id()),
                quote(&e.parameters.name)
            ),
        );
        entities.insert(e.id(), id);
        let axes: Vec<_> = m
            .grids
            .values()
            .filter(|axis| axis.parameters.building == e.id())
            .collect();
        w.building_grids(&axes, context, id, p)?;
    }
    for e in m.levels.values() {
        let z = e.parameters.elevation;
        let p = w.placement(
            Some(placements[&e.parameters.building]),
            [0., 0., z],
            [1., 0.],
        );
        placements.insert(e.id(), p);
        let id = w.add(
            "IFCBUILDINGSTOREY",
            format!(
                "'{}',$,{},$,$,#{p},$,$,.ELEMENT.,{z:?}",
                guid(e.id()),
                quote(&e.parameters.name)
            ),
        );
        entities.insert(e.id(), id);
    }
    for floor in m
        .floors
        .values()
        .filter(|entity| scope.includes(entity.id()))
    {
        let v = &floor.parameters;
        // Fail closed on native triangulation/extrusion ambiguity before emitting a slab.
        let top_z = m.levels[&v.level].parameters.elevation + v.top_offset;
        os_geometry::floor_holes::extrude_floor_rings(&v.boundary, &v.holes, top_z, v.thickness)?
            .validate()?;
        w.check_budget()?;
        let placement = w.placement(Some(placements[&v.level]), [0., 0., v.top_offset], [1., 0.]);
        let outer = w.closed_curve(&v.boundary, 256)?;
        let profile = if v.holes.is_empty() {
            w.add("IFCARBITRARYCLOSEDPROFILEDEF", format!(".AREA.,$,#{outer}"))
        } else {
            let mut inner = String::new();
            for hole in &v.holes {
                let curve = w.closed_curve(hole, 256)?;
                if !inner.is_empty() {
                    inner.push(',');
                }
                write!(inner, "#{curve}").expect("writing to a String cannot fail");
            }
            w.add(
                "IFCARBITRARYPROFILEDEFWITHVOIDS",
                format!(".AREA.,$,#{outer},({inner})"),
            )
        };
        let axis = w.axis(0., 0., -v.thickness, 1., 0.);
        let up = w.add("IFCDIRECTION", "(0.,0.,1.)".into());
        let solid = w.add(
            "IFCEXTRUDEDAREASOLID",
            format!("#{profile},#{axis},#{up},{:?}", v.thickness),
        );
        let shape = w.add(
            "IFCSHAPEREPRESENTATION",
            format!("#{context},'Body','SweptSolid',(#{solid})"),
        );
        let representation = w.add("IFCPRODUCTDEFINITIONSHAPE", format!("$,$,(#{shape})"));
        let slab = w.add(
            "IFCSLAB",
            format!(
                "'{}',$,{},$,$,#{placement},#{representation},$,.FLOOR.",
                guid(floor.id()),
                quote(&v.name)
            ),
        );
        entities.insert(floor.id(), slab);
        w.direct_material(slab, solid, v.material)?;
        w.check_budget()?;
    }
    for column in m
        .columns
        .values()
        .filter(|entity| scope.includes(entity.id()))
    {
        let v = &column.parameters;
        os_geometry::columns::column_mesh(v, m.levels[&v.level].parameters.elevation)?;
        w.check_budget()?;
        let placement = w.placement(
            Some(placements[&v.level]),
            [v.center.x, v.center.y, v.base_offset],
            [1., 0.],
        );
        let profile = w.add(
            "IFCRECTANGLEPROFILEDEF",
            format!(".AREA.,$,$,{:?},{:?}", v.width, v.depth),
        );
        let axis = w.axis(0., 0., 0., 1., 0.);
        let up = w.add("IFCDIRECTION", "(0.,0.,1.)".into());
        let solid = w.add(
            "IFCEXTRUDEDAREASOLID",
            format!("#{profile},#{axis},#{up},{:?}", v.height),
        );
        let shape = w.add(
            "IFCSHAPEREPRESENTATION",
            format!("#{context},'Body','SweptSolid',(#{solid})"),
        );
        let representation = w.add("IFCPRODUCTDEFINITIONSHAPE", format!("$,$,(#{shape})"));
        let entity = w.add(
            "IFCCOLUMN",
            format!(
                "'{}',$,{},$,$,#{placement},#{representation},$,.COLUMN.",
                guid(column.id()),
                quote(&v.name)
            ),
        );
        entities.insert(column.id(), entity);
        w.direct_material(entity, solid, v.material)?;
        w.check_budget()?;
    }
    for stair in m
        .stairs
        .values()
        .filter(|entity| scope.includes(entity.id()))
    {
        let v = &stair.parameters;
        let dims = v.dimensions_in(m)?;
        os_geometry::stairs::stair_mesh(
            v,
            m.levels[&v.lower_level].parameters.elevation,
            m.levels[&v.upper_level].parameters.elevation,
        )?;
        w.check_budget()?;
        let direction = [
            (v.end.x - v.start.x) / dims.run,
            (v.end.y - v.start.y) / dims.run,
        ];
        let placement = w.placement(
            Some(placements[&v.lower_level]),
            [v.start.x, v.start.y, 0.],
            direction,
        );
        let (representation, solid) = w.flight_body(
            context,
            dims.run,
            dims.rise,
            v.structural_thickness,
            v.width,
            Some(v.riser_count),
        )?;
        let description = quote(&crate::flight_description(
            v.upper_level,
            v.end,
            v.structural_thickness,
        ));
        let entity = w.add("IFCSTAIRFLIGHT", format!("'{}',$,{},{description},$,#{placement},#{representation},$,{},{},{:?},{:?},.STRAIGHT.", guid(stair.id()), quote(&v.name), v.riser_count, v.riser_count, dims.riser_height, dims.going));
        entities.insert(stair.id(), entity);
        placements.insert(stair.id(), placement);
        w.direct_material(entity, solid, v.material)?;
    }
    for ramp in m
        .ramps
        .values()
        .filter(|entity| scope.includes(entity.id()))
    {
        let v = &ramp.parameters;
        let dims = v.dimensions_in(m)?;
        os_geometry::ramps::ramp_mesh(
            v,
            m.levels[&v.lower_level].parameters.elevation,
            m.levels[&v.upper_level].parameters.elevation,
        )?;
        w.check_budget()?;
        let direction = [
            (v.end.x - v.start.x) / dims.run,
            (v.end.y - v.start.y) / dims.run,
        ];
        let placement = w.placement(
            Some(placements[&v.lower_level]),
            [v.start.x, v.start.y, 0.],
            direction,
        );
        let (representation, solid) = w.flight_body(
            context,
            dims.run,
            dims.rise,
            v.structural_thickness,
            v.width,
            None,
        )?;
        let description = quote(&crate::flight_description(
            v.upper_level,
            v.end,
            v.structural_thickness,
        ));
        let entity = w.add(
            "IFCRAMPFLIGHT",
            format!(
                "'{}',$,{},{description},$,#{placement},#{representation},$,.STRAIGHT.",
                guid(ramp.id()),
                quote(&v.name)
            ),
        );
        entities.insert(ramp.id(), entity);
        w.direct_material(entity, solid, v.material)?;
    }
    for ty in m.railing_types.values() {
        ty.parameters.validate_in(m)?;
        let entity = w.add(
            "IFCRAILINGTYPE",
            format!(
                "'{}',$,{},{},$,$,$,$,$,.GUARDRAIL.",
                guid(ty.id()),
                quote(&ty.parameters.name),
                quote(&crate::encode_railing_type(&ty.parameters))
            ),
        );
        entities.insert(ty.id(), entity);
        if let Some(material_id) = ty.parameters.material {
            let material = w.materials[&material_id];
            w.add(
                "IFCRELASSOCIATESMATERIAL",
                format!("'{}',$,$,$,(#{entity}),#{material}", guid(Id::new())),
            );
        }
        w.check_budget()?;
    }
    let mut typed_railings: BTreeMap<Id, Vec<u32>> = BTreeMap::new();
    for railing in m
        .railings
        .values()
        .filter(|entity| scope.includes(entity.id()))
    {
        let v = &railing.parameters;
        v.validate_in(m)?;
        let material = m.railing_types[&v.railing_type].parameters.material;
        let meshes = crate::railing_meshes(v, m)?;
        let representation = w.tessellated_body(context, meshes, material)?;
        let placement = w.placement(Some(placements[&v.stair]), [0., 0., 0.], [1., 0.]);
        let entity = w.add(
            "IFCRAILING",
            format!(
                "'{}',$,{},{},$,#{placement},#{representation},$,.GUARDRAIL.",
                guid(railing.id()),
                quote(&v.name),
                quote(crate::railing_description(v.side))
            ),
        );
        entities.insert(railing.id(), entity);
        w.add(
            "IFCRELCONNECTSELEMENTS",
            format!(
                "'{}',$,$,$,$,#{},#{entity}",
                guid(Id::new()),
                entities[&v.stair]
            ),
        );
        typed_railings
            .entry(v.railing_type)
            .or_default()
            .push(entity);
        w.check_budget()?;
    }
    for (type_id, railings) in typed_railings {
        let occurrences = railings
            .iter()
            .map(|id| format!("#{id}"))
            .collect::<Vec<_>>()
            .join(",");
        w.add(
            "IFCRELDEFINESBYTYPE",
            format!(
                "'{}',$,$,$,({occurrences}),#{}",
                guid(Id::new()),
                entities[&type_id]
            ),
        );
        w.check_budget()?;
    }
    let mut wall_layer_sets = BTreeMap::new();
    for ty in m.wall_types.values() {
        let mut layers = String::new();
        for layer in &ty.parameters.layers {
            let material = layer
                .material
                .map_or_else(|| "$".into(), |id| format!("#{}", w.materials[&id]));
            let id = w.add(
                "IFCMATERIALLAYER",
                format!(
                    "{material},{:?},$,{},{},{},$",
                    layer.thickness,
                    quote(&layer.name),
                    quote(&format!("OpenStructure.Layer.v1;id={}", guid(layer.id))),
                    quote(crate::layer_function_name(layer.function)),
                ),
            );
            if !layers.is_empty() {
                layers.push(',');
            }
            write!(layers, "#{id}").expect("writing to a String cannot fail");
        }
        let set = w.add("IFCMATERIALLAYERSET", format!("({layers}),$,$"));
        let id = w.add(
            "IFCWALLTYPE",
            format!(
                "'{}',$,{},$,$,$,$,$,$,.STANDARD.",
                guid(ty.id()),
                quote(&ty.parameters.name)
            ),
        );
        entities.insert(ty.id(), id);
        wall_layer_sets.insert(ty.id(), set);
        w.add(
            "IFCRELASSOCIATESMATERIAL",
            format!("'{}',$,$,$,(#{id}),#{set}", guid(Id::new())),
        );
        w.check_budget()?;
    }
    let mut typed_walls: BTreeMap<Id, Vec<u32>> = BTreeMap::new();
    for e in m
        .walls
        .values()
        .filter(|entity| scope.includes(entity.id()))
    {
        let resolved = m.resolve_wall(e.id())?;
        let v = &resolved.parameters;
        let assignment = m.wall_type_assignments.get(&e.id());
        ensure(
            v.path.is_straight(),
            "IFC export of circular walls is not supported; native save preserves the analytic path",
        )?;
        let derived = match scope.members() {
            Some(members) => os_geometry::walls::NativeWall::from_model_scoped(m, e.id(), members)?,
            None => os_geometry::walls::NativeWall::from_model(m, e.id())?,
        };
        ensure(
            !derived.has_overlapping_opening_stations(),
            "IFC cannot export overlapping historical wall apertures together; export a physical phase",
        )?;
        // IFC void relationships subtract from the complete, uncut wall body.
        let len = v.length();
        ensure(
            derived.net_volume()?.is_finite(),
            "IFC wall volume overflow",
        )?;
        let p = w.placement(
            Some(placements[&v.level]),
            [v.start().x, v.start().y, 0.],
            [
                (v.end().x - v.start().x) / len,
                (v.end().y - v.start().y) / len,
            ],
        );
        placements.insert(e.id(), p);
        let cp = w.add("IFCCARTESIANPOINT", format!("({:?},0.)", len / 2.));
        let pa = w.add("IFCAXIS2PLACEMENT2D", format!("#{cp},$"));
        let profile = w.add(
            "IFCRECTANGLEPROFILEDEF",
            format!(".AREA.,$,#{pa},{len:?},{:?}", v.thickness),
        );
        let sa = w.axis(0., 0., 0., 1., 0.);
        let z = w.add("IFCDIRECTION", "(0.,0.,1.)".into());
        let solid = w.add(
            "IFCEXTRUDEDAREASOLID",
            format!("#{profile},#{sa},#{z},{:?}", v.height),
        );
        let shape = w.add(
            "IFCSHAPEREPRESENTATION",
            format!("#{context},'Body','SweptSolid',(#{solid})"),
        );
        let (definition, description) = if assignment.is_some() {
            let start = w.add("IFCCARTESIANPOINT", "(0.,0.)".into());
            let end = w.add("IFCCARTESIANPOINT", format!("({len:?},0.)"));
            let axis = w.add("IFCPOLYLINE", format!("(#{start},#{end})"));
            let axis_shape = w.add(
                "IFCSHAPEREPRESENTATION",
                format!("#{context},'Axis','Curve2D',(#{axis})"),
            );
            let definition = w.add(
                "IFCPRODUCTDEFINITIONSHAPE",
                format!("$,$,(#{shape},#{axis_shape})"),
            );
            let description = quote(&crate::compound_wall_description(
                e.parameters.thickness,
                e.parameters.material,
            ));
            (definition, description)
        } else {
            (
                w.add("IFCPRODUCTDEFINITIONSHAPE", format!("$,$,(#{shape})")),
                "$".into(),
            )
        };
        let wall = w.add(
            "IFCWALL",
            format!(
                "'{}',$,{},{description},$,#{p},#{definition},$,.NOTDEFINED.",
                guid(e.id()),
                quote(&v.name)
            ),
        );
        entities.insert(e.id(), wall);
        if let Some(assignment) = assignment {
            let set = wall_layer_sets[&assignment.type_id];
            let (direction, offset) = if assignment.flipped {
                ("NEGATIVE", v.thickness / 2.)
            } else {
                ("POSITIVE", -v.thickness / 2.)
            };
            let usage = w.add(
                "IFCMATERIALLAYERSETUSAGE",
                format!("#{set},.AXIS2.,.{direction}.,{offset:?},$"),
            );
            w.add(
                "IFCRELASSOCIATESMATERIAL",
                format!("'{}',$,$,$,(#{wall}),#{usage}", guid(Id::new())),
            );
            typed_walls
                .entry(assignment.type_id)
                .or_default()
                .push(wall);
        } else {
            // Style the complete wall extrusion, never its opening voids.
            w.direct_material(wall, solid, v.material)?;
        }
        w.check_budget()?;
    }
    for (type_id, walls) in typed_walls {
        let occurrences = walls
            .iter()
            .map(|id| format!("#{id}"))
            .collect::<Vec<_>>()
            .join(",");
        w.add(
            "IFCRELDEFINESBYTYPE",
            format!(
                "'{}',$,$,$,({occurrences}),#{}",
                guid(Id::new()),
                entities[&type_id]
            ),
        );
        w.check_budget()?;
    }
    for e in m.opening_types.values() {
        let resolved = &resolved_types[&e.id()];
        let door = e.parameters.kind == OpeningKind::Door;
        let kind = if door { "IFCDOORTYPE" } else { "IFCWINDOWTYPE" };
        let predefined = if door { "DOOR" } else { "WINDOW" };
        let (type_op, widths) = type_operations[&e.id()];
        let sidelight = e.parameters.family.side_lite.is_some();
        let (op, property_sets) = if sidelight {
            ("USERDEFINED", "$".into())
        } else {
            match (widths, e.parameters.kind, e.parameters.window_operation) {
                (Some([left, right]), _, _) => {
                    let left = w.door_panel(left, "LEFT");
                    let right = w.door_panel(right, "RIGHT");
                    (type_op, format!("(#{left},#{right})"))
                }
                (None, OpeningKind::Window, os_model::WindowOperation::Casement) => {
                    let panel = w.window_panel("SIDEHUNGLEFTHAND", "NOTDEFINED");
                    ("SINGLE_PANEL", format!("(#{panel})"))
                }
                (None, OpeningKind::Window, os_model::WindowOperation::Sliding) => {
                    let start = w.window_panel("SLIDINGHORIZONTAL", "LEFT");
                    let end = w.window_panel("FIXEDCASEMENT", "RIGHT");
                    ("DOUBLE_PANEL_VERTICAL", format!("(#{start},#{end})"))
                }
                (
                    None,
                    OpeningKind::Window,
                    os_model::WindowOperation::PairedCasement {
                        start_fraction,
                        mullion_width,
                    },
                ) => {
                    let left = w.window_panel("SIDEHUNGLEFTHAND", "LEFT");
                    let right = w.window_panel("SIDEHUNGRIGHTHAND", "RIGHT");
                    let lining = w.paired_casement_lining(
                        resolved.width,
                        start_fraction,
                        mullion_width,
                        e.parameters.family.frame_width,
                    );
                    (
                        "DOUBLE_PANEL_VERTICAL",
                        format!("(#{left},#{right},#{lining})"),
                    )
                }
                _ => (type_op, "$".into()),
            }
        };
        let user_defined = if sidelight {
            quote(crate::SIDELIGHT_CLASS)
        } else {
            "$".into()
        };
        let mut description = format!(
            "OpenStructure.Type.v3;width={:?};height={:?}{}",
            resolved.width,
            resolved.height,
            if door {
                String::new()
            } else {
                format!(";sill={:?}", resolved.sill)
            },
        );
        if let Some(profiles) = crate::encode_opening_profiles(&e.parameters.family) {
            description.push_str(";profiles=");
            description.push_str(&profiles);
        }
        if let Some(construction) = crate::encode_opening_construction(&e.parameters) {
            description.push_str(";construction=");
            description.push_str(&construction);
        }
        if let Some(sidelight) = crate::encode_sidelight(&e.parameters) {
            description.push_str(";sidelight=");
            description.push_str(&sidelight);
        }
        if let Some(accessories) =
            crate::encode_opening_accessories(&e.parameters.family.extrusions)
        {
            description.push_str(";accessories=");
            description.push_str(&accessories);
        }
        if let Some(bindings) = m.opening_type_length_bindings.get(&e.id()) {
            description.push_str(";lengths=");
            description.push_str(&crate::encode_opening_length_bindings(
                &e.parameters,
                *bindings,
            ));
        }
        if unplaced_types.contains(&e.id()) {
            description.push_str(";unplaced=1");
        }
        let description = quote(&description);
        let id = w.add(
            kind,
            format!(
                "'{}',$,{},{description},$,{property_sets},$,$,$,.{predefined}.,.{op}.,$,{user_defined}",
                guid(e.id()),
                quote(&e.parameters.name)
            ),
        );
        entities.insert(e.id(), id);
        w.type_materials(id, &e.parameters.family)?;
    }
    for e in m
        .openings
        .values()
        .filter(|entity| scope.includes(entity.id()))
    {
        let v = m.resolve_opening(&e.parameters)?;
        let resolved_host = m.resolve_wall(v.host)?;
        let host = &resolved_host.parameters;
        let p = w.placement(Some(placements[&v.host]), [v.offset, 0., v.sill], [1., 0.]);
        let body = w.opening_body(context, v.width, v.height, host.thickness, &v.family)?;
        let void = w.add(
            "IFCOPENINGELEMENT",
            format!(
                "'{}',$,{},$,$,#{p},#{body},$,.OPENING.",
                guid(Id::new()),
                quote(&v.name)
            ),
        );
        w.add(
            "IFCRELVOIDSELEMENT",
            format!("'{}',$,$,$,#{},#{void}", guid(Id::new()), entities[&v.host]),
        );
        let reverse = v.kind == OpeningKind::Door && v.swing == DoorSwing::Right;
        let fill_p = w.placement(
            Some(p),
            [if reverse { v.width } else { 0. }, 0., 0.],
            [if reverse { -1. } else { 1. }, 0.],
        );
        let door = v.kind == OpeningKind::Door;
        let kind = if door { "IFCDOOR" } else { "IFCWINDOW" };
        let predefined = if door { "DOOR" } else { "WINDOW" };
        let op = operation(v.kind, v.hinge, v.swing);
        // Description is an explicit bounded dialect discriminator: deleting a
        // type relationship must not silently turn a Typed instance into Legacy.
        let (mut description, classification) = if v.type_id.is_some() {
            let state = |value: Option<f64>| {
                if value.is_some() {
                    "override"
                } else {
                    "inherit"
                }
            };
            (
                format!(
                    "OpenStructure.Typed.v3;width={};height={}{}",
                    state(e.parameters.width_override),
                    state(e.parameters.height_override),
                    if door && v.family.side_lite.is_some() {
                        match v.hinge {
                            DoorHinge::Start => ";hinge=Start".into(),
                            DoorHinge::End => ";hinge=End".into(),
                        }
                    } else if matches!(v.family.door_leaves, DoorLeaves::Paired { .. }) {
                        if local_left(v.hinge, v.swing) {
                            ";active=left".into()
                        } else {
                            ";active=right".into()
                        }
                    } else if door {
                        String::new()
                    } else {
                        format!(";sill={}", state(e.parameters.sill_override))
                    }
                ),
                "$,$".into(),
            )
        } else {
            (
                "OpenStructure.Legacy.v1".to_owned(),
                format!(".{predefined}.,.{op}."),
            )
        };
        if v.type_id.is_some()
            && v.family.side_lite.is_some()
            && let Some(side) = e.parameters.lite_side_override
        {
            // Preserve pins even when they equal the type's default side.
            description.push_str(";lite=");
            description.push_str(crate::lite_side_name(side));
        }
        if v.type_id.is_some()
            && v.kind == OpeningKind::Window
            && let Some(position) = e.parameters.pane_position_override
        {
            // Preserve an explicit pin even when it equals the type alignment.
            description.push_str(";pane=");
            description.push_str(crate::pane_position_name(position));
        }
        if let Some(lock) = m.opening_clearances.get(&e.id()) {
            description.push_str(";clearance=");
            description.push_str(&crate::encode_opening_clearance(*lock));
        }
        if let Some(pose) = crate::encode_opening_pose(v.open_state) {
            description.push_str(";pose=");
            description.push_str(&pose);
        }
        let filling_body = w.filling_body(context, &v, host)?;
        let tag = m.opening_mark(e.id()).map_or_else(|| "$".into(), quote);
        let fill = w.add(
            kind,
            format!(
                "'{}',$,{},'{description}',$,#{fill_p},#{filling_body},{tag},{:?},{:?},{classification},$",
                guid(e.id()),
                quote(&v.name),
                v.height,
                v.width
            ),
        );
        entities.insert(e.id(), fill);
        w.add(
            "IFCRELFILLSELEMENT",
            format!("'{}',$,$,$,#{void},#{fill}", guid(Id::new())),
        );
    }
    for e in m.opening_types.values() {
        let fills = m
            .openings
            .values()
            .filter(|o| scope.includes(o.id()) && o.parameters.type_id() == Some(e.id()))
            .map(|o| format!("#{}", entities[&o.id()]))
            .collect::<Vec<_>>()
            .join(",");
        if fills.is_empty() {
            continue;
        }
        w.add(
            "IFCRELDEFINESBYTYPE",
            format!(
                "'{}',$,$,$,({fills}),#{}",
                guid(Id::new()),
                entities[&e.id()]
            ),
        );
    }
    w.relation(
        project,
        &m.sites.keys().map(|id| entities[id]).collect::<Vec<_>>(),
        false,
    );
    for e in m.sites.values() {
        w.relation(
            entities[&e.id()],
            &m.buildings
                .values()
                .filter(|b| b.parameters.site == e.id())
                .map(|b| entities[&b.id()])
                .collect::<Vec<_>>(),
            false,
        );
    }
    for e in m.buildings.values() {
        w.relation(
            entities[&e.id()],
            &m.levels
                .values()
                .filter(|l| l.parameters.building == e.id())
                .map(|l| entities[&l.id()])
                .collect::<Vec<_>>(),
            false,
        );
    }
    for e in m.levels.values() {
        w.relation(
            entities[&e.id()],
            &m.walls
                .values()
                .filter(|v| scope.includes(v.id()) && v.parameters.level == e.id())
                .map(|v| entities[&v.id()])
                .chain(
                    m.openings
                        .values()
                        .filter(|o| {
                            scope.includes(o.id())
                                && m.walls[&o.parameters.host].parameters.level == e.id()
                        })
                        .map(|o| entities[&o.id()]),
                )
                .chain(
                    m.floors
                        .values()
                        .filter(|floor| {
                            scope.includes(floor.id()) && floor.parameters.level == e.id()
                        })
                        .map(|floor| entities[&floor.id()]),
                )
                .chain(
                    m.columns
                        .values()
                        .filter(|column| {
                            scope.includes(column.id()) && column.parameters.level == e.id()
                        })
                        .map(|column| entities[&column.id()]),
                )
                .chain(
                    m.stairs
                        .values()
                        .filter(|flight| {
                            scope.includes(flight.id()) && flight.parameters.lower_level == e.id()
                        })
                        .map(|flight| entities[&flight.id()]),
                )
                .chain(
                    m.ramps
                        .values()
                        .filter(|flight| {
                            scope.includes(flight.id()) && flight.parameters.lower_level == e.id()
                        })
                        .map(|flight| entities[&flight.id()]),
                )
                .chain(
                    m.railings
                        .values()
                        .filter(|railing| {
                            scope.includes(railing.id())
                                && m.stairs[&railing.parameters.stair].parameters.lower_level
                                    == e.id()
                        })
                        .map(|railing| entities[&railing.id()]),
                )
                .collect::<Vec<_>>(),
            true,
        );
    }
    // Only explicit native lifecycles are emitted; implicit Existing remains implicit.
    for (owner, lifecycle) in &m.element_lifecycles {
        if !scope.includes(*owner) {
            continue;
        }
        let owner = *entities.get(owner).ok_or_else(|| {
            os_core::Error::Unsupported(
                "IFC lifecycle owner has no exported wall, filling, floor, column, flight or railing".into(),
            )
        })?;
        let mut properties = Vec::new();
        for (name, phase) in [
            ("CreatedPhase", Some(lifecycle.created_in)),
            ("DemolishedPhase", lifecycle.demolished_in),
        ] {
            if let Some(phase) = phase {
                w.check_budget()?;
                properties.push(w.add(
                    "IFCPROPERTYSINGLEVALUE",
                    format!(
                        "'{name}',{},IFCLABEL({}),$",
                        quote(&crate::phase_reference_description(phase)),
                        quote(&m.phases[&phase].parameters.name)
                    ),
                ));
                w.check_budget()?;
            }
        }
        w.property_set(crate::LIFECYCLE_SET_NAME, owner, &properties)?;
    }
    // Check before concatenating the full file, including all relationships.
    w.check_budget()?;
    let bytes = format!("ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('OpenStructure restricted wall exchange'),'2;1');\nFILE_NAME('model.ifc','2026-09-12T00:00:00',(''),(''),'OpenStructure 0.1','OpenStructure','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\n{}ENDSEC;\nEND-ISO-10303-21;\n",w.rows.concat()).into_bytes();
    ensure(
        bytes.len() <= 16 * 1024 * 1024,
        "IFC export exceeds 16 MiB limit",
    )?;
    Ok(Exchange {
        value: bytes,
        warnings,
    })
}

#[cfg(test)]
mod phase_tests;
