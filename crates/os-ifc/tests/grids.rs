use os_core::Point2;
use os_ifc::{IfcAdapter, WallIfc};
use os_model::{Grid, GridParams, Model};

#[test]
fn single_grid_uses_a_fallback_annotation_and_round_trips() {
    let mut model = Model::new("Grid exchange");
    model.views.clear();
    let grid = Grid::new(
        "core.grid",
        GridParams {
            name: "A".into(),
            building: *model.buildings.keys().next().unwrap(),
            start: Point2::new(0.0, 0.0),
            end: Point2::new(10.0, 0.0),
        },
    );
    model.grids.insert(grid.id(), grid);
    let before = model.clone();
    assert!(WallIfc.export(&model).is_err());
    let exchange = WallIfc.export_report(&model).unwrap();
    assert!(
        exchange
            .warnings
            .iter()
            .any(|warning| warning.contains("OpenStructure.GridDatum"))
    );
    assert_eq!(model, before);
    let imported = WallIfc.import_report(&exchange.value).unwrap();
    assert_eq!(imported.value.grids, model.grids);
}
