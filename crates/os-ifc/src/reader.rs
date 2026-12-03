use crate::{
    Exchange,
    step::{self, Entities, Entity, Value, bad, identity},
};
use os_core::{Id, Point2, Result, ensure};
use os_model::*;
use std::collections::{BTreeMap, BTreeSet};

fn entity<'a>(es: &'a Entities, id: u32, kind: &str) -> Result<&'a Entity> {
    let e = es.get(&id).ok_or_else(|| bad("missing reference"))?;
    ensure(
        e.kind == kind,
        format!("IFC #{id}: expected {kind}, found {}", e.kind),
    )?;
    Ok(e)
}
fn target<'a>(es: &'a Entities, v: &Value, kind: &str) -> Result<&'a Entity> {
    entity(es, v.reference()?, kind)
}
fn eq(v: &Value, wanted: Value) -> Result<()> {
    ensure(
        *v == wanted,
        format!("IFC subset does not support {v:?}; expected {wanted:?}"),
    )
}
fn nulls(e: &Entity, indices: &[usize]) -> Result<()> {
    for i in indices {
        eq(e.at(*i)?, Value::Null)?;
    }
    Ok(())
}
fn one(v: &Value) -> Result<&Value> {
    let a = v.list()?;
    ensure(a.len() == 1, "IFC subset requires exactly one item")?;
    Ok(&a[0])
}
fn coords(es: &Entities, v: &Value, kind: &str) -> Result<Vec<f64>> {
    target(es, v, kind)?
        .at(0)?
        .list()?
        .iter()
        .map(Value::number)
        .collect()
}
fn axis(es: &Entities, v: &Value) -> Result<([f64; 3], [f64; 2])> {
    let a = target(es, v, "IFCAXIS2PLACEMENT3D")?;
    ensure(
        (*a.at(1)? == Value::Null) == (*a.at(2)? == Value::Null),
        "IFC: axis and reference direction must both be provided or both omitted",
    )?;
    let p = coords(es, a.at(0)?, "IFCCARTESIANPOINT")?;
    ensure(p.len() == 3, "IFC: expected 3D point")?;
    if *a.at(1)? != Value::Null {
        ensure(
            coords(es, a.at(1)?, "IFCDIRECTION")? == [0., 0., 1.],
            "IFC: tilted axes unsupported",
        )?;
    }
    let d = if *a.at(2)? == Value::Null {
        vec![1., 0., 0.]
    } else {
        coords(es, a.at(2)?, "IFCDIRECTION")?
    };
    ensure(
        d.len() == 3 && d[2] == 0.,
        "IFC: only horizontal reference directions supported",
    )?;
    let norm = d[0].hypot(d[1]);
    ensure(norm.is_finite() && norm > 1e-12, "IFC: invalid direction")?;
    Ok(([p[0], p[1], p[2]], [d[0] / norm, d[1] / norm]))
}
fn placement(es: &Entities, e: &Entity, parent: Option<u32>) -> Result<([f64; 3], [f64; 2])> {
    let p = target(es, e.at(5)?, "IFCLOCALPLACEMENT")?;
    eq(p.at(0)?, parent.map_or(Value::Null, Value::Ref))?;
    axis(es, p.at(1)?)
}
fn parent_of(map: &BTreeMap<u32, u32>, id: u32) -> Result<u32> {
    map.get(&id)
        .copied()
        .ok_or_else(|| bad(format!("#{id} has no spatial parent")))
}
fn id_of(ids: &BTreeMap<u32, Id>, n: u32) -> Result<Id> {
    ids.get(&n)
        .copied()
        .ok_or_else(|| bad("parent is not a spatial entity"))
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-8
}

fn swept_body<'a>(es: &'a Entities, body: &Value, context: &Value) -> Result<(u32, &'a Entity)> {
    let shape = target(es, body, "IFCSHAPEREPRESENTATION")?;
    eq(shape.at(0)?, context.clone())?;
    eq(shape.at(1)?, Value::Text("Body".into()))?;
    eq(shape.at(2)?, Value::Text("SweptSolid".into()))?;
    let id = one(shape.at(3)?)?.reference()?;
    Ok((id, entity(es, id, "IFCEXTRUDEDAREASOLID")?))
}

fn single_swept_body<'a>(
    es: &'a Entities,
    product: &Entity,
    context: &Value,
) -> Result<(u32, &'a Entity)> {
    let definition = target(es, product.at(6)?, "IFCPRODUCTDEFINITIONSHAPE")?;
    nulls(definition, &[0, 1])?;
    swept_body(es, one(definition.at(2)?)?, context)
}

/// Validate the full-depth extrusion and return its profile reference.
fn opening_swept_profile<'a>(
    es: &'a Entities,
    e: &Entity,
    context: &Value,
    thickness: f64,
    materials: &MaterialGraph,
) -> Result<&'a Value> {
    let (solid_id, solid) = single_swept_body(es, e, context)?;
    ensure(
        !materials.styles.contains_key(&solid_id),
        "IFC: opening void must not be styled",
    )?;
    check_vertical_profile_frame(es, solid, thickness)?;
    solid.at(0)
}

fn check_vertical_profile_frame(es: &Entities, solid: &Entity, width: f64) -> Result<()> {
    let a = target(es, solid.at(1)?, "IFCAXIS2PLACEMENT3D")?;
    let origin = coords(es, a.at(0)?, "IFCCARTESIANPOINT")?;
    ensure(
        origin.len() == 3
            && near(origin[0], 0.)
            && near(origin[1], width / 2.)
            && near(origin[2], 0.),
        "IFC: vertical profile extrusion origin unsupported",
    )?;
    ensure(
        coords(es, a.at(1)?, "IFCDIRECTION")? == [0., -1., 0.]
            && coords(es, a.at(2)?, "IFCDIRECTION")? == [1., 0., 0.],
        "IFC: expected vertical XZ profile extruded across local width",
    )?;
    ensure(
        coords(es, solid.at(2)?, "IFCDIRECTION")? == [0., 0., 1.]
            && near(solid.at(3)?.number()?, width),
        "IFC: extrusion must span the full width along its local +Z axis",
    )?;
    Ok(())
}

fn floor_ring(
    es: &Entities,
    curve: &Value,
    remaining: &mut usize,
    used: &mut BTreeSet<u32>,
) -> Result<Vec<Point2>> {
    let id = curve.reference()?;
    ensure(used.insert(id), "IFC: reused floor profile curve")?;
    let points = entity(es, id, "IFCPOLYLINE")?.at(0)?.list()?;
    // FloorParams allows 3..=256 vertices per ring, excluding explicit IFC closure.
    ensure(
        (4..=257).contains(&points.len()) && points.first() == points.last(),
        "IFC: floor ring must close with its first point reference",
    )?;
    let count = points.len() - 1;
    *remaining = remaining
        .checked_sub(count)
        .ok_or_else(|| bad("floor profile exceeds 1024 vertices"))?;
    points[..count]
        .iter()
        .map(|point| {
            let coords = target(es, point, "IFCCARTESIANPOINT")?.at(0)?.list()?;
            let [x, y] = coords else {
                return Err(bad("floor profile requires 2D points"));
            };
            Ok(Point2::new(x.number()?, y.number()?))
        })
        .collect()
}

fn column_parameters(
    es: &Entities,
    column: &Entity,
    storey: &Entity,
    level: Id,
    context: &Value,
    material: Option<Id>,
) -> Result<(ColumnParams, u32)> {
    nulls(column, &[1, 3, 4, 7])?;
    eq(column.at(8)?, Value::Enum("COLUMN".into()))?;
    let ([x, y, base_offset], direction) = placement(es, column, Some(storey.at(5)?.reference()?))?;
    ensure(
        direction == [1., 0.],
        "IFC: column placement must align with its storey axes",
    )?;
    let (solid_id, solid) = single_swept_body(es, column, context)?;
    ensure(
        axis(es, solid.at(1)?)? == ([0., 0., 0.], [1., 0.])
            && coords(es, solid.at(2)?, "IFCDIRECTION")? == [0., 0., 1.],
        "IFC: column must extrude vertically from its local origin",
    )?;
    let profile = target(es, solid.at(0)?, "IFCRECTANGLEPROFILEDEF")?;
    eq(profile.at(0)?, Value::Enum("AREA".into()))?;
    nulls(profile, &[1, 2])?;
    let params = ColumnParams {
        name: column.at(2)?.text()?.into(),
        level,
        material,
        center: Point2::new(x, y),
        base_offset,
        width: profile.at(3)?.number()?,
        depth: profile.at(4)?.number()?,
        height: solid.at(3)?.number()?,
    };
    Ok((params, solid_id))
}

fn floor_parameters(
    es: &Entities,
    slab: &Entity,
    storey: &Entity,
    level: Id,
    context: &Value,
    material: Option<Id>,
    used: &mut BTreeSet<u32>,
) -> Result<(FloorParams, u32)> {
    nulls(slab, &[1, 3, 4, 7])?;
    eq(slab.at(8)?, Value::Enum("FLOOR".into()))?;
    let ([x, y, top_offset], direction) = placement(es, slab, Some(storey.at(5)?.reference()?))?;
    ensure(
        x == 0. && y == 0. && direction == [1., 0.],
        "IFC: floor placement must be a vertical offset from its storey",
    )?;
    let (solid_id, solid) = single_swept_body(es, slab, context)?;
    let thickness = solid.at(3)?.number()?;
    ensure(
        axis(es, solid.at(1)?)? == ([0., 0., -thickness], [1., 0.])
            && coords(es, solid.at(2)?, "IFCDIRECTION")? == [0., 0., 1.],
        "IFC: floor must extrude vertically from its bottom to its placement",
    )?;
    let profile_id = solid.at(0)?.reference()?;
    ensure(used.insert(profile_id), "IFC: reused floor profile")?;
    let profile = &es[&profile_id];
    let inner = match profile.kind.as_str() {
        "IFCARBITRARYCLOSEDPROFILEDEF" => &[][..],
        "IFCARBITRARYPROFILEDEFWITHVOIDS" => {
            let refs = profile.at(3)?.list()?;
            ensure(
                (1..=16).contains(&refs.len()),
                "IFC: floor with voids requires 1-16 hole rings",
            )?;
            refs
        }
        _ => return Err(bad("unsupported floor profile")),
    };
    eq(profile.at(0)?, Value::Enum("AREA".into()))?;
    nulls(profile, &[1])?;
    let mut remaining = 1024;
    let boundary = floor_ring(es, profile.at(2)?, &mut remaining, used)?;
    let holes = inner
        .iter()
        .map(|curve| floor_ring(es, curve, &mut remaining, used))
        .collect::<Result<_>>()?;
    let params = FloorParams {
        name: slab.at(2)?.text()?.into(),
        level,
        material,
        boundary,
        holes,
        thickness,
        top_offset,
    };
    params.validate()?;
    Ok((params, solid_id))
}

fn check_closed_outline(
    es: &Entities,
    profile_ref: &Value,
    outline: impl ExactSizeIterator<Item = Point2>,
    used_items: &mut BTreeSet<u32>,
) -> Result<()> {
    let profile = target(es, profile_ref, "IFCARBITRARYCLOSEDPROFILEDEF")?;
    eq(profile.at(0)?, Value::Enum("AREA".into()))?;
    nulls(profile, &[1])?;
    let curve = profile.at(2)?.reference()?;
    ensure(
        used_items.insert(profile_ref.reference()?) && used_items.insert(curve),
        "IFC: reused arbitrary closed profile or polyline",
    )?;
    let points = entity(es, curve, "IFCPOLYLINE")?.at(0)?.list()?;
    ensure(
        points.len() == outline.len() + 1 && points.first() == points.last(),
        "IFC: closed profile must close with its first point reference",
    )?;
    for (point, expected) in points.iter().zip(outline) {
        let coords = target(es, point, "IFCCARTESIANPOINT")?.at(0)?.list()?;
        ensure(
            coords.len() == 2
                && near(coords[0].number()?, expected.x)
                && near(coords[1].number()?, expected.y),
            "IFC: swept profile disagrees with expected geometry",
        )?;
    }
    Ok(())
}

