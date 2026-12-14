//! Place a chain's measurement text in screen space. The same ordered
//! rectangles drive desktop paint and picking. Paper graphics stay separate.
use super::*;

type Bounds = [Point2; 2];

fn overlap(a: Bounds, b: Bounds) -> bool {
    a[0].x < b[1].x + 2. && b[0].x < a[1].x + 2. && a[0].y < b[1].y + 2. && b[0].y < a[1].y + 2.
}

impl PlanDimensionItem {
    /// One entry per span, in graphics order. Never resurrect a label
    /// suppressed by the existing crop or change its measured text.
    pub fn screen_labels(
        &self,
        context: PlanContext,
        camera: PlanCamera,
        viewport: [f64; 2],
    ) -> Result<Vec<Option<Bounds>>> {
        self.screen_labels_in(context, camera, viewport, Default::default())
    }
    pub fn screen_labels_in(
        &self,
        context: PlanContext,
        camera: PlanCamera,
        viewport: [f64; 2],
        units: LengthDisplay,
    ) -> Result<Vec<Option<Bounds>>> {
        let mut labels = self
            .graphics()
            .map(|d| d.label_bounds_in(context, camera, viewport, units))
            .collect::<Result<Vec<_>>>()?;
        if context.annotation_crop.is_some()
            || self.spans.is_empty()
            || self.spans.len() > 126
            || !self.spans.iter().all(|d| d.shared_start_witness)
        {
            return Ok(labels);
        }
        // Reserve the middle first to keep a centered door measurement
        // clear of the usual elevation marker beyond the dimension line.
        // Work symmetrically toward the outer ends of the chain.
        let middle = (labels.len() - 1) / 2;
        let mut order = (0..labels.len()).collect::<Vec<_>>();
        order.sort_by_key(|i| i.abs_diff(middle));
        let mut occupied = Vec::new();
        for index in order {
            let span = if index == 0 {
                self
            } else {
                &self.spans[index - 1]
            };
            let entry = &mut labels[index];
            let Some(original) = *entry else { continue };
            if span.value_m.is_none() {
                continue;
            }
            let Some((a, b)) = crop_dimension_segment(context, span.line_start, span.line_end)?
            else {
                continue;
            };
            let length = a.distance(b);
            if length <= 1e-9 {
                continue;
            }
            let (dx, dy) = ((b.x - a.x) / length, (a.y - b.y) / length);
            let w = original[1].x - original[0].x;
            let h = original[1].y - original[0].y;
            let center =
                camera.project(Point2::new((a.x + b.x) / 2., (a.y + b.y) / 2.), viewport)?;
            let mut nx = dy;
            let mut ny = -dx;
            let short = index != middle
                && length * camera.pixels_per_metre < dx.abs() * w + dy.abs() * h + 4.;
            let outside = nx * (span.line_start.x - span.witness_start.x)
                - ny * (span.line_start.y - span.witness_start.y);
            if (short && outside < 0.) || (!short && (ny > 0. || (ny == 0. && nx < 0.))) {
                nx = -nx;
                ny = -ny;
            }
            // Try both sides before moving farther from the line. Fractional
            // labels can need more than two rows on a dense chain.
            let extent = nx.abs() * w + ny.abs() * h;
            for (row, direction) in (0..4).flat_map(|row| [(row, 1.), (row, -1.)]) {
                let gap = extent / 2. + 9. + f64::from(row) * (extent + 3.);
                let x = center.x + nx * gap * direction;
                let y = center.y + ny * gap * direction;
                let candidate = [
                    Point2::new(x - w / 2., y - h / 2.),
                    Point2::new(x + w / 2., y + h / 2.),
                ];
                if candidate[0].x < 0.
                    || candidate[0].y < 0.
                    || candidate[1].x > viewport[0]
                    || candidate[1].y > viewport[1]
                    || occupied.iter().any(|&p| overlap(p, candidate))
                {
                    continue;
                }
                if let Some(crop) = context.crop
                    && (!point_in_crop(crop, camera.unproject(candidate[0], viewport)?)
                        || !point_in_crop(crop, camera.unproject(candidate[1], viewport)?))
                {
                    continue;
                }
                *entry = Some(candidate);
                break;
            }
            occupied.push(entry.unwrap_or(original));
        }
        Ok(labels)
    }
}
