"""Independent IFC4 hosted-opening gate; invoked by the ignored Rust integration test.

Uses the existing development-only IfcOpenShell environment. Unlike the baseline
tools/validate-ifc.py (which expects gross wall volume), check actual OCC voids,
placement chains, source UUIDs, source dimensions and physical door hinge/swing.
No OpenStructure IFC reader or native geometry implementation is used here.
"""
import csv
from collections import Counter
import json
import math
from pathlib import Path
import sys
import uuid

import ifcopenshell
import ifcopenshell.geom
import ifcopenshell.util.placement
import ifcopenshell.util.shape
import ifcopenshell.validate
import numpy as np


def native_id(entity):
    return str(uuid.UUID(ifcopenshell.guid.expand(entity.GlobalId)))

def metadata_id(description):
    token = description.split(";id=")[1].split(";")[0]
    return str(uuid.UUID(ifcopenshell.guid.expand(token)))


def matrix(entity):
    return ifcopenshell.util.placement.get_local_placement(entity.ObjectPlacement)


def check_color(item, expected_color):
    if expected_color == "-":
        assert not item.StyledByItem
        return
    styled, = item.StyledByItem
    style, = styled.Styles
    assert style.is_a("IfcSurfaceStyle") and style.Side == "BOTH"
    shade, = style.Styles
    assert shade.is_a("IfcSurfaceStyleShading") and shade.Transparency is None
    rgb = shade.SurfaceColour
    assert [rgb.Red, rgb.Green, rgb.Blue] == [
        int(expected_color[i:i + 2], 16) / 255. for i in (0, 2, 4)
    ]

def check_grids(model, specification):
    expected = {row[0]: row[1:] for row in (record.split(",") for record in specification.split("|"))} if specification else {}

    segments = {}

    def check_axis(identifier, name, curve, building):
        expected_name, expected_building, *coordinates = expected.pop(identifier)
        assert name == expected_name and native_id(building) == expected_building
        assert curve.is_a("IfcPolyline")
        segments[identifier] = np.array([point.Coordinates for point in curve.Points])
        np.testing.assert_allclose([point.Coordinates for point in curve.Points],
                                   np.asarray(coordinates, dtype=float).reshape((2, 2)), atol=1e-8)

    for grid in model.by_type("IfcGrid"):
        assert grid.PredefinedType == "RECTANGULAR" and not grid.WAxes
        relationship, = grid.ContainedInStructure
        building = relationship.RelatingStructure
        assert building.is_a("IfcBuilding")
        assert grid.ObjectPlacement.PlacementRelTo == building.ObjectPlacement
        np.testing.assert_allclose(matrix(grid), np.eye(4), atol=1e-8)
        shape, = grid.Representation.Representations
        assert (shape.RepresentationIdentifier, shape.RepresentationType) == ("FootPrint", "GeometricCurveSet")
        curves, = shape.Items
        axes = grid.UAxes + grid.VAxes
        assert curves.is_a("IfcGeometricCurveSet") and set(curves.Elements) == {axis.AxisCurve for axis in axes}
        identifiers = grid.Description.split(";axes=")[1].split(",")
        assert len(identifiers) == len(axes)
        for token, axis in zip(identifiers, axes):
            assert axis.SameSense
            check_axis(str(uuid.UUID(ifcopenshell.guid.expand(token))), axis.AxisTag, axis.AxisCurve, building)
    for grid in model.by_type("IfcAnnotation"):
        assert grid.ObjectType == "OpenStructure.GridDatum"
        relationship, = grid.ContainedInStructure
        building = relationship.RelatingStructure
        assert building.is_a("IfcBuilding")
        assert grid.ObjectPlacement.PlacementRelTo == building.ObjectPlacement
        np.testing.assert_allclose(matrix(grid), np.eye(4), atol=1e-8)
        shape, = grid.Representation.Representations
        assert (shape.RepresentationIdentifier, shape.RepresentationType) == ("Annotation", "Annotation2D")
        curves, = shape.Items
        assert curves.is_a("IfcGeometricCurveSet")
        curve, = curves.Elements
        check_axis(native_id(grid), grid.Name, curve, building)
    assert not expected
    return segments


def check_direct_material(product, solid, color, material_id):
    associations = [rel for rel in product.HasAssociations if rel.is_a("IfcRelAssociatesMaterial")]
    if material_id:
        material, = [rel.RelatingMaterial for rel in associations]
        assert material.is_a("IfcMaterial") and metadata_id(material.Description) == material_id
    else:
        assert not associations
    check_color(solid, color)