fn opening_size(
    es: &Entities,
    profile_ref: &Value,
    filling_size: (f64, f64),
    cut: Option<&[Point2]>,
    used_items: &mut BTreeSet<u32>,
) -> Result<(f64, f64)> {
    if let Some(cut) = cut {
        let (width, height) = filling_size;
        ensure(width > 0. && height > 0., "IFC: invalid filling dimensions")?;
        let outline = cut
            .iter()
            .map(|point| Point2::new(point.x * width, point.y * height));
        check_closed_outline(es, profile_ref, outline, used_items)?;
        return Ok(filling_size);
    }
    let profile = target(es, profile_ref, "IFCRECTANGLEPROFILEDEF")?;
    eq(profile.at(0)?, Value::Enum("AREA".into()))?;
    nulls(profile, &[1])?;
    let pa = target(es, profile.at(2)?, "IFCAXIS2PLACEMENT2D")?;
    nulls(pa, &[1])?;
    let center = coords(es, pa.at(0)?, "IFCCARTESIANPOINT")?;
    let width = profile.at(3)?.number()?;
    let height = profile.at(4)?.number()?;
    ensure(
        width > 0.
            && height > 0.
            && center.len() == 2
            && near(center[0], width / 2.)
            && near(center[1], height / 2.),
        "IFC: opening profile dimensions/center unsupported",
    )?;
    ensure(
        near(width, filling_size.0) && near(height, filling_size.1),
        "IFC: filling and void dimensions disagree",
    )?;
    Ok((width, height))
}

#[derive(Default)]
struct MaterialRoles {
    accessories: BTreeMap<Id, Id>,
    lite: Option<Id>,
    panel: Option<Id>,
    frame: Option<Id>,
}

struct MaterialGraph {
    used_materials: BTreeSet<Id>,
    direct_materials: BTreeMap<u32, Id>,
    types: BTreeMap<u32, MaterialRoles>,
    styles: BTreeMap<u32, [f64; 3]>,
    checked_styles: BTreeSet<u32>,
}

fn wall_layers(
    es: &Entities,
    set_id: u32,
    used: &mut BTreeSet<u32>,
    mut material: impl FnMut(u32) -> Result<Id>,
) -> Result<Vec<WallLayer>> {
    let set = entity(es, set_id, "IFCMATERIALLAYERSET")?;
    ensure(used.insert(set_id), "IFC: repeated wall layer set")?;
    nulls(set, &[1, 2])?;
    let refs = set.at(0)?.list()?;
    ensure(
        (1..=MAX_WALL_LAYERS).contains(&refs.len()),
        "IFC: invalid wall layer count",
    )?;
    let mut layers = Vec::with_capacity(refs.len());
    for r in refs {
        let n = r.reference()?;
        let layer = entity(es, n, "IFCMATERIALLAYER")?;
        ensure(used.insert(n), "IFC: reused wall layer record")?;
        nulls(layer, &[2, 6])?;
        let guid = layer
            .at(4)?
            .text()?
            .strip_prefix("OpenStructure.Layer.v1;id=")
            .ok_or_else(|| bad("missing wall layer identity"))?;
        let material = match layer.at(0)? {
            Value::Null => None,
            value => Some(material(value.reference()?)?),
        };
        layers.push(WallLayer {
            id: identity(guid)?,
            name: layer.at(3)?.text()?.into(),
            function: crate::parse_layer_function(layer.at(5)?.text()?)?,
            thickness: layer.at(1)?.number()?,
            material,
        });
    }
    Ok(layers)
}

fn read_wall_assignments(
    es: &Entities,
    ids: &BTreeMap<u32, Id>,
    sets: &BTreeMap<u32, u32>,
    mut usages: BTreeMap<u32, u32>,
    model: &mut Model,
) -> Result<()> {
    let mut defined = BTreeSet::new();
    for rel in es.values().filter(|e| e.kind == "IFCRELDEFINESBYTYPE") {
        let ty = rel.at(5)?.reference()?;
        let Some(&set) = sets.get(&ty) else {
            continue;
        };
        nulls(rel, &[1, 2, 3])?;
        ensure(
            defined.insert(ty),
            "IFC: multiple defines-by-type relationships for one wall type",
        )?;
        let walls = rel.at(4)?.list()?;
        ensure(!walls.is_empty(), "IFC: empty wall type relationship")?;
        let type_id = ids[&ty];
        let total: f64 = model.wall_types[&type_id]
            .parameters
            .layers
            .iter()
            .map(|l| l.thickness)
            .sum();
        for item in walls {
            let wall = item.reference()?;
            entity(es, wall, "IFCWALL")?;
            let usage_id = usages
                .remove(&wall)
                .ok_or_else(|| bad("missing or repeated compound wall layer usage"))?;
            let usage = entity(es, usage_id, "IFCMATERIALLAYERSETUSAGE")?;
            eq(usage.at(0)?, Value::Ref(set))?;
            eq(usage.at(1)?, Value::Enum("AXIS2".into()))?;
            let flipped = match usage.at(2)? {
                Value::Enum(s) if s == "POSITIVE" => false,
                Value::Enum(s) if s == "NEGATIVE" => true,
                _ => return Err(bad("invalid wall layer direction sense")),
            };
            ensure(
                usage.at(3)?.number()? == if flipped { total / 2. } else { -total / 2. },
                "IFC: wall layer usage offset disagrees with centered layer set",
            )?;
            nulls(usage, &[4])?;
            model
                .wall_type_assignments
                .insert(ids[&wall], WallTypeAssignment { type_id, flipped });
        }
    }
    ensure(
        usages.is_empty(),
        "IFC: layer usage without wall type assignment",
    )
}

fn check_wall_axis(
    es: &Entities,
    rep: &Value,
    context: &Value,
    length: f64,
    used: &mut BTreeSet<u32>,
) -> Result<()> {
    let shape = target(es, rep, "IFCSHAPEREPRESENTATION")?;
    eq(shape.at(0)?, context.clone())?;
    eq(shape.at(1)?, Value::Text("Axis".into()))?;
    eq(shape.at(2)?, Value::Text("Curve2D".into()))?;
    let id = one(shape.at(3)?)?.reference()?;
    let line = entity(es, id, "IFCPOLYLINE")?;
    ensure(used.insert(id), "IFC: reused wall axis polyline")?;
    let [start, end] = line.at(0)?.list()? else {
        return Err(bad("wall axis requires two points"));
    };
    for (point, x) in [(start, 0.), (end, length)] {
        let point = target(es, point, "IFCCARTESIANPOINT")?;
        let [px, py] = point.at(0)?.list()? else {
            return Err(bad("wall axis requires two-dimensional points"));
        };
        ensure(
            px.number()? == x && py.number()? == 0.,
            "IFC: compound wall axis disagrees with body centerline",
        )?;
    }
    Ok(())
}

fn read_material_graph(
    es: &Entities,
    ids: &BTreeMap<u32, Id>,
    global: &mut BTreeSet<Id>,
    model: &mut Model,
) -> Result<MaterialGraph> {
    let mut direct_materials = BTreeMap::new();
    let mut types = BTreeMap::new();
    let mut materials = BTreeMap::new();
    for (&material_id, item) in es.iter().filter(|(_, e)| e.kind == "IFCMATERIAL") {
        nulls(item, &[2])?;
        let name = item.at(0)?.text()?;
        ensure(
            name.chars().count() <= 255,
            "IFC: material Label name exceeds 255 characters",
        )?;
        let (id, density_kg_m3, color) = crate::parse_material_description(item.at(1)?.text()?)?;
        ensure(
            global.insert(id),
            "IFC: duplicate material identity or GlobalId",
        )?;
        let mut material = Material::new(
            "core.material",
            MaterialParams {
                name: name.into(),
                density_kg_m3,
                color,
                cut_pattern: None,
            },
        );
        material.header.id = id;
        model.materials.insert(id, material);
        materials.insert(material_id, id);
    }
    let mut used_materials = BTreeSet::new();
    let mut material = |n| -> Result<Id> {
        let id = *materials
            .get(&n)
            .ok_or_else(|| bad("expected an IFC material reference"))?;
        used_materials.insert(id);
        Ok(id)
    };
    let mut wall_sets = BTreeMap::new();
    let mut usages = BTreeMap::new();
    let mut used = BTreeSet::new();
    for relation in es.values().filter(|e| e.kind == "IFCRELASSOCIATESMATERIAL") {
        nulls(relation, &[1, 2, 3])?;
        let owner = one(relation.at(4)?)?.reference()?;
        let related = relation.at(5)?.reference()?;
        if es.get(&owner).is_some_and(|e| e.kind == "IFCWALLTYPE") {
            let ty = entity(es, owner, "IFCWALLTYPE")?;
            nulls(ty, &[1, 3, 4, 5, 6, 7, 8])?;
            eq(ty.at(9)?, Value::Enum("STANDARD".into()))?;
            ensure(
                wall_sets.len() < MAX_WALL_TYPES && wall_sets.insert(owner, related).is_none(),
                "IFC: too many wall types or repeated type layer set assignment",
            )?;
            let parameters = WallTypeParams {
                name: ty.at(2)?.text()?.into(),
                layers: wall_layers(es, related, &mut used, &mut material)?,
            };
            parameters.validate(model)?;
            let mut ty = WallType::new("core.wall_type", parameters);
            ty.header.id = ids[&owner];
            model.wall_types.insert(ty.id(), ty);
            continue;
        }
        if matches!(
            es[&owner].kind.as_str(),
            "IFCWALL"
                | "IFCSLAB"
                | "IFCCOLUMN"
                | "IFCSTAIRFLIGHT"
                | "IFCRAMPFLIGHT"
                | "IFCRAILINGTYPE"
        ) {
            if es[&owner].kind == "IFCWALL"
                && es
                    .get(&related)
                    .is_some_and(|e| e.kind == "IFCMATERIALLAYERSETUSAGE")
            {
                ensure(
                    used.insert(related) && usages.insert(owner, related).is_none(),
                    "IFC: repeated wall layer usage",
                )?;
                continue;
            }
            let id = material(related)?;
            ensure(
                direct_materials.insert(owner, id).is_none(),
                "IFC: repeated direct material assignment",
            )?;
            continue;
        }
        ensure(
            es.get(&owner)
                .is_some_and(|e| matches!(e.kind.as_str(), "IFCDOORTYPE" | "IFCWINDOWTYPE")),
            "IFC: material assignment requires one supported product or opening type",
        )?;
        let set_id = related;
        let set = entity(es, set_id, "IFCMATERIALCONSTITUENTSET")?;
        ensure(
            used.insert(set_id),
            "IFC: reused opening material constituent set",
        )?;
        nulls(set, &[0, 1])?;
        let constituents = set.at(2)?.list()?;
        ensure(
            (1..=3 + OpeningFamily::MAX_EXTRUSIONS).contains(&constituents.len()),
            "IFC: invalid opening material role count",
        )?;
        let mut roles = MaterialRoles::default();
        for constituent in constituents {
            let role_id = constituent.reference()?;
            let role = entity(es, role_id, "IFCMATERIALCONSTITUENT")?;
            ensure(used.insert(role_id), "IFC: reused material constituent")?;
            nulls(role, &[1, 3, 4])?;
            let id = material(role.at(2)?.reference()?)?;
            let previous = match role.at(0)?.text()? {
                "Panel" => roles.panel.replace(id),
                "Frame" => roles.frame.replace(id),
                "Lite" => roles.lite.replace(id),
                name => roles
                    .accessories
                    .insert(crate::parse_accessory_role(name)?, id),
            };
            ensure(previous.is_none(), "IFC: duplicate opening material role")?;
        }
        ensure(
            types.insert(owner, roles).is_none(),
            "IFC: repeated opening type material assignment",
        )?;
    }
    ensure(
        es.iter().all(|(n, e)| {
            !matches!(
                e.kind.as_str(),
                "IFCMATERIALCONSTITUENT"
                    | "IFCMATERIALCONSTITUENTSET"
                    | "IFCMATERIALLAYER"
                    | "IFCMATERIALLAYERSET"
                    | "IFCMATERIALLAYERSETUSAGE"
            ) || used.contains(n)
        }),
        "IFC: orphan material or constituent graph",
    )?;
    ensure(
        es.values().filter(|e| e.kind == "IFCWALLTYPE").count() == wall_sets.len(),
        "IFC: wall type missing layer set",
    )?;
    ensure(
        usages.keys().all(|n| !direct_materials.contains_key(n)),
        "IFC: compound wall has a direct material assignment",
    )?;
    read_wall_assignments(es, ids, &wall_sets, usages, model)?;
    Ok(MaterialGraph {
        used_materials,
        direct_materials,
        types,
        styles: read_body_styles(es)?,
        checked_styles: BTreeSet::new(),
    })
}

