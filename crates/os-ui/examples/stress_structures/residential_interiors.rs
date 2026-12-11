use super::*;
use early_studies::{apply_assembly, material};
use fittings::Fittings;
use os_core::Error;

fn kitchen_light(a: &mut Assembly, model: &Model, level: Id) -> Result<()> {
    let bronze = material(model, "Bronze joinery")?;
    let glass = material(model, "Clear window glass")?;
    let stone = material(model, "Limewashed masonry")?;
    let roof = model
        .roofs
        .values()
        .find(|r| r.parameters.name == "Garden house roof")
        .ok_or_else(|| Error::Invalid("Missing garden house roof".into()))?;
    let well = rectangle(11.73, 2.18, 12.95, 4.24);
    let outer = rectangle(11.62, 2.07, 13.06, 4.35);
    let mut updated = roof.parameters.clone();
    updated.holes.push(well.clone());
    a.commands.push(Command::UpdateRoof {
        id: roof.id(),
        parameters: updated,
    });
    // The high end faces the court entrance. The two panes fall north over the island.
    let plane = RoofPlane {
        level,
        origin: p(12.34, 2.07),
        elevation: 3.35,
        gradient: p(0.0, -0.06),
    };
    plane.polygon(
        a,
        "Kitchen light / limewashed curb",
        stone,
        outer.clone(),
        vec![well.clone()],
        (-0.035, 0.36),
    );
    plane.polygon(
        a,
        "Kitchen light / bronze perimeter",
        bronze,
        outer,
        vec![well],
        (0.0, 0.035),
    );
    for (name, y0, y1, mat) in [
        ("south pane", 2.18, 3.182, glass),
        ("glazing bar", 3.182, 3.238, bronze),
        ("north pane", 3.238, 4.24, glass),
    ] {
        plane.panel(
            a,
            &format!("Kitchen light / {name}"),
            mat,
            [11.73, y0, 12.95, y1],
            vec![],
            (0.0, if mat == glass { 0.038 } else { 0.085 }),
        );
    }
    Ok(())
}

fn landing_library(a: &mut Assembly, model: &Model, level: Id) -> Result<()> {
    let oak = material(model, "White oak")?;
    let linen = material(model, "Woven linen")?;
    let host = model
        .walls
        .values()
        .find(|w| w.parameters.name == "Upper west flank")
        .ok_or_else(|| Error::Invalid("Missing upper west wall".into()))?
        .id();
    let sash = model
        .opening_types
        .values()
        .find(|t| t.parameters.name == "Bedroom casement")
        .ok_or_else(|| Error::Invalid("Missing paired casement type".into()))?
        .id();
    a.opening("Library casement", host, 8.08, sash, OpeningState::Default);
    let mut j = Fittings {
        a,
        level,
        bay: "Landing library",
    };
    j.members(
        "seat deck",
        oak,
        [0.64, 2.43, 0.055],
        &[[0.45, 8.84, 0.335]],
    );
    j.members(
        "linen pad",
        linen,
        [0.59, 2.37, 0.065],
        &[[0.46, 8.84, 0.39]],
    );
    j.members(
        "seat divider",
        oak,
        [0.60, 0.045, 0.335],
        &[[0.44, 7.66, 0.0], [0.44, 8.84, 0.0], [0.44, 10.02, 0.0]],
    );
    // Open shelves run along the rear partition, clear of the window and the stair landing.
    j.members(
        "bookcase end",
        oak,
        [0.038, 0.30, 1.55],
        &[[0.805, 10.01, 0.0], [2.165, 10.01, 0.0]],
    );
    j.members(
        "shelf",
        oak,
        [1.322, 0.30, 0.034],
        &[
            [1.485, 10.01, 0.08],
            [1.485, 10.01, 0.435],
            [1.485, 10.01, 0.79],
            [1.485, 10.01, 1.145],
            [1.485, 10.01, 1.516],
        ],
    );
    Ok(())
}

fn breakfast_booth(a: &mut Assembly, model: &Model, level: Id) -> Result<()> {
    let larch = material(model, "Honey larch")?;
    let linen = material(model, "Woven linen")?;
    let original = model
        .casework
        .values()
        .find(|c| c.parameters.name == "Dining / top")
        .ok_or_else(|| Error::Invalid("Missing cabin dining table".into()))?
        .parameters
        .center;
    let mut count = 0;
    for piece in model
        .casework
        .values()
        .filter(|c| c.parameters.name.starts_with("Dining / "))
    {
        let mut moved = piece.parameters.clone();
        let dx = moved.center.x - original.x;
        let dy = moved.center.y - original.y;
        moved.center = if moved.name.starts_with("Dining / stool ") {
            p(10.37 + dx, if dy < 0.0 { 0.40 } else { 1.62 })
        } else {
            p(10.37 + dx, 1.00 + dy)
        };
        a.commands.push(Command::UpdateCasework {
            id: piece.id(),
            parameters: moved,
        });
        count += 1;
    }
    ensure(
        count == 7,
        "Expected a table, two trestles and four dining stools",
    )?;
    let mut j = Fittings {
        a,
        level,
        bay: "Breakfast booth",
    };
    j.members(
        "bench gable",
        larch,
        [0.045, 0.51, 0.46],
        &[[9.52, 0.405, 0.0], [10.37, 0.405, 0.0], [11.22, 0.405, 0.0]],
    );
    j.members("seat", larch, [1.745, 0.51, 0.042], &[[10.37, 0.405, 0.46]]);
    j.members(
        "backrest",
        linen,
        [1.745, 0.065, 0.31],
        &[[10.37, 0.173, 0.502]],
    );
    Ok(())
}

pub(super) fn refine(editor: &mut Editor) -> Result<()> {
    let model = editor.document.model();
    type Builder = fn(&mut Assembly, &Model, Id) -> Result<()>;
    let (name, storey, start, end, bottom, top, build) =
        match model.project.parameters.name.as_str() {
            "Lime Court House" => (
                "Kitchen island rooflight",
                "Ground",
                p(12.34, 1.72),
                p(12.34, 4.68),
                -0.26,
                3.63,
                kitchen_light as Builder,
            ),
            "Lantern Stair House" => (
                "Landing library and casement",
                "Bedroom floor",
                p(-0.38, 8.85),
                p(3.00, 8.85),
                2.76,
                5.65,
                landing_library as Builder,
            ),
            "Reedbank House" => (
                "Breakfast booth and stool bays",
                "Cabin floor",
                p(9.92, -0.24),
                p(9.92, 2.18),
                0.89,
                3.70,
                breakfast_booth as Builder,
            ),
            _ => return Err(Error::Invalid("Expected a residential study".into())),
        };
    if model.views.values().any(|v| v.parameters.name == name) {
        return residential_exteriors::refine(editor);
    }
    let level = model
        .levels
        .values()
        .find(|l| l.parameters.name == storey)
        .ok_or_else(|| Error::Invalid(format!("Missing {storey} level")))?
        .id();
    let mut a = Assembly::default();
    build(&mut a, model, level)?;
    apply_assembly(editor, name, a)?;
    editor.create_section_view(
        name,
        level,
        SectionViewSettings::new(start, end, bottom, top),
    )?;
    residential_exteriors::refine(editor)
}