def check_slabs(model, expected, settings):
    slabs = model.by_type("IfcSlab")
    assert {native_id(slab) for slab in slabs} == set(expected)
    for slab in slabs:
        name, storey_id, elevation, offset, depth, area, color, material_id, _, ring_spec = expected[native_id(slab)]
        elevation, offset, depth, area = map(float, (elevation, offset, depth, area))
        assert slab.Name == name and slab.PredefinedType == "FLOOR"
        relation, = slab.ContainedInStructure
        storey = relation.RelatingStructure
        assert native_id(storey) == storey_id
        assert slab.ObjectPlacement.PlacementRelTo == storey.ObjectPlacement
        np.testing.assert_allclose(matrix(slab)[:3, 3], [0., 0., elevation + offset], atol=1e-8)
        body, = slab.Representation.Representations
        assert (body.RepresentationIdentifier, body.RepresentationType) == ("Body", "SweptSolid")
        prism, = body.Items
        assert prism.is_a("IfcExtrudedAreaSolid") and prism.Depth == depth
        assert prism.Position.Location.Coordinates == (0., 0., -depth)
        assert prism.ExtrudedDirection.DirectionRatios == (0., 0., 1.)
        rings = [[tuple(map(float, point.split(","))) for point in ring.split("/")] for ring in ring_spec.split("#")]
        profile = prism.SweptArea
        assert profile.is_a() == ("IfcArbitraryProfileDefWithVoids" if len(rings) > 1 else "IfcArbitraryClosedProfileDef")
        curves = (profile.OuterCurve,) + (profile.InnerCurves if len(rings) > 1 else ())
        assert len(curves) == len(rings)
        for curve, ring in zip(curves, rings):
            assert curve.is_a("IfcPolyline") and curve.Points[0] == curve.Points[-1]
            assert [point.Coordinates for point in curve.Points[:-1]] == ring
        check_direct_material(slab, prism, color, material_id)
        shape = ifcopenshell.geom.create_shape(settings, slab)
        assert math.isclose(ifcopenshell.util.shape.get_volume(shape.geometry), area * depth, abs_tol=1e-8)
        vertices = ifcopenshell.util.shape.get_vertices(shape.geometry)
        np.testing.assert_allclose(vertices.min(axis=0), [min(x for x, _ in rings[0]), min(y for _, y in rings[0]), elevation + offset - depth], atol=1e-8)
        np.testing.assert_allclose(vertices.max(axis=0), [max(x for x, _ in rings[0]), max(y for _, y in rings[0]), elevation + offset], atol=1e-8)

def check_columns(model, expected, settings):
    columns = model.by_type("IfcColumn")
    assert {native_id(column) for column in columns} == set(expected)
    for column in columns:
        name, storey_id, z, x, y, w, d, height, offset, color, material_id, _ = expected[native_id(column)]
        z, x, y, w, d, height, offset = map(float, (z, x, y, w, d, height, offset))
        assert column.Name == name and column.PredefinedType == "COLUMN"
        relation, = column.ContainedInStructure
        storey = relation.RelatingStructure
        assert native_id(storey) == storey_id
        assert column.ObjectPlacement.PlacementRelTo == storey.ObjectPlacement
        position = matrix(column)
        np.testing.assert_allclose(position[:3, 3], [x, y, z + offset], atol=1e-8)
        np.testing.assert_allclose(position[:3, :3], np.eye(3), atol=1e-8)
        body, = column.Representation.Representations
        assert (body.RepresentationIdentifier, body.RepresentationType) == ("Body", "SweptSolid")
        prism, = body.Items
        assert prism.is_a("IfcExtrudedAreaSolid") and prism.Depth == height
        assert prism.Position.Location.Coordinates == (0., 0., 0.)
        assert prism.ExtrudedDirection.DirectionRatios == (0., 0., 1.)
        profile = prism.SweptArea
        assert profile.is_a("IfcRectangleProfileDef") and profile.Position is None
        assert (profile.XDim, profile.YDim) == (w, d)
        check_direct_material(column, prism, color, material_id)
        shape = ifcopenshell.geom.create_shape(settings, column)
        assert math.isclose(ifcopenshell.util.shape.get_volume(shape.geometry), w * d * height, abs_tol=1e-8)
        vertices = ifcopenshell.util.shape.get_vertices(shape.geometry)
        np.testing.assert_allclose(vertices.min(axis=0), [x - w / 2., y - d / 2., z + offset], atol=1e-8)
        np.testing.assert_allclose(vertices.max(axis=0), [x + w / 2., y + d / 2., z + offset + height], atol=1e-8)