fn read_body_styles(es: &Entities) -> Result<BTreeMap<u32, [f64; 3]>> {
    let mut styles = BTreeMap::new();
    let mut used = BTreeSet::new();
    for item in es.values().filter(|e| e.kind == "IFCSTYLEDITEM") {
        nulls(item, &[2])?;
        let target = item.at(0)?.reference()?;
        ensure(
            es.get(&target).is_some_and(|e| {
                matches!(
                    e.kind.as_str(),
                    "IFCTRIANGULATEDFACESET" | "IFCEXTRUDEDAREASOLID"
                )
            }),
            "IFC: unsupported styled item target",
        )?;
        let style_id = one(item.at(1)?)?.reference()?;
        let style = entity(es, style_id, "IFCSURFACESTYLE")?;
        nulls(style, &[0])?;
        eq(style.at(1)?, Value::Enum("BOTH".into()))?;
        let shading_id = one(style.at(2)?)?.reference()?;
        let shading = entity(es, shading_id, "IFCSURFACESTYLESHADING")?;
        nulls(shading, &[1])?;
        let colour_id = shading.at(0)?.reference()?;
        let colour = entity(es, colour_id, "IFCCOLOURRGB")?;
        nulls(colour, &[0])?;
        let rgb = [
            colour.at(1)?.number()?,
            colour.at(2)?.number()?,
            colour.at(3)?.number()?,
        ];
        ensure(
            rgb.iter().all(|v| (0.0..=1.0).contains(v)),
            "IFC: surface colour outside normalized RGB range",
        )?;
        ensure(
            styles.insert(target, rgb).is_none(),
            "IFC: duplicate styled item for Body solid",
        )?;
        used.extend([style_id, shading_id, colour_id]);
    }
    ensure(
        es.iter().all(|(n, e)| {
            !matches!(
                e.kind.as_str(),
                "IFCSURFACESTYLE" | "IFCSURFACESTYLESHADING" | "IFCCOLOURRGB"
            ) || used.contains(n)
        }),
        "IFC: orphan surface style, shading or colour",
    )?;
    Ok(styles)
}

impl MaterialGraph {
    fn check_style(&mut self, item: u32, material: Option<Id>, model: &Model) -> Result<()> {
        match (material, self.styles.get(&item).copied()) {
            (None, None) => {}
            (Some(id), Some(rgb)) => {
                ensure(
                    self.checked_styles.insert(item),
                    "IFC: styled Body solid reused",
                )?;
                let expected = model
                    .materials
                    .get(&id)
                    .ok_or_else(|| bad("missing native material"))?
                    .parameters
                    .color;
                ensure(
                    rgb.into_iter()
                        .zip(expected)
                        .all(|(a, b)| near(a, f64::from(b) / 255.0)),
                    "IFC: Body style colour disagrees with its material",
                )?;
            }
            (None, Some(_)) => return Err(bad("unexpected style on unassigned solid")),
            (Some(_), None) => return Err(bad("missing style on material-assigned solid")),
        }
        Ok(())
    }
}

/// Check the complete ordered native tessellation in occurrence-local coordinates.
fn check_tessellated_body(
    es: &Entities,
    representation: &Value,
    context: &Value,
    meshes: &[os_geometry::Mesh],
    used_geometry: &mut BTreeSet<u32>,
    materials: &mut MaterialGraph,
    model: &Model,
) -> Result<()> {
    let definition = target(es, representation, "IFCPRODUCTDEFINITIONSHAPE")?;
    nulls(definition, &[0, 1])?;
    let shape = target(es, one(definition.at(2)?)?, "IFCSHAPEREPRESENTATION")?;
    eq(shape.at(0)?, context.clone())?;
    eq(shape.at(1)?, Value::Text("Body".into()))?;
    eq(shape.at(2)?, Value::Text("Tessellation".into()))?;
    let items = shape.at(3)?.list()?;
    ensure(
        !items.is_empty() && items.len() == meshes.len(),
        "IFC: tessellated Body solid count disagrees with native geometry",
    )?;
    for (item, mesh) in items.iter().zip(meshes) {
        let face_id = item.reference()?;
        let faces = entity(es, face_id, "IFCTRIANGULATEDFACESET")?;
        ensure(used_geometry.insert(face_id), "IFC: reused Body face set")?;
        // Each native member has one material across all its surfaces.
        let material = mesh.surfaces.first().and_then(|s| s.material);
        materials.check_style(face_id, material, model)?;
        nulls(faces, &[1, 4])?;
        eq(faces.at(2)?, Value::Enum("T".into()))?;

        let points_id = faces.at(0)?.reference()?;
        let points = entity(es, points_id, "IFCCARTESIANPOINTLIST3D")?
            .at(0)?
            .list()?;
        ensure(
            used_geometry.insert(points_id),
            "IFC: reused Body point list",
        )?;
        let triangles = faces.at(3)?.list()?;
        ensure(
            points.len() == mesh.vertices.len(),
            "IFC: Body vertex count disagrees with native geometry",
        )?;
        ensure(
            triangles.len() == mesh.triangles.len(),
            "IFC: Body triangle count disagrees with native geometry",
        )?;
        for (point, expected) in points.iter().zip(&mesh.vertices) {
            let [x, y, z] = point.list()? else {
                return Err(bad("expected three Body vertex coordinates"));
            };
            ensure(
                near(x.number()?, expected.x)
                    && near(y.number()?, expected.y)
                    && near(z.number()?, expected.z),
                "IFC: Body vertex disagrees with native geometry",
            )?;
        }
        for (triangle, expected) in triangles.iter().zip(&mesh.triangles) {
            let indices = triangle.list()?;
            ensure(
                indices.len() == 3,
                "IFC: expected three Body triangle indices",
            )?;
            for (index, native) in indices.iter().zip(expected) {
                ensure(
                    index.number()? == f64::from(*native) + 1.0,
                    "IFC: Body triangle indices disagree with native geometry",
                )?;
            }
        }
    }
    Ok(())
}

fn window_operation(
    es: &Entities,
    window_type: &Entity,
    defaults: Option<[f64; 3]>,
    frame_width: f64,
    used_properties: &mut BTreeSet<u32>,
) -> Result<WindowOperation> {
    let partition = window_type.at(10)?;
    let properties = window_type.at(5)?;
    if *properties == Value::Null {
        eq(partition, Value::Enum("SINGLE_PANEL".into()))?;
        return Ok(WindowOperation::Fixed);
    }
    let properties = properties.list()?;
    ensure(
        (1..=3).contains(&properties.len()),
        "IFC: unsupported window property count",
    )?;
    let mut layout = Vec::with_capacity(properties.len());
    let mut lining = None;
    for property in properties {
        let id = property.reference()?;
        ensure(
            used_properties.insert(id),
            "IFC: repeated window properties",
        )?;
        if let Some(e) = es
            .get(&id)
            .filter(|e| e.kind == "IFCWINDOWLININGPROPERTIES")
        {
            ensure(lining.replace(e).is_none(), "IFC: repeated window lining")?;
            continue;
        }
        let panel = entity(es, id, "IFCWINDOWPANELPROPERTIES")?;
        nulls(panel, &[1, 2, 3, 6, 7, 8])?;
        let (Value::Enum(operation), Value::Enum(position)) = (panel.at(4)?, panel.at(5)?) else {
            return Err(bad("invalid window panel operation or position"));
        };
        layout.push((position.as_str(), operation.as_str()));
    }
    layout.sort_unstable();
    match (partition, layout.as_slice(), lining) {
        (Value::Enum(partition), [("NOTDEFINED", "SIDEHUNGLEFTHAND")], None)
            if partition == "SINGLE_PANEL" =>
        {
            Ok(WindowOperation::Casement)
        }
        (
            Value::Enum(partition),
            [("LEFT", "SLIDINGHORIZONTAL"), ("RIGHT", "FIXEDCASEMENT")],
            None,
        ) if partition == "DOUBLE_PANEL_VERTICAL" => Ok(WindowOperation::Sliding),
        (
            Value::Enum(partition),
            [("LEFT", "SIDEHUNGLEFTHAND"), ("RIGHT", "SIDEHUNGRIGHTHAND")],
            Some(lining),
        ) if partition == "DOUBLE_PANEL_VERTICAL" => {
            let [width, _, _] =
                defaults.ok_or_else(|| bad("paired casement requires v3 type dimensions"))?;
            nulls(lining, &[1, 2, 4, 5, 6, 8, 9, 11, 12, 13, 14, 15])?;
            let fraction = lining
                .at(3)?
                .text()?
                .strip_prefix("OpenStructure.PairedCasement.v1;start_fraction=")
                .ok_or_else(|| bad("missing paired casement sash fraction"))?;
            let start_fraction = fraction
                .parse::<f64>()
                .map_err(|_| bad("invalid paired casement sash fraction"))?;
            let mullion_width = lining.at(7)?.number()?;
            let offset = lining.at(10)?.number()?;
            ensure(
                (0.0..1.0).contains(&start_fraction)
                    && start_fraction > 0.
                    && fraction == format!("{start_fraction:?}")
                    && (0.001..=0.3).contains(&mullion_width)
                    && (0.0..1.0).contains(&offset)
                    && offset > 0.
                    && near(
                        offset,
                        crate::paired_casement_mullion_offset(
                            width,
                            start_fraction,
                            mullion_width,
                            frame_width,
                        ),
                    ),
                "IFC: invalid paired casement mullion or sash fraction",
            )?;
            Ok(WindowOperation::PairedCasement {
                start_fraction,
                mullion_width,
            })
        }
        _ => Err(bad("unsupported window panel layout")),
    }
}

fn door_panel_widths(
    es: &Entities,
    door_type: &Entity,
    used_panels: &mut BTreeSet<u32>,
) -> Result<[f64; 2]> {
    let panels = door_type.at(5)?.list()?;
    ensure(panels.len() == 2, "IFC: paired door requires two panels")?;
    let mut widths = [None; 2];
    for panel in panels {
        let id = panel.reference()?;
        ensure(
            used_panels.insert(id),
            "IFC: repeated door panel properties",
        )?;
        let panel = entity(es, id, "IFCDOORPANELPROPERTIES")?;
        nulls(panel, &[1, 2, 3, 4, 8])?;
        eq(panel.at(5)?, Value::Enum("SWINGING".into()))?;
        let index = match panel.at(7)? {
            Value::Enum(position) if position == "LEFT" => 0,
            Value::Enum(position) if position == "RIGHT" => 1,
            _ => return Err(bad("unsupported paired door panel position")),
        };
        let width = panel.at(6)?.number()?;
        ensure(
            width > 0. && width < 1. && widths[index].replace(width).is_none(),
            "IFC: invalid paired door panel width or repeated side",
        )?;
    }
    let [Some(left), Some(right)] = widths else {
        return Err(bad("missing paired door panel side"));
    };
    Ok([left, right])
}

#[derive(Default)]
struct ImportGeometry {
    wall_profile_origins: BTreeMap<u32, [f64; 2]>,
    used_items: BTreeSet<u32>,
}

fn grid_curves(
    es: &Entities,
    product: &Entity,
    context: &Value,
    is_grid: bool,
    used: &mut BTreeSet<u32>,
) -> Result<BTreeSet<u32>> {
    let definition = target(es, product.at(6)?, "IFCPRODUCTDEFINITIONSHAPE")?;
    nulls(definition, &[0, 1])?;
    let shape = target(es, one(definition.at(2)?)?, "IFCSHAPEREPRESENTATION")?;
    eq(shape.at(0)?, context.clone())?;
    let (identifier, kind) = if is_grid {
        ("FootPrint", "GeometricCurveSet")
    } else {
        ("Annotation", "Annotation2D")
    };
    ensure(
        shape.at(1)?.text()? == identifier && shape.at(2)?.text()? == kind,
        "IFC: unsupported grid representation",
    )?;
    let set_id = one(shape.at(3)?)?.reference()?;
    ensure(used.insert(set_id), "IFC: reused grid curve set")?;
    let set = entity(es, set_id, "IFCGEOMETRICCURVESET")?;
    let mut curves = BTreeSet::new();
    for item in set.at(0)?.list()? {
        ensure(
            curves.insert(item.reference()?),
            "IFC: duplicate grid representation curve",
        )?;
    }
    Ok(curves)
}

fn grid_parameters(
    es: &Entities,
    curve: u32,
    building: Id,
    name: &str,
    used: &mut BTreeSet<u32>,
) -> Result<GridParams> {
    ensure(used.insert(curve), "IFC: reused grid polyline")?;
    let line = entity(es, curve, "IFCPOLYLINE")?;
    let [start, end] = line.at(0)?.list()? else {
        return Err(bad("grid axis requires two endpoints"));
    };
    let point = |reference| -> Result<Point2> {
        let point = target(es, reference, "IFCCARTESIANPOINT")?;
        let [x, y] = point.at(0)?.list()? else {
            return Err(bad("grid endpoint must be two-dimensional"));
        };
        Ok(Point2::new(x.number()?, y.number()?))
    };
    ensure(
        name.chars().count() <= 255,
        "IFC: grid label exceeds 255 characters",
    )?;
    let params = GridParams {
        building,
        name: name.into(),
        start: point(start)?,
        end: point(end)?,
    };
    params.validate()?;
    Ok(params)
}

