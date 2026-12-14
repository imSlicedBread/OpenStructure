//! View-plane lines for coordination. The active plan never inherits the
//! underlay's source IDs, pick regions, annotation or snap candidates.
use super::*;
use crate::sheet::PlanReferenceLine;

impl PlanDrawing {
    pub fn underlay(&self, current: PlanContext) -> Result<&[PlanReferenceLine]> {
        self.items(current)?;
        Ok(&self.underlay)
    }

    /// The worker projects one uncropped band of this same view. Clip the
    /// real edges here, so the crop boundary never creates artificial jambs.
    pub fn with_underlay(mut self, band: Self) -> Result<Self> {
        let c = band.context;
        ensure(
            !self.is_temporary()
                && !band.is_temporary()
                && self.underlay.is_empty()
                && band.underlay.is_empty()
                && !self.is_section_drawing()
                && !band.is_section_drawing()
                && c == PlanContext {
                    range: c.range,
                    crop: None,
                    annotation_crop: None,
                    show_extensions: false,
                    ..self.context
                },
            "Stale or incompatible plan underlay",
        )?;
        ensure(
            band.unavailable(c)?.is_empty(),
            "Unresolved underlay geometry",
        )?;
        let mut add = |a: Point2, b: Point2, role: PlanRole| -> Result<()> {
            if let Some((start, end)) = grids::clip(a, b, self.context.crop)?
                && start.distance(end) > os_geometry::plan::PLAN_TOLERANCE
            {
                ensure(
                    self.underlay.len() < MAX_PLAN_ELEMENTS,
                    "Plan underlay exceeds 10000 visible strokes",
                )?;
                self.underlay.push(PlanReferenceLine {
                    start,
                    end,
                    role,
                    room_separator: false,
                });
            }
            Ok(())
        };
        for item in band
            .items(c)?
            .iter()
            .chain(band.columns(c)?)
            .chain(band.casework(c)?)
        {
            for (a, b) in item.outline() {
                add(a, b, item.footprint.role)?;
            }
        }
        for slab in band.floors(c)?.iter().chain(band.ceilings(c)?) {
            for ring in std::iter::once(&slab.boundary).chain(&slab.holes) {
                for (&a, &b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                    add(a, b, slab.role)?;
                }
            }
        }
        for line in band
            .provider_lines(c)?
            .iter()
            .filter(|line| band.is_native_line(line.entity))
            .chain(band.stairs(c)?.iter().flat_map(|s| s.visible_strokes()))
            .chain(band.ramps(c)?.iter().flat_map(|r| r.visible_strokes()))
        {
            add(line.start, line.end, line.role)?;
        }
        Ok(self)
    }
}