def check_flights(model, expected, settings):
    flights = model.by_type("IfcStairFlight") + model.by_type("IfcRampFlight")
    assert {native_id(flight) for flight in flights} == set(expected)
    for flight in flights:
        kind, name, lower, upper, low_z, high_z, sx, sy, ex, ey, width, depth, n, color, material, _ = expected[native_id(flight)]
        low_z, high_z, sx, sy, ex, ey, width, depth = map(float, (low_z, high_z, sx, sy, ex, ey, width, depth))
        n = int(n)
        assert flight.is_a() == kind and flight.Name == name and flight.PredefinedType == "STRAIGHT"
        relation, = flight.ContainedInStructure
        lower_storey = relation.RelatingStructure
        assert native_id(lower_storey) == lower
        assert flight.ObjectPlacement.PlacementRelTo == lower_storey.ObjectPlacement
        upper_token, endpoint, thickness = flight.Description.split(";")[1:]
        assert str(uuid.UUID(ifcopenshell.guid.expand(upper_token.split("=")[1]))) == upper
        assert tuple(map(float, endpoint.split("=")[1].split(","))) == (ex, ey)
        assert float(thickness.split("=")[1]) == depth
        run, rise = math.hypot(ex - sx, ey - sy), high_z - low_z
        direction = np.array([ex - sx, ey - sy]) / run
        normal = np.array([-direction[1], direction[0]])
        np.testing.assert_allclose(matrix(flight)[:3, 3], [sx, sy, low_z], atol=1e-8)
        np.testing.assert_allclose(matrix(flight)[:2, 0], direction, atol=1e-8)
        if n:
            assert flight.NumberOfRisers == flight.NumberOfTreads == n
            assert math.isclose(flight.RiserHeight, rise / n)
            assert math.isclose(flight.TreadLength, run / n)
        body, = flight.Representation.Representations
        assert (body.RepresentationIdentifier, body.RepresentationType) == ("Body", "SweptSolid")
        prism, = body.Items
        assert prism.is_a("IfcExtrudedAreaSolid") and prism.Depth == width
        assert prism.Position.Location.Coordinates == (0., width / 2., 0.)
        assert prism.Position.Axis.DirectionRatios == (0., -1., 0.)
        profile = prism.SweptArea
        assert profile.is_a("IfcArbitraryClosedProfileDef")
        assert profile.OuterCurve.Points[0] == profile.OuterCurve.Points[-1]
        assert len(profile.OuterCurve.Points) == (4 + 2 * n if n else 5)
        check_direct_material(flight, prism, color, material)
        shape = ifcopenshell.geom.create_shape(settings, flight)
        volume = run * width * (depth + (rise / (2. * n) if n else 0.))
        assert math.isclose(ifcopenshell.util.shape.get_volume(shape.geometry), volume, abs_tol=1e-8)
        vertices = ifcopenshell.util.shape.get_vertices(shape.geometry)
        footprint = np.array([np.array([x, y]) + offset * normal
                              for x, y in [(sx, sy), (ex, ey)] for offset in (-width / 2., width / 2.)])
        np.testing.assert_allclose(vertices.min(axis=0), [*footprint.min(axis=0), low_z - depth], atol=1e-8)
        np.testing.assert_allclose(vertices.max(axis=0), [*footprint.max(axis=0), high_z], atol=1e-8)


def check_railings(model, expected, expected_types, settings):
    types = model.by_type("IfcRailingType")
    assert {native_id(ty) for ty in types} == set(expected_types)
    for ty in types:
        name, dimensions, material = expected_types[native_id(ty)]
        assert ty.Name == name and ty.PredefinedType == "GUARDRAIL"
        prefix, encoded_dimensions = ty.Description.split(";")
        assert prefix == "OpenStructure.StairRailingType.v1"
        assert list(map(float, encoded_dimensions.split(","))) == list(map(float, dimensions.split(",")))
        if material:
            relation, = ty.HasAssociations
            assert relation.is_a("IfcRelAssociatesMaterial")
            assert metadata_id(relation.RelatingMaterial.Description) == material
        else:
            assert not ty.HasAssociations

    rails = model.by_type("IfcRailing")
    assert {native_id(rail) for rail in rails} == set(expected)
    for rail in rails:
        name, stair, type_id, side, lower, members, color, *bounds, _ = expected[native_id(rail)]
        assert rail.Name == name and rail.PredefinedType == "GUARDRAIL"
        assert rail.Description == f"OpenStructure.StairRailing.v1;side={side}"
        assert not rail.HasAssociations
        typed, = rail.IsTypedBy
        assert native_id(typed.RelatingType) == type_id
        connected, = rail.ConnectedFrom
        host = connected.RelatingElement
        assert host.is_a("IfcStairFlight") and native_id(host) == stair
        contained, = rail.ContainedInStructure
        assert native_id(contained.RelatingStructure) == lower
        assert rail.ObjectPlacement.PlacementRelTo == host.ObjectPlacement
        np.testing.assert_allclose(matrix(rail), matrix(host), atol=1e-8)
        body, = rail.Representation.Representations
        assert (body.RepresentationIdentifier, body.RepresentationType) == ("Body", "Tessellation")
        assert len(body.Items) == int(members)
        for item in body.Items:
            assert item.is_a("IfcTriangulatedFaceSet") and item.Closed
            check_color(item, color)
        shape = ifcopenshell.geom.create_shape(settings, rail)
        vertices = ifcopenshell.util.shape.get_vertices(shape.geometry)
        minimum, maximum = np.asarray(bounds, dtype=float).reshape((2, 3))
        np.testing.assert_allclose(vertices.min(axis=0), minimum, atol=1e-8)
        np.testing.assert_allclose(vertices.max(axis=0), maximum, atol=1e-8)