fn grid_partition(families: &[Vec<(Point2, Point2)>]) -> Option<&'static str> {
    use crate::{GridAxisRelation, grid_axis_relation};
    let [u, v] = families else { return None };
    for family in [u, v] {
        if family.is_empty()
            || family.iter().enumerate().any(|(i, &(a, b))| {
                family[i + 1..]
                    .iter()
                    .any(|&(c, d)| grid_axis_relation(a, b, c, d) != GridAxisRelation::Parallel)
            })
        {
            return None;
        }
    }
    let mut rectangular = true;
    for &(a, b) in u {
        for &(c, d) in v {
            match grid_axis_relation(a, b, c, d) {
                GridAxisRelation::Parallel => return None,
                GridAxisRelation::Oblique => rectangular = false,
                GridAxisRelation::Perpendicular => {}
            }
        }
    }
    Some(if rectangular {
        "RECTANGULAR"
    } else {
        "IRREGULAR"
    })
}

fn read_railings(
    es: &Entities,
    ids: &BTreeMap<u32, Id>,
    containers: &BTreeMap<u32, u32>,
    context: &Value,
    materials: &mut MaterialGraph,
    used_geometry: &mut BTreeSet<u32>,
    model: &mut Model,
) -> Result<()> {
    let mut hosts = BTreeMap::new();
    let mut assignments = BTreeMap::new();
    let mut grouped_types = BTreeSet::new();
    for (&n, e) in es {
        match e.kind.as_str() {
            "IFCRAILINGTYPE" => {
                ensure(
                    model.railing_types.len() < MAX_STAIR_RAILINGS,
                    "IFC: too many railing types",
                )?;
                nulls(e, &[1, 4, 5, 6, 7, 8])?;
                eq(e.at(9)?, Value::Enum("GUARDRAIL".into()))?;
                let params = crate::decode_railing_type(
                    e.at(3)?.text()?,
                    e.at(2)?.text()?.into(),
                    materials.direct_materials.get(&n).copied(),
                )?;
                params.validate_in(model)?;
                let mut ty = StairRailingType::new("core.railing_type", params);
                ty.header.id = ids[&n];
                model.railing_types.insert(ty.id(), ty);
            }
            "IFCRELCONNECTSELEMENTS" => {
                nulls(e, &[1, 2, 3, 4])?;
                let stair = e.at(5)?.reference()?;
                let rail = e.at(6)?.reference()?;
                entity(es, stair, "IFCSTAIRFLIGHT")?;
                entity(es, rail, "IFCRAILING")?;
                ensure(
                    hosts.len() < MAX_STAIR_RAILINGS && hosts.insert(rail, stair).is_none(),
                    "IFC: too many railings or repeated railing host connection",
                )?;
            }
            "IFCRELDEFINESBYTYPE" => {
                let ty = e.at(5)?.reference()?;
                if es[&ty].kind != "IFCRAILINGTYPE" {
                    continue;
                }
                nulls(e, &[1, 2, 3])?;
                ensure(
                    grouped_types.insert(ty),
                    "IFC: repeated defines-by-type relationship for railing type",
                )?;
                let rails = e.at(4)?.list()?;
                ensure(!rails.is_empty(), "IFC: empty railing type assignment")?;
                for rail in rails {
                    let rail = rail.reference()?;
                    entity(es, rail, "IFCRAILING")?;
                    ensure(
                        assignments.len() < MAX_STAIR_RAILINGS
                            && assignments.insert(rail, ty).is_none(),
                        "IFC: too many railings or repeated railing type assignment",
                    )?;
                }
            }
            _ => {}
        }
    }
    for (&n, railing) in es.iter().filter(|(_, e)| e.kind == "IFCRAILING") {
        nulls(railing, &[1, 4, 7])?;
        eq(railing.at(8)?, Value::Enum("GUARDRAIL".into()))?;
        let stair = *hosts
            .get(&n)
            .ok_or_else(|| bad("railing requires a stair connection"))?;
        let ty = *assignments
            .get(&n)
            .ok_or_else(|| bad("railing requires a type assignment"))?;
        ensure(
            parent_of(containers, n)? == parent_of(containers, stair)?,
            "IFC: railing must share its host stair's lower storey",
        )?;
        ensure(
            placement(es, railing, Some(es[&stair].at(5)?.reference()?))? == ([0.; 3], [1., 0.]),
            "IFC: railing requires identity placement relative to its host stair",
        )?;
        let params = StairRailingParams {
            name: railing.at(2)?.text()?.into(),
            stair: ids[&stair],
            railing_type: ids[&ty],
            side: crate::parse_railing_description(railing.at(3)?.text()?)?,
        };
        params.validate_in(model)?;
        let meshes = crate::railing_meshes(&params, model)?;
        check_tessellated_body(
            es,
            railing.at(6)?,
            context,
            &meshes,
            used_geometry,
            materials,
            model,
        )?;
        let mut rail = StairRailing::new("core.railing", params);
        rail.header.id = ids[&n];
        model.railings.insert(rail.id(), rail);
    }
    Ok(())
}

fn read_flights(
    es: &Entities,
    ids: &BTreeMap<u32, Id>,
    containers: &BTreeMap<u32, u32>,
    context: &Value,
    materials: &mut MaterialGraph,
    used: &mut BTreeSet<u32>,
    model: &mut Model,
) -> Result<()> {
    for (&n, flight) in es {
        let is_stair = match flight.kind.as_str() {
            "IFCSTAIRFLIGHT" => true,
            "IFCRAMPFLIGHT" => false,
            _ => continue,
        };
        nulls(flight, &[1, 4, 7])?;
        eq(
            flight.at(if is_stair { 12 } else { 8 })?,
            Value::Enum("STRAIGHT".into()),
        )?;
        let parent = parent_of(containers, n)?;
        let storey = entity(es, parent, "IFCBUILDINGSTOREY")?;
        let lower_level = ids[&parent];
        let ([x, y, z], direction) = placement(es, flight, Some(storey.at(5)?.reference()?))?;
        ensure(
            z == 0.,
            "IFC: flight must start at its lower storey elevation",
        )?;
        let start = Point2::new(x, y);
        let (upper_level, end, structural_thickness) =
            crate::parse_flight_description(flight.at(3)?.text()?)?;
        let name = flight.at(2)?.text()?.to_owned();
        let (solid_id, solid) = single_swept_body(es, flight, context)?;
        let width = solid.at(3)?.number()?;
        check_vertical_profile_frame(es, solid, width)?;
        let material = materials.direct_materials.get(&n).copied();
        materials.check_style(solid_id, material, model)?;
        let (run, rise, risers) = if is_stair {
            let count = flight.at(8)?.number()?;
            ensure(
                count.fract() == 0.
                    && (1.0..=f64::from(MAX_STAIR_RISERS)).contains(&count)
                    && flight.at(9)?.number()? == count,
                "IFC: expected equal bounded riser and tread counts",
            )?;
            let riser_count = count as u32;
            let params = StairParams {
                name,
                lower_level,
                upper_level,
                start,
                end,
                width,
                riser_count,
                structural_thickness,
                material,
            };
            let dims = params.dimensions_in(model)?;
            ensure(
                near(flight.at(10)?.number()?, dims.riser_height)
                    && near(flight.at(11)?.number()?, dims.going),
                "IFC: stair riser height or tread length disagrees with its levels and endpoints",
            )?;
            os_geometry::stairs::stair_mesh(
                &params,
                model.levels[&lower_level].parameters.elevation,
                model.levels[&upper_level].parameters.elevation,
            )?;
            let mut stair = Stair::new("core.stair", params);
            stair.header.id = ids[&n];
            model.stairs.insert(stair.id(), stair);
            (dims.run, dims.rise, Some(riser_count))
        } else {
            let params = RampParams {
                name,
                lower_level,
                upper_level,
                start,
                end,
                width,
                structural_thickness,
                material,
            };
            let dims = params.dimensions_in(model)?;
            os_geometry::ramps::ramp_mesh(
                &params,
                model.levels[&lower_level].parameters.elevation,
                model.levels[&upper_level].parameters.elevation,
            )?;
            let mut ramp = Ramp::new("core.ramp", params);
            ramp.header.id = ids[&n];
            model.ramps.insert(ramp.id(), ramp);
            (dims.run, dims.rise, None)
        };
        ensure(
            near(direction[0], (end.x - start.x) / run)
                && near(direction[1], (end.y - start.y) / run),
            "IFC: flight placement direction disagrees with its authored endpoints",
        )?;
        let outline = crate::flight_outline(run, rise, structural_thickness, risers);
        check_closed_outline(es, solid.at(0)?, outline.into_iter(), used)?;
    }
    Ok(())
}

fn read_grids(
    es: &Entities,
    ids: &BTreeMap<u32, Id>,
    containers: &BTreeMap<u32, u32>,
    context: &Value,
    global: &mut BTreeSet<Id>,
    used: &mut BTreeSet<u32>,
    model: &mut Model,
) -> Result<()> {
    ensure(
        es.values()
            .filter(|entity| matches!(entity.kind.as_str(), "IFCGRIDAXIS" | "IFCANNOTATION"))
            .count()
            < 3000,
        "IFC: grid datum count exceeds exchange limit",
    )?;
    let mut buildings = BTreeMap::<u32, Vec<u32>>::new();
    for (&n, product) in es {
        if matches!(product.kind.as_str(), "IFCGRID" | "IFCANNOTATION") {
            buildings
                .entry(parent_of(containers, n)?)
                .or_default()
                .push(n);
        }
    }
    for (parent, products) in buildings {
        let building = entity(es, parent, "IFCBUILDING")?;
        let placement_id = building.at(5)?.reference()?;
        let count = products.len();
        for n in products {
            let product = &es[&n];
            ensure(
                placement(es, product, Some(placement_id))? == ([0.; 3], [1., 0.]),
                "IFC: grid requires identity placement relative to its building",
            )?;
            let is_grid = product.kind == "IFCGRID";
            let mut curves = grid_curves(es, product, context, is_grid, used)?;
            if is_grid {
                ensure(count == 1, "IFC: expected one grid system per building")?;
                nulls(product, &[1, 4, 9])?;
                ensure(
                    product.at(2)?.text()? == "Architectural grids",
                    "IFC: unsupported grid system name",
                )?;
                let mut axis_ids = product
                    .at(3)?
                    .text()?
                    .strip_prefix("OpenStructure.BuildingGrid.v1;axes=")
                    .ok_or_else(|| bad("missing grid axis identities"))?
                    .split(',');
                let mut families = Vec::new();
                for family in [product.at(7)?.list()?, product.at(8)?.list()?] {
                    let mut endpoints = Vec::new();
                    for reference in family {
                        let axis_id = reference.reference()?;
                        ensure(used.insert(axis_id), "IFC: reused grid axis")?;
                        let axis = entity(es, axis_id, "IFCGRIDAXIS")?;
                        eq(axis.at(2)?, Value::Enum("T".into()))?;
                        let curve = axis.at(1)?.reference()?;
                        ensure(
                            curves.remove(&curve),
                            "IFC: grid axis missing its representation curve",
                        )?;
                        let params =
                            grid_parameters(es, curve, ids[&parent], axis.at(0)?.text()?, used)?;
                        endpoints.push((params.start, params.end));
                        let id = identity(
                            axis_ids
                                .next()
                                .ok_or_else(|| bad("missing grid axis identity"))?,
                        )?;
                        ensure(
                            global.insert(id),
                            "IFC: duplicate grid axis identity or GlobalId",
                        )?;
                        let mut grid = Grid::new("core.grid", params);
                        grid.header.id = id;
                        model.grids.insert(id, grid);
                    }
                    families.push(endpoints);
                }
                ensure(
                    axis_ids.next().is_none() && curves.is_empty(),
                    "IFC: excess grid axis identities or curves",
                )?;
                let kind = grid_partition(&families)
                    .ok_or_else(|| bad("inconsistent grid direction families"))?;
                eq(product.at(10)?, Value::Enum(kind.into()))?;
            } else {
                nulls(product, &[1, 3])?;
                ensure(
                    product.at(4)?.text()? == "OpenStructure.GridDatum" && curves.len() == 1,
                    "IFC: unsupported annotation or grid datum curve count",
                )?;
                let curve = curves
                    .pop_first()
                    .ok_or_else(|| bad("missing datum curve"))?;
                let params =
                    grid_parameters(es, curve, ids[&parent], product.at(2)?.text()?, used)?;
                let id = ids[&n];
                let mut grid = Grid::new("core.grid", params);
                grid.header.id = id;
                model.grids.insert(id, grid);
            }
        }
    }
    Ok(())
}

struct OpeningTypeMetadata {
    dimensions: Option<[f64; 3]>,
    profiles: Option<crate::OpeningProfiles>,
    construction: Option<crate::OpeningConstruction>,
    sidelight: Option<crate::SidelightMetadata>,
    accessories: Vec<OpeningExtrusion>,
    lengths: Option<crate::OpeningLengthMetadata>,
    window_operation: WindowOperation,
}

impl OpeningTypeMetadata {
    fn family(&self, roles: Option<&MaterialRoles>) -> OpeningFamily {
        let mut family = OpeningFamily {
            extrusions: self.accessories.clone(),
            ..OpeningFamily::default()
        };
        if let Some(construction) = &self.construction {
            family.depth = construction.depth;
            family.frame_width = construction.frame_width;
            family.frame_depth = construction.frame_depth;
        }
        if let Some(profiles) = &self.profiles {
            family.host_cut = profiles.host_cut;
            family.profile.clone_from(&profiles.component);
            family.cut_profile.clone_from(&profiles.cut);
        }
        if let Some(sidelight) = &self.sidelight {
            family.side_lite = Some(sidelight.lite.clone());
            if let crate::SidelightOperation::Door(leaves) = &sidelight.operation {
                family.door_leaves = *leaves;
            }
        }
        if let Some(roles) = roles {
            family.panel_material = roles.panel;
            family.frame_material = roles.frame;
            if let Some(lite) = &mut family.side_lite {
                lite.material = roles.lite;
            }
        }
        family
    }

    fn register(
        &self,
        model: &mut Model,
        type_id: Id,
        entity: &Entity,
        dimensions: [f64; 3],
        family: OpeningFamily,
    ) -> Result<()> {
        let [raw_width, raw_height, raw_sill] = self
            .lengths
            .as_ref()
            .map_or(dimensions, |meta| meta.literals);
        let params = OpeningTypeParams {
            window_operation: self.window_operation,
            name: entity.at(2)?.text()?.into(),
            kind: if entity.kind == "IFCWINDOWTYPE" {
                OpeningKind::Window
            } else {
                OpeningKind::Door
            },
            width: raw_width,
            height: raw_height,
            sill: raw_sill,
            pane_position: self
                .construction
                .as_ref()
                .map_or(WindowPanePosition::Center, |c| c.pane_position),
            family,
        };
        if let Some(existing) = model.opening_types.get(&type_id) {
            ensure(
                existing.parameters == params,
                "IFC: shared type dimensions/sill are inconsistent",
            )?;
        } else {
            let mut ty = OpeningType::new("core.opening_type", params);
            ty.header.id = type_id;
            model.opening_types.insert(type_id, ty);
            if let Some(lengths) = &self.lengths {
                model
                    .opening_type_length_bindings
                    .insert(type_id, lengths.bindings);
            }
            if let Some(defaults) = self.dimensions {
                let resolved = model.resolve_opening_type(type_id)?.parameters;
                ensure(
                    [resolved.width, resolved.height, resolved.sill] == defaults,
                    "IFC: resolved opening type dimensions disagree with v3 defaults",
                )?;
            }
        }
        Ok(())
    }
}