def validate(path):
    model = ifcopenshell.open(str(path))
    assert model.schema == "IFC4"
    logger = ifcopenshell.validate.json_logger()
    ifcopenshell.validate.validate(model, logger, express_rules=True)
    assert not logger.statements, json.dumps(logger.statements, default=str, indent=2)
    with path.with_suffix(".tsv").open(encoding="utf-8", newline="") as stream:
        expected = {r[0]: r for r in csv.reader(stream, delimiter="\t")}
    specs = next(iter(expected.values()))[48]
    property_relations = model.by_type("IfcRelDefinesByProperties")
    parameter_relations = [rel for rel in property_relations
                           if rel.RelatingPropertyDefinition.Name == "OpenStructure_LengthParameters"]
    if specs:
        expected_parameters = {row[0]: row[1:] for row in (record.split(",", 5) for record in specs.split("|"))}
        relation, = parameter_relations
        assert relation.RelatedObjects == tuple(model.by_type("IfcProject"))
        parameters = relation.RelatingPropertyDefinition
        assert parameters.is_a("IfcPropertySet") and parameters.Name == "OpenStructure_LengthParameters"
        assert len(parameters.HasProperties) == len(expected_parameters)
        for prop in parameters.HasProperties:
            assert prop.is_a("IfcPropertySingleValue") and prop.Unit is None
            name, unit, value, fallback, formula = expected_parameters[metadata_id(prop.Description)]
            assert prop.Name == name
            measure = "IfcLengthMeasure" if unit == "Metres" else "IfcReal"
            assert prop.NominalValue.is_a(measure) and prop.NominalValue.wrappedValue == float(value)
            literal, marker, source = prop.Description.split(";literal=")[1].partition(";formula=")
            assert float(literal) == float(fallback)
            assert bool(marker) == bool(formula) and source == formula
    else:
        assert not parameter_relations
    phase_source = next(iter(expected.values()))[52]
    phases = {row[0]: row[1:] for row in (part.split(",") for part in phase_source.split("|"))}
    phases_relation, = [rel for rel in property_relations if rel.RelatingPropertyDefinition.Name == "OpenStructure_Phases"]
    assert phases_relation.RelatedObjects == tuple(model.by_type("IfcProject"))
    assert len(phases_relation.RelatingPropertyDefinition.HasProperties) == len(phases)
    for prop in phases_relation.RelatingPropertyDefinition.HasProperties:
        name, order = phases[metadata_id(prop.Description)]
        assert prop.Name == name and prop.Unit is None
        assert prop.NominalValue.is_a("IfcInteger") and prop.NominalValue.wrappedValue == int(order)
    lifecycles = {}
    for rel in property_relations:
        if rel.RelatingPropertyDefinition.Name != "OpenStructure_ElementLifecycle":
            continue
        owner, = rel.RelatedObjects
        assert owner.is_a() in ("IfcWall", "IfcDoor", "IfcWindow", "IfcSlab", "IfcColumn", "IfcStairFlight", "IfcRampFlight", "IfcRailing")
        assert native_id(owner) not in lifecycles
        properties = {}
        for prop in rel.RelatingPropertyDefinition.HasProperties:
            phase = metadata_id(prop.Description)
            assert prop.Unit is None and prop.NominalValue.is_a("IfcLabel")
            assert prop.NominalValue.wrappedValue == phases[phase][0]
            properties[prop.Name] = phase
        assert set(properties) in ({"CreatedPhase"}, {"CreatedPhase", "DemolishedPhase"})
        lifecycles[native_id(owner)] = properties["CreatedPhase"] + "," + properties.get("DemolishedPhase", "")
    expected_lifecycles = {
        owner: state for row in expected.values() for owner, state in [(row[2], row[53]), (row[0], row[54])] if state
    }
    floor_spec = next(iter(expected.values()))[55]
    floors = {row[0]: row[1:] for row in (item.split(";") for item in floor_spec.split("|"))} if floor_spec else {}
    expected_lifecycles.update({identifier: floor[8] for identifier, floor in floors.items() if floor[8]})
    column_spec = next(iter(expected.values()))[56]
    columns = {row[0]: row[1:] for row in (item.split(";") for item in column_spec.split("|"))} if column_spec else {}
    expected_lifecycles.update({identifier: column[11] for identifier, column in columns.items() if column[11]})
    flight_spec = next(iter(expected.values()))[57]
    flights = {row[0]: row[1:] for row in (item.split(";") for item in flight_spec.split("|"))} if flight_spec else {}
    expected_lifecycles.update({identifier: flight[15] for identifier, flight in flights.items() if flight[15]})
    railing_spec, type_spec = next(iter(expected.values()))[58:60]
    railings = {row[0]: row[1:] for row in (item.split(";") for item in railing_spec.split("|"))} if railing_spec else {}
    railing_types = {row[0]: row[1:] for row in (item.split(";") for item in type_spec.split("|"))} if type_spec else {}
    expected_lifecycles.update({identifier: railing[13] for identifier, railing in railings.items() if railing[13]})
    assert lifecycles == expected_lifecycles
    fillings = model.by_type("IfcDoor") + model.by_type("IfcWindow")
    assert {native_id(e) for e in fillings} == set(expected)
    assert len(model.by_type("IfcOpeningElement")) == len(fillings) == 4
    assert len(model.by_type("IfcRelVoidsElement")) == 4
    assert len(model.by_type("IfcRelFillsElement")) == 4
    types = model.by_type("IfcDoorType") + model.by_type("IfcWindowType")
    source = next(iter(expected.values()))
    grid_segments = check_grids(model, source[51])
    unplaced_id = source[50]
    assert {native_id(ty) for ty in types} == {r[10] for r in expected.values() if r[10]} | (
        {unplaced_id} if unplaced_id else set()
    )
    if unplaced_id:
        unplaced, = [ty for ty in types if native_id(ty) == unplaced_id]
        assert unplaced.Name == "Unplaced choice 窓"
        assert not unplaced.Types and not unplaced.RepresentationMaps
        assert unplaced.Description.endswith(";unplaced=1")
        if unplaced.is_a("IfcDoorType"):
            if source[44] == "true":
                assert unplaced.OperationType == "USERDEFINED"
            elif source[19]:
                panels = {panel.PanelPosition: panel.PanelWidth for panel in unplaced.HasPropertySets}
                active = float(source[19])
                assert unplaced.OperationType == "DOUBLE_DOOR_SINGLE_SWING"
                assert panels == {"LEFT": active, "RIGHT": 1. - active}
            else:
                assert unplaced.OperationType == "NOTDEFINED"
                assert not unplaced.HasPropertySets
        else:
            assert unplaced.is_a("IfcWindowType")
            placed_id = source[10]
            placed, = [ty for ty in types if native_id(ty) == placed_id]
            assert unplaced.PartitioningType == placed.PartitioningType
    settings = ifcopenshell.geom.settings()
    settings.set(settings.USE_WORLD_COORDS, True)
    check_slabs(model, floors, settings)
    check_columns(model, columns, settings)
    check_flights(model, flights, settings)
    check_railings(model, railings, railing_types, settings)

    def aperture_point(filling, anchor="Center"):
        void = filling.FillsVoids[0].RelatingOpeningElement
        wall = void.VoidsElements[0].RelatingBuildingElement
        axis = matrix(wall)[:2, 0]
        fraction = {"Start": 0., "Center": 0.5, "End": 1.}[anchor]
        return wall, axis, matrix(void)[:2, 3] + axis * (filling.OverallWidth * fraction)

    cut_volume = {}
    walls_by_source = {}
    for fill in fillings:
        r = expected[native_id(fill)]
        offset, sill, width, height = map(float, r[4:8])
        sx, sy, ex, ey, elevation = map(float, r[12:17])
        direction = np.array([ex - sx, ey - sy, 0.]) / math.hypot(ex - sx, ey - sy)
        normal = np.array([-direction[1], direction[0], 0.])
        assert fill.Name == r[1] and fill.is_a() == "Ifc" + r[3]
        assert fill.Tag == (r[17] or None)
        description, pose_marker, pose = fill.Description.partition(";pose=")
        assert pose == r[30] and bool(pose_marker) == bool(r[30])
        description, clearance_marker, clearance = description.partition(";clearance=")
        assert clearance == r[49] and bool(clearance_marker) == bool(r[49])
        if clearance.startswith("Gaps:"):
            # Check each measured interval in station order against the source
            # geometry, independently of the member order in the IFC stream.
            group = sorted((item for item in expected.values()
                            if item[2] == r[2] and item[49].startswith("Gaps:")),
                           key=lambda item: float(item[4]))
            assert clearance == f"Gaps:{group.index(r)}:{len(group)}"
            gaps, station = [], 0.
            for item in group:
                gaps.append(float(item[4]) - station)
                station = float(item[4]) + float(item[6])
            gaps.append(math.hypot(ex - sx, ey - sy) - station)
            assert min(gaps) >= 0.001 and max(gaps) - min(gaps) <= 1e-8
        elif clearance.startswith(("Align:", "Anchor:")):
            if clearance.startswith("Align:"):
                moving = target = "Center"
                reference_id = clearance.split(":")[1]
            else:
                _, moving, target, reference_id = clearance.split(":")
            host, axis, point = aperture_point(fill, moving)
            if target == "Grid":
                start, end = grid_segments[reference_id]
                vector = end - start
                t = (point - start) @ vector / (vector @ vector)
                assert -1e-8 <= t <= 1. + 1e-8
                np.testing.assert_allclose(start + t * vector, point, rtol=0., atol=1e-8)
            else:
                if target in ("Left", "Right", "Axis"):
                    other_host, = [wall for wall in model.by_type("IfcWall") if native_id(wall) == reference_id]
                    transform = matrix(other_host)
                    solid = other_host.Representation.Representations[0].Items[0]
                    expected_offset = {"Left": 0.5, "Right": -0.5, "Axis": 0.}[target] * solid.SweptArea.YDim
                    assert abs((point - transform[:2, 3]) @ transform[:2, 1] - expected_offset) <= 1e-8
                else:
                    reference, = [item for item in fillings if native_id(item) == reference_id]
                    other_host, other_axis, other_point = aperture_point(reference, target)
                    assert abs(abs(axis @ other_axis) - 1.) <= 1e-8
                    assert abs((point - other_point) @ axis) <= 1e-8
                assert host != other_host
                storeys = [wall.ContainedInStructure[0].RelatingStructure
                           for wall in (host, other_host)]
                buildings = []
                for storey in storeys:
                    assert storey.is_a("IfcBuildingStorey")
                    parent, = storey.Decomposes
                    assert parent.RelatingObject.is_a("IfcBuilding")
                    buildings.append(parent.RelatingObject)
                assert buildings[0] == buildings[1]
                # Each exported wall has fillings in this fixture. Check the
                # intended elevations independently of the horizontal projection.
                for wall, storey in zip((host, other_host), storeys):
                    elevations = {float(item[16]) for item in expected.values()
                                  if item[2] == native_id(wall)}
                    z, = elevations
                    assert math.isclose(storey.Elevation, z, rel_tol=0., abs_tol=1e-8)
        elif clearance:
            lock_end, distance = clearance.split(":")
            assert lock_end in ("Start", "End", "Equal")
            end_gap = math.hypot(ex - sx, ey - sy) - width - offset
            if lock_end == "Equal":
                assert distance == "0.0"
                assert math.isclose(offset, end_gap, rel_tol=0, abs_tol=1e-8)
            else:
                expected_distance = offset if lock_end == "Start" else end_gap
                assert math.isclose(float(distance), expected_distance, abs_tol=1e-8)
        description, pane_marker, pane = description.partition(";pane=")
        assert pane == r[42] and bool(pane_marker) == bool(r[42])
        description, lite_marker, lite_pin = description.partition(";lite=")
        assert lite_pin == r[45] and bool(lite_marker) == bool(r[45])
        with_sidelight = r[44] == "true"
        description, hinge_marker, hinge = description.partition(";hinge=")
        if with_sidelight and r[3] == "Door":
            assert hinge_marker and hinge == r[8]
        else:
            assert not hinge_marker
        body, = fill.Representation.Representations
        assert body.RepresentationIdentifier == "Body"
        assert body.RepresentationType == "Tessellation"
        assert len(body.Items) == int(r[22])
        expected_colors = r[31].split(",")
        assert len(expected_colors) == len(body.Items)
        expected_transverse = [list(map(float, bounds.split(","))) for bounds in r[43].split("|")]
        assert len(expected_transverse) == len(body.Items)
        fill_matrix = matrix(fill)
        for item, expected_color, expected_y in zip(body.Items, expected_colors, expected_transverse):
            assert item.is_a("IfcTriangulatedFaceSet") and item.Closed
            points = item.Coordinates.CoordList
            edges = Counter()
            for a, b, c in item.CoordIndex:
                assert len({a, b, c}) == 3 and 1 <= min(a, b, c) <= max(a, b, c) <= len(points)
                edges.update(((a, b), (b, c), (c, a)))
            assert all(count == edges[b, a] == 1 for (a, b), count in edges.items())
            check_color(item, expected_color)
            world = np.asarray(points) @ fill_matrix[:3, :3].T + fill_matrix[:3, 3]
            y = (world - [sx, sy, elevation]) @ normal
            np.testing.assert_allclose([y.min(), y.max()], expected_y, atol=1e-8)
        filling_shape = ifcopenshell.geom.create_shape(settings, fill)
        filling_volume = ifcopenshell.util.shape.get_volume(filling_shape.geometry)
        assert math.isclose(filling_volume, float(r[23]), abs_tol=1e-8)
        filling_points = ifcopenshell.util.shape.get_vertices(filling_shape.geometry)
        np.testing.assert_allclose(filling_points.min(axis=0), list(map(float, r[24:27])), atol=1e-8)
        np.testing.assert_allclose(filling_points.max(axis=0), list(map(float, r[27:30])), atol=1e-8)
        assert math.isclose(fill.OverallWidth, width) and math.isclose(fill.OverallHeight, height)
        assert len(fill.FillsVoids) == len(fill.ContainedInStructure) == 1
        void = fill.FillsVoids[0].RelatingOpeningElement
        assert void.Tag is None
        assert len(void.VoidsElements) == 1 and not void.ContainedInStructure
        host = void.VoidsElements[0].RelatingBuildingElement
        assert native_id(host) == r[2]
        walls_by_source[host.id()] = r
        void_solid, = void.Representation.Representations[0].Items
        assert not void_solid.StyledByItem
        materials = [rel for rel in host.HasAssociations if rel.is_a("IfcRelAssociatesMaterial")]
        wall_material = None
        thickness = float(r[36])
        if r[37]:
            assigned, = host.IsTypedBy
            wall_type = assigned.RelatingType
            assert wall_type.is_a("IfcWallType") and native_id(wall_type) == r[37]
            relationship, = wall_type.HasAssociations
            layers = relationship.RelatingMaterial
            assert layers.is_a("IfcMaterialLayerSet")
            relation, = materials
            usage = relation.RelatingMaterial
            assert usage.is_a("IfcMaterialLayerSetUsage") and usage.ForLayerSet == layers
            flipped = r[38] == "true"
            assert usage.LayerSetDirection == "AXIS2"
            assert usage.DirectionSense == ("NEGATIVE" if flipped else "POSITIVE")
            assert math.isclose(usage.OffsetFromReferenceLine, thickness / 2. if flipped else -thickness / 2.)
            axis, = [rep for rep in host.Representation.Representations if rep.RepresentationIdentifier == "Axis"]
            assert axis.RepresentationType == "Curve2D"
            line, = axis.Items
            assert line.is_a("IfcPolyline")
            np.testing.assert_allclose([point.Coordinates for point in line.Points], [(0., 0.), (5., 0.)], atol=1e-8)
            expected_layers = [record.split(",") for record in r[39].split("|")]
            assert len(layers.MaterialLayers) == len(expected_layers)
            for layer, (layer_id, name, layer_thickness, function, material_id) in zip(layers.MaterialLayers, expected_layers):
                assert metadata_id(layer.Description) == layer_id
                assert layer.Name == name and layer.Category == function
                assert layer.LayerThickness == float(layer_thickness)
                assert (metadata_id(layer.Material.Description) if layer.Material else "") == material_id
            assert math.isclose(layers.TotalThickness, thickness)
        elif r[35]:
            relation, = materials
            assert relation.RelatedObjects == (host,)
            wall_material = relation.RelatingMaterial
            assert wall_material.is_a("IfcMaterial")
            assert metadata_id(wall_material.Description) == r[35]
            assert wall_material.Description.endswith(";rgb=" + r[34])
        else:
            assert not materials
        assert fill.ContainedInStructure[0].RelatingStructure == host.ContainedInStructure[0].RelatingStructure
        assert void.ObjectPlacement.PlacementRelTo == host.ObjectPlacement
        assert fill.ObjectPlacement.PlacementRelTo == void.ObjectPlacement
        expected_origin = np.array([sx, sy, elevation + sill]) + offset * direction
        np.testing.assert_allclose(matrix(void)[:3, 3], expected_origin, atol=1e-8)
        np.testing.assert_allclose(matrix(host)[:3, 0], direction, atol=1e-8)
        profile = void_solid.SweptArea
        if r[40]:
            coordinates = np.array([list(map(float, point.split(","))) for point in r[40].split("|")])
            assert profile.is_a("IfcArbitraryClosedProfileDef")
            line = profile.OuterCurve
            assert line.is_a("IfcPolyline") and line.Points[0] == line.Points[-1]
            np.testing.assert_allclose([point.Coordinates for point in line.Points[:-1]],
                                       coordinates * [width, height], atol=1e-8)
        else:
            assert profile.is_a("IfcRectangleProfileDef")
            coordinates = np.array([(0., 0.), (1., 0.), (1., 1.), (0., 1.)])
        x, z = (coordinates * [width, height]).T
        area = abs(np.dot(x, np.roll(z, -1)) - np.dot(z, np.roll(x, -1))) / 2.
        void_volume = area * thickness
        shape = ifcopenshell.geom.create_shape(settings, void)
        assert math.isclose(ifcopenshell.util.shape.get_volume(shape.geometry), void_volume, abs_tol=1e-8)
        # Transform independently tessellated world vertices back into the host
        # frame: exact first jamb, sill, width, height, and full centered depth.
        points = ifcopenshell.util.shape.get_vertices(shape.geometry)
        host_points = (np.linalg.inv(matrix(host)) @ np.column_stack((points, np.ones(len(points)))).T).T[:, :3]
        np.testing.assert_allclose(host_points.min(axis=0), [offset + min(x), -thickness / 2., sill + min(z)], atol=1e-8)
        np.testing.assert_allclose(host_points.max(axis=0), [offset + max(x), thickness / 2., sill + max(z)], atol=1e-8)
        if r[10]:
            assert len(fill.IsTypedBy) == 1
            ty = fill.IsTypedBy[0].RelatingType
            assert ty.Tag is None
            assert native_id(ty) == r[10] and ty.Name == r[11]
            assert len(ty.Types) == 1 and len(ty.Types[0].RelatedObjects) == 4
            assert fill.PredefinedType is None
            expected_accessories = [item.split(",") for item in r[47].split("|")] if r[47] else []
            type_description, length_marker, lengths = ty.Description.partition(";lengths=")
            assert bool(length_marker) == bool(specs)
            if specs:
                fallback_width, _, fallback_sill, width_id, _, sill_id = lengths.split(",")
                assert float(fallback_width) == 0. and float(fallback_sill) == 0.45
                assert str(uuid.UUID(ifcopenshell.guid.expand(width_id))) in expected_parameters
                assert str(uuid.UUID(ifcopenshell.guid.expand(sill_id))) in expected_parameters
            type_description, accessory_marker, accessories = type_description.partition(";accessories=")
            records = accessories.split("|") if accessory_marker else []
            assert len(records) == len(expected_accessories)
            for i, (record, (part_id, attachment, _)) in enumerate(zip(records, expected_accessories)):
                token, name, attachment_mode, *_ = record.split(",", 7)
                assert str(uuid.UUID(ifcopenshell.guid.expand(token))) == part_id
                assert bytes.fromhex(name).decode("utf-8") == f"Hardware; '| , 部品 {i}"
                assert attachment_mode == attachment
                assert ("~" in record) == (bool(specs) and i == 0)
            type_description, lite_marker, lite = type_description.partition(";sidelight=")
            assert bool(lite_marker) == with_sidelight
            if with_sidelight:
                assert lite.startswith("End,0.25,0.045,")
            _, marker, construction = type_description.partition(";construction=")
            assert construction == r[41] and bool(marker) == bool(r[41])
        else:
            assert not fill.IsTypedBy
            ty = fill
            expected_accessories = []
        expected_roles = {role: color for role, color in zip(("Panel", "Frame", "Lite"), [*r[32:34], r[46]]) if color != "-"}
        expected_roles.update({
            "Accessory:" + ifcopenshell.guid.compress(uuid.UUID(part_id).hex): color
            for part_id, _, color in expected_accessories if color != "-"
        })
        associations = [rel for rel in ty.HasAssociations if rel.is_a("IfcRelAssociatesMaterial")]
        if expected_roles:
            relationship, = associations
            assert relationship.RelatedObjects == (ty,)
            material_set = relationship.RelatingMaterial
            assert material_set.is_a("IfcMaterialConstituentSet")
            actual_roles = {}
            for constituent in material_set.MaterialConstituents:
                assert constituent.Material.is_a("IfcMaterial")
                actual_roles[constituent.Name] = constituent.Material.Description.split(";rgb=")[1]
                if constituent.Name == "Panel" and wall_material is not None:
                    assert constituent.Material == wall_material
            assert actual_roles == expected_roles
        else:
            assert not associations
        if with_sidelight:
            assert not ty.HasPropertySets
            if r[3] == "Door":
                assert ty.OperationType == "USERDEFINED"
                assert ty.UserDefinedOperationType == "OpenStructure.Sidelight"
                expected_normal = normal * (1. if r[9] == "Left" else -1.)
            else:
                assert ty.PartitioningType == "USERDEFINED"
                assert ty.UserDefinedPartitioningType == "OpenStructure.Sidelight"
                expected_normal = normal
            np.testing.assert_allclose(matrix(fill)[:3, 1], expected_normal, atol=1e-8)
        elif r[3] == "Door":
            # buildingSMART: hinge at local x=0 for SINGLE_SWING_LEFT,
            # local x=width for RIGHT; swing always toward filling local +Y.
            operation = ty.OperationType
            if r[19]:
                assert operation == "DOUBLE_DOOR_SINGLE_SWING"
                active_fraction = float(r[19])
                active_left = (r[8] == "Start") == (r[9] == "Left")
                active = "LEFT" if active_left else "RIGHT"
                inactive = "RIGHT" if active_left else "LEFT"
                panels = ty.HasPropertySets
                assert len(panels) == 2
                assert all(panel.is_a("IfcDoorPanelProperties") for panel in panels)
                assert all(panel.PanelOperation == "SWINGING" for panel in panels)
                widths = {panel.PanelPosition: panel.PanelWidth for panel in panels}
                assert widths == {active: active_fraction, inactive: 1. - active_fraction}
                assert description.endswith(";active=" + active.lower())
                local_hinge = 0. if active_left else width
            else:
                assert operation in ("SINGLE_SWING_LEFT", "SINGLE_SWING_RIGHT")
                local_hinge = 0. if operation == "SINGLE_SWING_LEFT" else width
            actual_hinge = (matrix(fill) @ [local_hinge, 0., 0., 1.])[:3]
            expected_hinge = expected_origin + (0. if r[8] == "Start" else width) * direction
            np.testing.assert_allclose(actual_hinge, expected_hinge, atol=1e-8)
            np.testing.assert_allclose(matrix(fill)[:3, 1], normal * (1. if r[9] == "Left" else -1.), atol=1e-8)
        else:
            expected_partition, expected_panels = {
                "Fixed": ("SINGLE_PANEL", set()),
                "Casement": ("SINGLE_PANEL", {("SIDEHUNGLEFTHAND", "NOTDEFINED")}),
                "Sliding": ("DOUBLE_PANEL_VERTICAL", {
                    ("SLIDINGHORIZONTAL", "LEFT"), ("FIXEDCASEMENT", "RIGHT"),
                }),
                "PairedCasement": ("DOUBLE_PANEL_VERTICAL", {
                    ("SIDEHUNGLEFTHAND", "LEFT"), ("SIDEHUNGRIGHTHAND", "RIGHT"),
                }),
            }[r[18]]
            assert ty.PartitioningType == expected_partition
            properties = (ty.HasPropertySets or ()) if r[10] else ()
            panels = [p for p in properties if p.is_a("IfcWindowPanelProperties")]
            assert {(panel.OperationType, panel.PanelPosition) for panel in panels} == expected_panels
            assert len(panels) == len(expected_panels)
            if r[18] == "PairedCasement":
                linings = [p for p in properties if p.is_a("IfcWindowLiningProperties")]
                assert len(linings) == len(properties) - len(panels) == 1
                lining = linings[0]
                fraction, mullion = map(float, r[20:22])
                frame_width = float(r[41].split(",")[1]) if r[41] else 0.
                assert lining.MullionThickness == mullion
                assert math.isclose(lining.FirstMullionOffset * width,
                                    frame_width + (width - 2. * frame_width - mullion) * fraction + mullion / 2.,
                                    abs_tol=1e-10)
                assert float(lining.Description.split("start_fraction=")[1]) == fraction
                np.testing.assert_allclose(matrix(fill)[:3, 1], normal, atol=1e-8)
            else:
                assert len(properties) == len(panels)
        cut_volume[host.id()] = cut_volume.get(host.id(), 0.) + void_volume
    for wall in model.by_type("IfcWall"):
        solid = wall.Representation.Representations[0].Items[0]
        source = walls_by_source[wall.id()]
        thickness = float(source[36])
        check_color(solid, source[34])
        np.testing.assert_allclose([solid.SweptArea.XDim, solid.SweptArea.YDim, solid.Depth], [5., thickness, 3.5], atol=1e-8)
        shape = ifcopenshell.geom.create_shape(settings, wall)
        volume = ifcopenshell.util.shape.get_volume(shape.geometry)
        assert math.isclose(volume, 5. * thickness * 3.5 - cut_volume[wall.id()], abs_tol=1e-8), volume


if __name__ == "__main__":
    assert len(sys.argv) > 1, "supply fixtures produced by the Rust integration test"
    for argument in sys.argv[1:]:
        validate(Path(argument))
    print(json.dumps({"validator": ifcopenshell.version, "schema": "IFC4", "schema_errors": 0,
                      "fixtures": len(sys.argv) - 1, "openings": 4 * (len(sys.argv) - 1),
                      "checks": "identity, grids, slabs, columns, stair and ramp flights, stair railings and members, phases and lifecycles, marks, unplaced types, clearance locks, opening centers and jambs aligned to openings, grids, wall axes and faces, frames, panes, sidelights, accessories, Length properties and formulas, mullions, poses, materials and RGB, compound layers and flips, shaped voids, OCC solid bounds and volumes"}))