fn import_openings(
    es: &Entities,
    ids: &BTreeMap<u32, Id>,
    containers: &BTreeMap<u32, u32>,
    geometry: &mut ImportGeometry,
    context: &Value,
    model: &mut Model,
    materials: &mut MaterialGraph,
) -> Result<()> {
    let mut hosts = BTreeMap::new(); // void -> wall
    let mut fills = BTreeMap::new(); // filling -> void
    let mut filled = BTreeSet::new();
    let mut types = BTreeMap::new(); // filling -> type
    let mut used_types = BTreeSet::new();
    let mut paired_door_widths = BTreeMap::new();
    let mut used_panels = BTreeSet::new();
    let mut type_metadata = BTreeMap::new();
    for e in es.values() {
        match e.kind.as_str() {
            "IFCRELVOIDSELEMENT" => {
                nulls(e, &[1, 2, 3])?;
                let host = e.at(4)?.reference()?;
                let void = e.at(5)?.reference()?;
                entity(es, host, "IFCWALL")?;
                entity(es, void, "IFCOPENINGELEMENT")?;
                ensure(
                    hosts.insert(void, host).is_none(),
                    "IFC: duplicate void relationship",
                )?;
            }
            "IFCRELFILLSELEMENT" => {
                nulls(e, &[1, 2, 3])?;
                let void = e.at(4)?.reference()?;
                let fill = e.at(5)?.reference()?;
                entity(es, void, "IFCOPENINGELEMENT")?;
                ensure(
                    matches!(es[&fill].kind.as_str(), "IFCDOOR" | "IFCWINDOW"),
                    "IFC: filling must be a door/window",
                )?;
                ensure(
                    fills.insert(fill, void).is_none() && filled.insert(void),
                    "IFC: duplicate filling relationship",
                )?;
            }
            "IFCRELDEFINESBYTYPE" => {
                nulls(e, &[1, 2, 3])?;
                let ty = e.at(5)?.reference()?;
                let kind = match es[&ty].kind.as_str() {
                    "IFCWALLTYPE" | "IFCRAILINGTYPE" => continue, // Checked by the wall and railing readers.
                    "IFCDOORTYPE" => "IFCDOOR",
                    "IFCWINDOWTYPE" => "IFCWINDOW",
                    _ => return Err(bad("unsupported opening type target")),
                };
                ensure(
                    used_types.insert(ty),
                    "IFC: multiple relationships for one opening type",
                )?;
                let children = e.at(4)?.list()?;
                ensure(!children.is_empty(), "IFC: empty type relationship")?;
                for v in children {
                    let fill = v.reference()?;
                    entity(es, fill, kind)?;
                    ensure(
                        types.insert(fill, ty).is_none(),
                        "IFC: duplicate type assignment",
                    )?;
                }
            }
            _ => {}
        }
    }
    for (n, e) in es {
        match e.kind.as_str() {
            "IFCOPENINGELEMENT" => ensure(
                hosts.contains_key(n) && filled.contains(n),
                "IFC: orphan void",
            )?,
            "IFCDOORTYPE" | "IFCWINDOWTYPE" => {
                nulls(e, &[1, 4, 6, 7, 8, 11])?;
                let (v3, profiles, construction, sidelight, mut accessories, lengths, unplaced) =
                    match e.at(3)? {
                        Value::Null => (None, None, None, None, Vec::new(), None, false),
                        description => {
                            let description = description.text()?;
                            let marked = description.strip_suffix(";unplaced=1");
                            let (base, lengths) = crate::split_opening_length_bindings(
                                marked.unwrap_or(description),
                            )?;
                            let (base, accessories) = crate::split_opening_accessories(base)?;
                            let (base, sidelight) = crate::split_sidelight(base)?;
                            let (base, construction) = crate::split_opening_construction(base)?;
                            let (base, profiles) = crate::split_opening_profiles(base)?;
                            (
                                type_dimensions_v3(base, e.kind == "IFCWINDOWTYPE")?,
                                profiles,
                                construction,
                                sidelight,
                                accessories,
                                lengths,
                                marked.is_some(),
                            )
                        }
                    };
                ensure(
                    accessories.is_empty() || v3.is_some(),
                    "IFC: opening accessories require v3 type dimensions",
                )?;
                ensure(
                    used_types.contains(n) != unplaced,
                    "IFC: opening type placement marker disagrees with its relationships",
                )?;
                let mut operation = WindowOperation::default();
                let mut accessory_ids = BTreeSet::new();
                let roles = materials.types.get(n);
                for accessory in &mut accessories {
                    ensure(
                        accessory_ids.insert(accessory.id),
                        "IFC: duplicate opening accessory ID",
                    )?;
                    accessory.material =
                        roles.and_then(|roles| roles.accessories.get(&accessory.id).copied());
                }
                if let Some(roles) = roles {
                    ensure(
                        roles
                            .accessories
                            .keys()
                            .all(|id| accessory_ids.contains(id)),
                        "IFC: accessory material role references an unknown accessory on this type",
                    )?;
                }
                if let Some(construction) = &construction {
                    ensure(
                        v3.is_some(),
                        "IFC: opening construction requires v3 type dimensions",
                    )?;
                    ensure(
                        e.kind == "IFCWINDOWTYPE"
                            || construction.pane_position == WindowPanePosition::Center,
                        "IFC: a door requires centered panel alignment",
                    )?;
                }
                if v3.is_some() {
                    // The defaults are reconstructed independently of occurrence geometry.
                } else if e.kind == "IFCDOORTYPE" {
                    nulls(e, &[3])?;
                } else {
                    window_default_sill(e.at(3)?)?;
                }
                eq(
                    e.at(9)?,
                    Value::Enum(
                        if e.kind == "IFCDOORTYPE" {
                            "DOOR"
                        } else {
                            "WINDOW"
                        }
                        .into(),
                    ),
                )?;
                if let Some(sidelight) = &sidelight {
                    ensure(v3.is_some(), "IFC: sidelights require v3 type dimensions")?;
                    nulls(e, &[5])?;
                    eq(e.at(10)?, Value::Enum("USERDEFINED".into()))?;
                    ensure(
                        e.at(12)?.text()? == crate::SIDELIGHT_CLASS,
                        "IFC: unsupported sidelight classification",
                    )?;
                    match (&sidelight.operation, e.kind.as_str()) {
                        (crate::SidelightOperation::Door(_), "IFCDOORTYPE") => {}
                        (crate::SidelightOperation::Window(window), "IFCWINDOWTYPE") => {
                            operation = *window;
                        }
                        _ => return Err(bad("sidelight operation disagrees with opening type")),
                    }
                } else {
                    nulls(e, &[12])?;
                    ensure(
                        materials
                            .types
                            .get(n)
                            .and_then(|roles| roles.lite)
                            .is_none(),
                        "IFC: Lite material role requires a sidelight type",
                    )?;
                    if e.kind == "IFCWINDOWTYPE" {
                        let frame_width = construction.as_ref().map_or(0.0, |c| c.frame_width);
                        operation = window_operation(es, e, v3, frame_width, &mut used_panels)?;
                    } else if matches!(e.at(10)?, Value::Enum(op) if op == "DOUBLE_DOOR_SINGLE_SWING")
                    {
                        ensure(v3.is_some(), "IFC: paired door requires v3 type dimensions")?;
                        paired_door_widths.insert(*n, door_panel_widths(es, e, &mut used_panels)?);
                    } else {
                        nulls(e, &[5])?;
                        if unplaced {
                            eq(e.at(10)?, Value::Enum("NOTDEFINED".into()))?;
                        } else {
                            ensure(
                                matches!(e.at(10)?, Value::Enum(op) if op == "SINGLE_SWING_LEFT" || op == "SINGLE_SWING_RIGHT"),
                                "IFC: unsupported door type operation",
                            )?;
                        }
                    }
                }
                let meta = OpeningTypeMetadata {
                    window_operation: operation,
                    dimensions: v3,
                    profiles,
                    construction,
                    sidelight,
                    accessories,
                    lengths,
                };
                if unplaced {
                    let dimensions =
                        v3.ok_or_else(|| bad("unplaced opening type requires v3 dimensions"))?;
                    let mut family = meta.family(roles);
                    if let Some(&[active_fraction, inactive_fraction]) = paired_door_widths.get(n) {
                        ensure(
                            inactive_fraction == 1. - active_fraction,
                            "IFC: unplaced paired door widths must be complementary",
                        )?;
                        family.door_leaves = DoorLeaves::Paired { active_fraction };
                    }
                    meta.register(model, ids[n], e, dimensions, family)?;
                } else {
                    type_metadata.insert(*n, meta);
                }
            }
            _ => {}
        }
    }
    ensure(
        es.values()
            .filter(|e| {
                matches!(
                    e.kind.as_str(),
                    "IFCDOORPANELPROPERTIES"
                        | "IFCWINDOWPANELPROPERTIES"
                        | "IFCWINDOWLININGPROPERTIES"
                )
            })
            .count()
            == used_panels.len(),
        "IFC: orphan door or window type properties",
    )?;
    for (n, e) in es {
        if !matches!(e.kind.as_str(), "IFCDOOR" | "IFCWINDOW") {
            continue;
        }
        nulls(e, &[1, 4, 12])?;
        let mark = if *e.at(7)? == Value::Null {
            None
        } else {
            let mark = e.at(7)?.text()?;
            os_model::validate_opening_mark(mark)
                .map_err(|error| bad(format!("invalid door/window Tag: {error}")))?;
            Some(mark)
        };
        let representation = e.at(6)?;
        let description = e.at(3)?.text()?;
        let (description, open_state) = if let Some((base, value)) =
            description.split_once(";pose=")
        {
            ensure(
                base == "OpenStructure.Legacy.v1" || base.starts_with("OpenStructure.Typed.v3;"),
                "IFC: opening pose requires a Legacy.v1 or Typed.v3 occurrence",
            )?;
            ensure(
                !value.is_empty() && !value.contains(';'),
                "IFC: opening pose must be a single final description field",
            )?;
            ensure(
                *representation != Value::Null,
                "IFC: opening pose requires a filling Body",
            )?;
            (base, crate::decode_opening_pose(value)?)
        } else {
            (description, OpeningState::Default)
        };
        let (description, clearance) = if let Some((base, value)) =
            description.split_once(";clearance=")
        {
            ensure(
                base == "OpenStructure.Legacy.v1" || base.starts_with("OpenStructure.Typed.v3;"),
                "IFC: opening clearance requires a Legacy.v1 or Typed.v3 occurrence",
            )?;
            (base, Some(crate::decode_opening_clearance(value)?))
        } else {
            (description, None)
        };
        let (description, pane_position_override) =
            if let Some((base, value)) = description.split_once(";pane=") {
                ensure(
                    e.kind == "IFCWINDOW" && base.starts_with("OpenStructure.Typed.v3;"),
                    "IFC: a pane pin requires a Typed.v3 window occurrence",
                )?;
                ensure(
                    *representation != Value::Null,
                    "IFC: a pane pin requires a filling Body",
                )?;
                (base, Some(crate::parse_pane_position(value)?))
            } else {
                (description, None)
            };
        let metadata = types.get(n).map(|ty| &type_metadata[ty]);
        let sidelight = metadata.and_then(|meta| meta.sidelight.as_ref());
        let (description, lite_side_override) =
            if let Some((base, value)) = description.split_once(";lite=") {
                ensure(
                    sidelight.is_some(),
                    "IFC: a lite pin requires a sidelight type",
                )?;
                (base, Some(crate::parse_lite_side(value)?))
            } else {
                (description, None)
            };
        let typed = match description {
            s if s.starts_with("OpenStructure.Typed.v3;") => true,
            "OpenStructure.Typed.v1" => true,
            "OpenStructure.Typed.v2;sill=inherit" | "OpenStructure.Typed.v2;sill=override"
                if e.kind == "IFCWINDOW" =>
            {
                true
            }
            "OpenStructure.Legacy.v1" => false,
            _ => return Err(bad("unsupported hosted opening exchange description")),
        };
        ensure(
            typed == types.contains_key(n),
            "IFC: typed/legacy definition disagrees with type relationship",
        )?;
        let void_id = *fills.get(n).ok_or_else(|| bad("orphan filling"))?;
        let host_id = *hosts
            .get(&void_id)
            .ok_or_else(|| bad("filling void has no host"))?;
        let void = &es[&void_id];
        nulls(void, &[1, 3, 4, 7])?;
        eq(void.at(8)?, Value::Enum("OPENING".into()))?;
        eq(void.at(2)?, e.at(2)?.clone())?;
        ensure(
            parent_of(containers, *n)? == parent_of(containers, host_id)?,
            "IFC: filling and host must share a storey",
        )?;
        let wall = model.resolve_wall(ids[&host_id])?.parameters;
        let (origin, d) = placement(es, void, Some(es[&host_id].at(5)?.reference()?))?;
        let wall_origin = geometry.wall_profile_origins[&host_id];
        ensure(
            d == [1., 0.] && near(origin[1], wall_origin[1]),
            "IFC: rotated/transversely displaced opening unsupported",
        )?;
        let profiles = metadata.and_then(|meta| meta.profiles.as_ref());
        let construction = metadata.and_then(|meta| meta.construction.as_ref());
        let profile_ref = opening_swept_profile(es, void, context, wall.thickness, materials)?;
        let (width, height) = opening_size(
            es,
            profile_ref,
            (e.at(9)?.number()?, e.at(8)?.number()?),
            profiles
                .filter(|p| p.host_cut == OpeningHostCut::Profile)
                .map(|p| p.cut.as_slice()),
            &mut geometry.used_items,
        )?;
        let (fill_origin, fill_dir) = placement(es, e, Some(void.at(5)?.reference()?))?;
        let reverse = fill_dir == [-1., 0.];
        ensure(
            (fill_dir == [1., 0.] || reverse)
                && near(fill_origin[0], if reverse { width } else { 0. })
                && near(fill_origin[1], 0.)
                && near(fill_origin[2], 0.),
            "IFC: unsupported filling placement",
        )?;
        let kind = if e.kind == "IFCDOOR" {
            OpeningKind::Door
        } else {
            OpeningKind::Window
        };
        let op = if let Some(ty) = types.get(n) {
            nulls(e, &[10, 11])?;
            es[ty].at(10)?
        } else {
            eq(
                e.at(10)?,
                Value::Enum(
                    if kind == OpeningKind::Door {
                        "DOOR"
                    } else {
                        "WINDOW"
                    }
                    .into(),
                ),
            )?;
            e.at(11)?
        };
        let roles = types.get(n).and_then(|ty| materials.types.get(ty));
        let mut family = metadata.map(|meta| meta.family(roles)).unwrap_or_default();
        let lengths = metadata.and_then(|meta| meta.lengths.as_ref());
        if lengths.is_some()
            || profiles.is_some()
            || construction.is_some()
            || sidelight.is_some()
            || !family.extrusions.is_empty()
            || roles.is_some()
        {
            ensure(
                *representation != Value::Null,
                "IFC: authored opening profiles, construction, sidelights, accessories, materials or Length drivers require a filling Body",
            )?;
        }
        let (hinge, swing, description) = if kind == OpeningKind::Window {
            if !types.contains_key(n) {
                eq(op, Value::Enum("SINGLE_PANEL".into()))?;
            }
            ensure(!reverse, "IFC: rotated window unsupported")?;
            (DoorHinge::Start, DoorSwing::Left, description)
        } else {
            let swing = if reverse {
                DoorSwing::Right
            } else {
                DoorSwing::Left
            };
            if sidelight.is_some() {
                let (dimensions, hinge) = description
                    .rsplit_once(";hinge=")
                    .ok_or_else(|| bad("missing sidelight door hinge"))?;
                let hinge = match hinge {
                    "Start" => DoorHinge::Start,
                    "End" => DoorHinge::End,
                    _ => return Err(bad("invalid sidelight door hinge")),
                };
                (hinge, swing, dimensions)
            } else {
                let (left, description) = match op {
                    Value::Enum(op) if op == "SINGLE_SWING_LEFT" => (true, description),
                    Value::Enum(op) if op == "SINGLE_SWING_RIGHT" => (false, description),
                    Value::Enum(op) if op == "DOUBLE_DOOR_SINGLE_SWING" => {
                        let widths = types
                            .get(n)
                            .and_then(|ty| paired_door_widths.get(ty))
                            .ok_or_else(|| bad("paired door requires a typed panel layout"))?;
                        let (dimensions, active) = description
                            .rsplit_once(";active=")
                            .ok_or_else(|| bad("missing paired door active side"))?;
                        let (left, active_fraction, inactive_fraction) = match active {
                            "left" => (true, widths[0], widths[1]),
                            "right" => (false, widths[1], widths[0]),
                            _ => return Err(bad("invalid paired door active side")),
                        };
                        ensure(
                            inactive_fraction == 1. - active_fraction,
                            "IFC: paired door widths must be complementary",
                        )?;
                        family.door_leaves = DoorLeaves::Paired { active_fraction };
                        (left, dimensions)
                    }
                    _ => return Err(bad("unsupported door operation")),
                };
                (
                    if left != reverse {
                        DoorHinge::Start
                    } else {
                        DoorHinge::End
                    },
                    swing,
                    description,
                )
            }
        };
        let sill = origin[2];
        let mut width_override = None;
        let mut height_override = None;
        let mut sill_override = None;
        let definition = if let Some(ty) = types.get(n) {
            let type_id = ids[ty];
            let v3 = type_metadata[ty].dimensions;
            let default_sill = if v3.is_none() && kind == OpeningKind::Window {
                window_default_sill(es[ty].at(3)?)?
            } else {
                None
            };
            let (type_width, type_height, type_sill) = if let Some(defaults) = v3 {
                let overrides = occurrence_dimensions_v3(
                    description,
                    kind == OpeningKind::Window,
                    [width, height, sill],
                    defaults,
                )?;
                [width_override, height_override, sill_override] = overrides;
                (defaults[0], defaults[1], defaults[2])
            } else {
                let type_sill = match (description, default_sill) {
                    ("OpenStructure.Typed.v1", None) => sill,
                    ("OpenStructure.Typed.v2;sill=inherit", Some(default)) => {
                        ensure(
                            sill == default,
                            "IFC: inherited sill disagrees with type default",
                        )?;
                        default
                    }
                    ("OpenStructure.Typed.v2;sill=override", Some(default)) => {
                        sill_override = Some(sill);
                        default
                    }
                    _ => return Err(bad("missing or inconsistent typed window v2 metadata")),
                };
                (width, height, type_sill)
            };
            let window_operation = type_metadata[ty].window_operation;
            if let WindowOperation::PairedCasement { start_fraction, .. } = window_operation {
                ensure(
                    sidelight.is_some() || start_fraction == 0.5 || width == type_width,
                    "IFC: off-center paired casement width must match its type",
                )?;
            }
            type_metadata[ty].register(
                model,
                type_id,
                &es[ty],
                [type_width, type_height, type_sill],
                family,
            )?;
            OpeningDefinition::Typed { type_id }
        } else {
            OpeningDefinition::Legacy {
                kind,
                width,
                height,
                sill,
            }
        };
        let mut opening = Opening::new(
            "core.opening",
            OpeningParams {
                open_state,
                width_override,
                height_override,
                sill_override,
                pane_position_override,
                lite_side_override,
                name: e.at(2)?.text()?.into(),
                host: ids[&host_id],
                offset: origin[0] - wall_origin[0],
                definition,
                hinge,
                swing,
            },
        );
        opening.header.id = ids[n];
        if *representation != Value::Null {
            let resolved = model.resolve_opening(&opening.parameters)?;
            let meshes = crate::filling_meshes(&resolved, &wall)?;
            check_tessellated_body(
                es,
                representation,
                context,
                &meshes,
                &mut geometry.used_items,
                materials,
                model,
            )?;
        }
        if let Some(mark) = mark {
            model.opening_marks.insert(opening.id(), mark.to_owned());
        }
        if let Some(clearance) = clearance {
            model.opening_clearances.insert(opening.id(), clearance);
        }
        model.openings.insert(opening.id(), opening);
    }
    ensure(
        es.iter().all(|(id, entity)| {
            !matches!(
                entity.kind.as_str(),
                "IFCTRIANGULATEDFACESET"
                    | "IFCCARTESIANPOINTLIST3D"
                    | "IFCPOLYLINE"
                    | "IFCGRIDAXIS"
                    | "IFCGEOMETRICCURVESET"
                    | "IFCARBITRARYCLOSEDPROFILEDEF"
                    | "IFCARBITRARYPROFILEDEFWITHVOIDS"
            ) || geometry.used_items.contains(id)
        }),
        "IFC: orphan filling geometry, profile, polyline, grid axis or curve set",
    )
}

/// V3 stores shared dimension defaults independently of occurrence geometry.
/// Older dialects are validated by their existing v1/v2 parsing paths.
fn type_dimensions_v3(text: &str, window: bool) -> Result<Option<[f64; 3]>> {
    if !text.starts_with("OpenStructure.Type.v3;") {
        return Ok(None);
    }
    let fields: Vec<_> = text.split(';').collect();
    ensure(
        fields.len() == if window { 4 } else { 3 },
        "IFC: incomplete v3 type defaults",
    )?;
    let mut defaults = [0.0; 3];
    for (i, key) in ["width=", "height=", "sill="]
        .iter()
        .take(if window { 3 } else { 2 })
        .enumerate()
    {
        let text = fields[i + 1]
            .strip_prefix(key)
            .ok_or_else(|| bad("invalid v3 type default field"))?;
        let number = text
            .parse::<f64>()
            .map_err(|_| bad("invalid v3 type default number"))?;
        ensure(
            number.is_finite()
                && (number >= 0.001 || (i == 2 && number == 0.0))
                && text == format!("{number:?}"),
            "IFC: invalid v3 type default",
        )?;
        defaults[i] = number;
    }
    Ok(Some(defaults))
}

fn occurrence_dimensions_v3(
    text: &str,
    window: bool,
    effective: [f64; 3],
    defaults: [f64; 3],
) -> Result<[Option<f64>; 3]> {
    let fields: Vec<_> = text.split(';').collect();
    ensure(
        fields.first() == Some(&"OpenStructure.Typed.v3")
            && fields.len() == if window { 4 } else { 3 },
        "IFC: missing or mixed v3 occurrence metadata",
    )?;
    let mut overrides = [None; 3];
    for (i, key) in ["width=", "height=", "sill="]
        .iter()
        .take(if window { 3 } else { 2 })
        .enumerate()
    {
        match fields[i + 1].strip_prefix(key) {
            Some("inherit") => ensure(
                effective[i] == defaults[i],
                "IFC: inherited dimension disagrees with v3 type default",
            )?,
            Some("override") => overrides[i] = Some(effective[i]),
            _ => return Err(bad("invalid v3 dimension inheritance state")),
        }
    }
    Ok(overrides)
}

fn window_default_sill(value: &Value) -> Result<Option<f64>> {
    if *value == Value::Null {
        return Ok(None);
    }
    let text = value
        .text()?
        .strip_prefix("OpenStructure.WindowType.v2;default_sill=")
        .ok_or_else(|| bad("unsupported window type description"))?;
    let sill = text
        .parse::<f64>()
        .map_err(|_| bad("invalid window type default sill"))?;
    ensure(
        sill.is_finite() && (sill == 0.0 || sill >= 0.001) && text == format!("{sill:?}"),
        "IFC: invalid window type default sill",
    )?;
    Ok(Some(sill))
}

fn read_length_parameters(
    properties: BTreeMap<&str, &Entity>,
    global: &mut BTreeSet<Id>,
    model: &mut Model,
) -> Result<()> {
    let mut expected = BTreeMap::new();
    for (name, property) in properties {
        let (id, value, formula) =
            crate::decode_length_parameter_description(property.at(1)?.text()?)?;
        ensure(
            global.insert(id),
            "IFC: duplicate parameter identity or GlobalId",
        )?;
        let Value::Measure(unit, effective) = property.at(2)? else {
            return Err(bad("project parameter requires a Length or Scalar measure"));
        };
        let mut parameter = LengthParameter::new(
            "core.length_parameter",
            LengthParameterParams {
                name: name.into(),
                unit: *unit,
                value,
                formula,
            },
        );
        parameter.header.id = id;
        model.length_parameters.insert(id, parameter);
        expected.insert(
            id,
            ParameterValue {
                unit: *unit,
                value: *effective,
            },
        );
    }
    ensure(
        evaluate_parameters(&model.length_parameters)? == expected,
        "IFC: project parameter measures disagree with native evaluation",
    )
}

fn read_project_phases(
    properties: BTreeMap<&str, &Entity>,
    global: &mut BTreeSet<Id>,
    model: &mut Model,
) -> Result<()> {
    let mut phases = BTreeMap::new();
    for (name, property) in properties {
        let id = crate::parse_phase_id(property.at(1)?.text()?, "OpenStructure.Phase.v1;id=")?;
        ensure(
            global.insert(id),
            "IFC: duplicate phase identity or GlobalId",
        )?;
        let Value::Integer(order) = property.at(2)? else {
            return Err(bad("phase order requires IFCINTEGER"));
        };
        let order = u32::try_from(*order).map_err(|_| bad("invalid phase order"))?;
        let mut phase = new_phase(name, order);
        phase.header.id = id;
        phases.insert(id, phase);
    }
    model.phases = phases;
    Ok(())
}

fn lifecycle_phase(property: &Entity, phases: &BTreeMap<Id, Phase>) -> Result<Id> {
    let id = crate::parse_phase_id(property.at(1)?.text()?, "OpenStructure.PhaseRef.v1;id=")?;
    let phase = phases
        .get(&id)
        .ok_or_else(|| bad("lifecycle references an unknown phase"))?;
    ensure(
        matches!(property.at(2)?, Value::Label(name) if name == &phase.parameters.name),
        "IFC: lifecycle phase label disagrees with its referenced phase",
    )?;
    Ok(id)
}

fn read_property_sets(
    es: &Entities,
    project: u32,
    ids: &BTreeMap<u32, Id>,
    global: &mut BTreeSet<Id>,
    model: &mut Model,
) -> Result<()> {
    let mut used = BTreeSet::new();
    let mut has_phases = false;
    let mut lifecycles = BTreeMap::new();
    for relation in es
        .values()
        .filter(|e| e.kind == "IFCRELDEFINESBYPROPERTIES")
    {
        nulls(relation, &[1, 2, 3])?;
        let owner = one(relation.at(4)?)?.reference()?;
        let set_id = relation.at(5)?.reference()?;
        let set = entity(es, set_id, "IFCPROPERTYSET")?;
        ensure(used.insert(set_id), "IFC: reused property set")?;
        nulls(set, &[1, 3])?;
        let set_name = set.at(2)?.text()?;
        let limit = match set_name {
            crate::LENGTH_SET_NAME | crate::PHASE_SET_NAME => {
                ensure(
                    owner == project,
                    "IFC: project properties must be attached to the project",
                )?;
                if set_name == crate::LENGTH_SET_NAME {
                    MAX_LENGTH_PARAMETERS
                } else {
                    MAX_PHASES
                }
            }
            crate::LIFECYCLE_SET_NAME => {
                ensure(
                    matches!(
                        es[&owner].kind.as_str(),
                        "IFCWALL"
                            | "IFCSLAB"
                            | "IFCCOLUMN"
                            | "IFCSTAIRFLIGHT"
                            | "IFCRAMPFLIGHT"
                            | "IFCRAILING"
                            | "IFCDOOR"
                            | "IFCWINDOW"
                    ),
                    "IFC: lifecycle requires a supported building element occurrence",
                )?;
                2
            }
            _ => return Err(bad("unsupported property set")),
        };
        let refs = set.at(4)?.list()?;
        ensure(
            (1..=limit).contains(&refs.len()),
            "IFC: invalid property count",
        )?;
        let mut properties = BTreeMap::new();
        for reference in refs {
            let n = reference.reference()?;
            ensure(used.insert(n), "IFC: reused property")?;
            let property = entity(es, n, "IFCPROPERTYSINGLEVALUE")?;
            nulls(property, &[3])?;
            let name = property.at(0)?.text()?;
            ensure(
                name.chars().count() <= 255 && properties.insert(name, property).is_none(),
                "IFC: invalid or duplicate property name",
            )?;
        }
        match set_name {
            crate::LENGTH_SET_NAME => {
                ensure(
                    model.length_parameters.is_empty(),
                    "IFC: duplicate project Length set",
                )?;
                read_length_parameters(properties, global, model)?;
            }
            crate::PHASE_SET_NAME => {
                ensure(!has_phases, "IFC: duplicate project phase set")?;
                read_project_phases(properties, global, model)?;
                has_phases = true;
            }
            _ => {
                ensure(
                    lifecycles.insert(ids[&owner], properties).is_none(),
                    "IFC: duplicate element lifecycle set",
                )?;
            }
        }
    }
    ensure(
        es.iter().all(|(n, e)| {
            !matches!(e.kind.as_str(), "IFCPROPERTYSET" | "IFCPROPERTYSINGLEVALUE")
                || used.contains(n)
        }),
        "IFC: orphan property or property set",
    )?;
    ensure(
        lifecycles.is_empty() || has_phases,
        "IFC: element lifecycle requires explicit project phases",
    )?;
    for (owner, mut properties) in lifecycles {
        let created = properties
            .remove("CreatedPhase")
            .ok_or_else(|| bad("missing lifecycle CreatedPhase"))?;
        let created_in = lifecycle_phase(created, &model.phases)?;
        let demolished_in = properties
            .remove("DemolishedPhase")
            .map(|p| lifecycle_phase(p, &model.phases))
            .transpose()?;
        ensure(properties.is_empty(), "IFC: unknown lifecycle property")?;
        model.element_lifecycles.insert(
            owner,
            ElementLifecycle {
                created_in,
                demolished_in,
            },
        );
    }
    Ok(())
}

pub fn import(bytes: &[u8]) -> Result<Exchange<Model>> {
    let es = step::parse(bytes)?;
    if let Some((n, entity)) = es
        .iter()
        .find(|(_, entity)| matches!(entity.kind.as_str(), "IFCROOF" | "IFCCOVERING"))
    {
        return Err(os_core::Error::Unsupported(format!(
            "IFC #{n}: {} import is unsupported; native roofs/ceilings cannot be silently omitted",
            entity.kind
        )));
    }
    // Arity and entity whitelist prevent silently ignoring additional product types,
    // properties, materials, styles, custom openings or unsupported geometry.
    let arities: BTreeMap<&str, usize> = [
        ("IFCPROJECT", 9),
        ("IFCRELDEFINESBYPROPERTIES", 6),
        ("IFCPROPERTYSET", 5),
        ("IFCPROPERTYSINGLEVALUE", 4),
        ("IFCSITE", 14),
        ("IFCBUILDING", 12),
        ("IFCBUILDINGSTOREY", 10),
        ("IFCWALL", 9),
        ("IFCSLAB", 9),
        ("IFCCOLUMN", 9),
        ("IFCSTAIRFLIGHT", 13),
        ("IFCRAMPFLIGHT", 9),
        ("IFCRAILING", 9),
        ("IFCRAILINGTYPE", 10),
        ("IFCRELCONNECTSELEMENTS", 7),
        ("IFCWALLTYPE", 10),
        ("IFCMATERIALLAYER", 7),
        ("IFCMATERIALLAYERSET", 3),
        ("IFCMATERIALLAYERSETUSAGE", 5),
        ("IFCGRID", 11),
        ("IFCGRIDAXIS", 3),
        ("IFCGEOMETRICCURVESET", 1),
        ("IFCANNOTATION", 7),
        ("IFCPOLYLINE", 1),
        ("IFCARBITRARYCLOSEDPROFILEDEF", 3),
        ("IFCARBITRARYPROFILEDEFWITHVOIDS", 4),
        ("IFCOPENINGELEMENT", 9),
        ("IFCDOOR", 13),
        ("IFCWINDOW", 13),
        ("IFCDOORTYPE", 13),
        ("IFCWINDOWTYPE", 13),
        ("IFCWINDOWPANELPROPERTIES", 9),
        ("IFCWINDOWLININGPROPERTIES", 16),
        ("IFCMATERIAL", 3),
        ("IFCCOLOURRGB", 4),
        ("IFCSURFACESTYLESHADING", 2),
        ("IFCSURFACESTYLE", 3),
        ("IFCSTYLEDITEM", 3),
        ("IFCMATERIALCONSTITUENT", 5),
        ("IFCMATERIALCONSTITUENTSET", 3),
        ("IFCRELASSOCIATESMATERIAL", 6),
        ("IFCDOORPANELPROPERTIES", 9),
        ("IFCRELVOIDSELEMENT", 6),
        ("IFCRELFILLSELEMENT", 6),
        ("IFCRELDEFINESBYTYPE", 6),
        ("IFCRELAGGREGATES", 6),
        ("IFCRELCONTAINEDINSPATIALSTRUCTURE", 6),
        ("IFCGEOMETRICREPRESENTATIONCONTEXT", 6),
        ("IFCSIUNIT", 4),
        ("IFCUNITASSIGNMENT", 1),
        ("IFCCARTESIANPOINT", 1),
        ("IFCCARTESIANPOINTLIST3D", 1),
        ("IFCTRIANGULATEDFACESET", 5),
        ("IFCDIRECTION", 1),
        ("IFCAXIS2PLACEMENT3D", 3),
        ("IFCAXIS2PLACEMENT2D", 2),
        ("IFCLOCALPLACEMENT", 2),
        ("IFCRECTANGLEPROFILEDEF", 5),
        ("IFCEXTRUDEDAREASOLID", 4),
        ("IFCSHAPEREPRESENTATION", 4),
        ("IFCPRODUCTDEFINITIONSHAPE", 3),
    ]
    .into();
    for (n, e) in &es {
        let count = arities.get(e.kind.as_str()).ok_or_else(|| {
            os_core::Error::Unsupported(format!("IFC #{n}: {} is outside the wall subset", e.kind))
        })?;
        ensure(
            e.args.len() == *count,
            format!("IFC #{n}: wrong {} argument count", e.kind),
        )?;
    }
    let projects: Vec<_> = es.iter().filter(|(_, e)| e.kind == "IFCPROJECT").collect();
    ensure(projects.len() == 1, "IFC: exactly one project required")?;
    let (&project_step, project) = projects[0];
    nulls(project, &[1, 3, 4, 5, 6])?;
    let context_ref = one(project.at(7)?)?;
    let context = target(&es, context_ref, "IFCGEOMETRICREPRESENTATIONCONTEXT")?;
    nulls(context, &[0, 5])?;
    eq(context.at(1)?, Value::Text("Model".into()))?;
    eq(context.at(2)?, Value::Number(3.))?;
    ensure(
        context.at(3)?.number()? > 0.,
        "IFC: precision must be positive",
    )?;
    ensure(
        axis(&es, context.at(4)?)? == ([0., 0., 0.], [1., 0.]),
        "IFC: nonidentity world context unsupported",
    )?;
    let units = target(&es, project.at(8)?, "IFCUNITASSIGNMENT")?;
    let unit = target(&es, one(units.at(0)?)?, "IFCSIUNIT")?;
    ensure(
        unit.args
            == [
                Value::Derived,
                Value::Enum("LENGTHUNIT".into()),
                Value::Null,
                Value::Enum("METRE".into()),
            ],
        "IFC: only SI metres supported",
    )?;

    let mut ids = BTreeMap::new();
    let mut global = BTreeSet::new();
    for (n, e) in &es {
        if matches!(
            e.kind.as_str(),
            "IFCPROJECT"
                | "IFCSITE"
                | "IFCBUILDING"
                | "IFCBUILDINGSTOREY"
                | "IFCGRID"
                | "IFCANNOTATION"
                | "IFCWALL"
                | "IFCSLAB"
                | "IFCCOLUMN"
                | "IFCSTAIRFLIGHT"
                | "IFCRAMPFLIGHT"
                | "IFCRAILING"
                | "IFCRAILINGTYPE"
                | "IFCRELCONNECTSELEMENTS"
                | "IFCWALLTYPE"
                | "IFCOPENINGELEMENT"
                | "IFCDOOR"
                | "IFCWINDOW"
                | "IFCDOORTYPE"
                | "IFCWINDOWTYPE"
                | "IFCWINDOWPANELPROPERTIES"
                | "IFCWINDOWLININGPROPERTIES"
                | "IFCDOORPANELPROPERTIES"
                | "IFCRELVOIDSELEMENT"
                | "IFCRELFILLSELEMENT"
                | "IFCRELDEFINESBYTYPE"
                | "IFCRELDEFINESBYPROPERTIES"
                | "IFCPROPERTYSET"
                | "IFCRELAGGREGATES"
                | "IFCRELASSOCIATESMATERIAL"
                | "IFCRELCONTAINEDINSPATIALSTRUCTURE"
        ) {
            let id = identity(e.at(0)?.text()?)?;
            ensure(global.insert(id), "IFC: duplicate GlobalId")?;
            if !e.kind.starts_with("IFCREL")
                && !matches!(
                    e.kind.as_str(),
                    "IFCDOORPANELPROPERTIES"
                        | "IFCWINDOWPANELPROPERTIES"
                        | "IFCWINDOWLININGPROPERTIES"
                )
            {
                ensure(
                    e.at(2)?.text()?.chars().count() <= 255,
                    "IFC: Label name exceeds 255 characters",
                )?;
                ids.insert(*n, id);
            }
        }
    }
    let mut parents = BTreeMap::new();
    let mut containers = BTreeMap::new();
    for e in es.values() {
        let containment = e.kind == "IFCRELCONTAINEDINSPATIALSTRUCTURE";
        if !containment && e.kind != "IFCRELAGGREGATES" {
            continue;
        }
        nulls(e, &[1, 2, 3])?;
        let parent = e.at(if containment { 5 } else { 4 })?.reference()?;
        let children = e.at(if containment { 4 } else { 5 })?.list()?;
        ensure(!children.is_empty(), "IFC: empty relationship")?;
        for c in children {
            let child = c.reference()?;
            let pk = es[&parent].kind.as_str();
            let ck = es[&child].kind.as_str();
            ensure(
                if containment {
                    (pk == "IFCBUILDINGSTOREY"
                        && matches!(
                            ck,
                            "IFCWALL"
                                | "IFCSLAB"
                                | "IFCCOLUMN"
                                | "IFCSTAIRFLIGHT"
                                | "IFCRAMPFLIGHT"
                                | "IFCRAILING"
                                | "IFCDOOR"
                                | "IFCWINDOW"
                        ))
                        || (pk == "IFCBUILDING" && matches!(ck, "IFCGRID" | "IFCANNOTATION"))
                } else {
                    matches!(
                        (pk, ck),
                        ("IFCPROJECT", "IFCSITE")
                            | ("IFCSITE", "IFCBUILDING")
                            | ("IFCBUILDING", "IFCBUILDINGSTOREY")
                    )
                },
                "IFC: unsupported spatial hierarchy",
            )?;
            let map = if containment {
                &mut containers
            } else {
                &mut parents
            };
            ensure(
                map.insert(child, parent).is_none(),
                "IFC: multiple containment/decomposition parents",
            )?;
        }
    }
    let mut model = Model::new(project.at(2)?.text()?);
    model.project.header.id = ids[&project_step];
    read_property_sets(&es, project_step, &ids, &mut global, &mut model)?;
    model.sites.clear();
    model.buildings.clear();
    model.levels.clear();
    for (n, e) in &es {
        if !matches!(
            e.kind.as_str(),
            "IFCSITE" | "IFCBUILDING" | "IFCBUILDINGSTOREY"
        ) {
            continue;
        }
        nulls(e, &[1, 3, 4, 6, 7])?;
        eq(e.at(8)?, Value::Enum("ELEMENT".into()))?;
        let parent = parent_of(&parents, *n)?;
        let parent_placement = if parent == project_step {
            None
        } else {
            Some(es[&parent].at(5)?.reference()?)
        };
        let (xyz, d) = placement(&es, e, parent_placement)?;
        ensure(
            d == [1., 0.] && xyz[0] == 0. && xyz[1] == 0.,
            "IFC: translated/rotated spatial origins unsupported",
        )?;
        let name = e.at(2)?.text()?.to_owned();
        let id = ids[n];
        match e.kind.as_str() {
            "IFCSITE" => {
                nulls(e, &[9, 10, 11, 12, 13])?;
                ensure(xyz[2] == 0., "IFC: site offset unsupported")?;
                let mut v = Site::new(
                    "core.site",
                    SiteParams {
                        name,
                        project: id_of(&ids, parent)?,
                    },
                );
                v.header.id = id;
                model.sites.insert(id, v);
            }
            "IFCBUILDING" => {
                nulls(e, &[9, 10, 11])?;
                ensure(xyz[2] == 0., "IFC: building offset unsupported")?;
                let mut v = Building::new(
                    "core.building",
                    BuildingParams {
                        name,
                        site: id_of(&ids, parent)?,
                    },
                );
                v.header.id = id;
                model.buildings.insert(id, v);
            }
            _ => {
                ensure(
                    (e.at(9)?.number()? - xyz[2]).abs() < 1e-8,
                    "IFC: storey elevation disagrees with placement",
                )?;
                let mut v = Level::new(
                    "core.level",
                    LevelParams {
                        name,
                        elevation: xyz[2],
                        building: id_of(&ids, parent)?,
                    },
                );
                v.header.id = id;
                model.levels.insert(id, v);
            }
        }
    }
    let mut materials = read_material_graph(&es, &ids, &mut global, &mut model)?;
    let mut geometry = ImportGeometry::default();
    read_flights(
        &es,
        &ids,
        &containers,
        context_ref,
        &mut materials,
        &mut geometry.used_items,
        &mut model,
    )?;
    read_railings(
        &es,
        &ids,
        &containers,
        context_ref,
        &mut materials,
        &mut geometry.used_items,
        &mut model,
    )?;
    read_grids(
        &es,
        &ids,
        &containers,
        context_ref,
        &mut global,
        &mut geometry.used_items,
        &mut model,
    )?;
    for (n, e) in &es {
        if e.kind == "IFCCOLUMN" {
            let parent = parent_of(&containers, *n)?;
            let level = ids[&parent];
            let storey = entity(&es, parent, "IFCBUILDINGSTOREY")?;
            let material = materials.direct_materials.get(n).copied();
            let (params, solid_id) =
                column_parameters(&es, e, storey, level, context_ref, material)?;
            os_geometry::columns::column_mesh(&params, model.levels[&level].parameters.elevation)?;
            materials.check_style(solid_id, material, &model)?;
            let mut column = Column::new("core.column", params);
            column.header.id = ids[n];
            model.columns.insert(column.id(), column);
            continue;
        }
        if e.kind == "IFCSLAB" {
            let parent = parent_of(&containers, *n)?;
            let storey = entity(&es, parent, "IFCBUILDINGSTOREY")?;
            let material = materials.direct_materials.get(n).copied();
            let (params, solid_id) = floor_parameters(
                &es,
                e,
                storey,
                ids[&parent],
                context_ref,
                material,
                &mut geometry.used_items,
            )?;
            let top_z = model.levels[&params.level].parameters.elevation + params.top_offset;
            os_geometry::floor_holes::extrude_floor_rings(
                &params.boundary,
                &params.holes,
                top_z,
                params.thickness,
            )?
            .validate()?;
            materials.check_style(solid_id, material, &model)?;
            let mut floor = Floor::new("core.floor", params);
            floor.header.id = ids[n];
            model.floors.insert(floor.id(), floor);
            continue;
        }
        if e.kind != "IFCWALL" {
            continue;
        }
        let assignment = model.wall_type_assignments.get(&ids[n]);
        nulls(e, &[1, 4, 7])?;
        if assignment.is_none() {
            nulls(e, &[3])?;
        }
        eq(e.at(8)?, Value::Enum("NOTDEFINED".into()))?;
        let parent = parent_of(&containers, *n)?;
        let (origin, d) = placement(&es, e, Some(es[&parent].at(5)?.reference()?))?;
        ensure(origin[2] == 0., "IFC: wall base offset unsupported")?;
        let definition = target(&es, e.at(6)?, "IFCPRODUCTDEFINITIONSHAPE")?;
        nulls(definition, &[0, 1])?;
        let (body, wall_axis) = match (assignment, definition.at(2)?.list()?) {
            (None, [body]) => (body, None),
            (Some(_), [body, axis]) => (body, Some(axis)),
            _ => return Err(bad("invalid wall Body/Axis representations")),
        };
        let (solid_id, solid) = swept_body(&es, body, context_ref)?;
        let material = materials.direct_materials.get(n).copied();
        materials.check_style(solid_id, material, &model)?;
        ensure(
            axis(&es, solid.at(1)?)? == ([0., 0., 0.], [1., 0.]),
            "IFC: solid transform unsupported",
        )?;
        ensure(
            coords(&es, solid.at(2)?, "IFCDIRECTION")? == [0., 0., 1.],
            "IFC: nonvertical extrusion unsupported",
        )?;
        let profile = target(&es, solid.at(0)?, "IFCRECTANGLEPROFILEDEF")?;
        eq(profile.at(0)?, Value::Enum("AREA".into()))?;
        nulls(profile, &[1])?;
        let pa = target(&es, profile.at(2)?, "IFCAXIS2PLACEMENT2D")?;
        nulls(pa, &[1])?;
        let center = coords(&es, pa.at(0)?, "IFCCARTESIANPOINT")?;
        ensure(center.len() == 2, "IFC: expected 2D profile center")?;
        let length = profile.at(3)?.number()?;
        let thickness = profile.at(4)?.number()?;
        let height = solid.at(3)?.number()?;
        ensure(
            length > 1e-6 && (length * thickness * height).is_finite(),
            "IFC: invalid length/volume",
        )?;
        let x = center[0] - length / 2.;
        let y = center[1];
        let (base_thickness, base_material) =
            if let (Some(assignment), Some(axis)) = (assignment, wall_axis) {
                let total: f64 = model.wall_types[&assignment.type_id]
                    .parameters
                    .layers
                    .iter()
                    .map(|l| l.thickness)
                    .sum();
                ensure(
                    thickness == total && x == 0. && y == 0.,
                    "IFC: compound wall gross body disagrees with layer thickness or centerline",
                )?;
                check_wall_axis(&es, axis, context_ref, length, &mut geometry.used_items)?;
                let base = crate::parse_compound_wall_description(e.at(3)?.text()?)?;
                if let Some(id) = base.1 {
                    ensure(
                        model.materials.contains_key(&id),
                        "IFC: missing compound wall base material",
                    )?;
                    materials.used_materials.insert(id);
                }
                base
            } else {
                (thickness, material)
            };
        geometry.wall_profile_origins.insert(*n, [x, y]);
        let start = Point2::new(
            origin[0] + d[0] * x - d[1] * y,
            origin[1] + d[1] * x + d[0] * y,
        );
        let mut wall = Wall::new(
            "org.openstructure.walls.wall",
            WallParams {
                name: e.at(2)?.text()?.into(),
                path: os_model::WallPath::Straight {
                    start,
                    end: Point2::new(start.x + d[0] * length, start.y + d[1] * length),
                },
                thickness: base_thickness,
                height,
                level: id_of(&ids, parent)?,
                material: base_material,
            },
        );
        wall.header.id = ids[n];
        model.walls.insert(wall.id(), wall);
    }
    ensure(
        materials.used_materials.len() == model.materials.len(),
        "IFC: orphan material",
    )?;
    import_openings(
        &es,
        &ids,
        &containers,
        &mut geometry,
        context_ref,
        &mut model,
        &mut materials,
    )?;
    ensure(
        materials.checked_styles.len() == materials.styles.len(),
        "IFC: styled item is outside a supported element Body",
    )?;
    model.validate()?;
    let mut warnings = vec!["Imported the restricted IFC4 wall subset; created a default native 3D view. Compound wall types, ordered layers, wall assignments and referenced materials are restored. Native views, material cut patterns, unreferenced materials and extension properties cannot be recovered from this exchange.".into()];
    if !model.openings.is_empty() {
        warnings.push("Imported hosted opening voids and filling semantics, including supported authored profiles. Native filling geometry is regenerated from those semantics; each supplied IFC exchange Body was checked against that geometry.".into());
    }
    Ok(Exchange {
        value: model,
        warnings,
    })
}
