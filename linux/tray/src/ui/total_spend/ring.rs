use std::f64::consts::{FRAC_PI_2, TAU};

use gtk4::prelude::*;

use super::palette::provider_color;

const MINIMUM_SLICE_SHARE: f64 = 0.025;
const INNER_RADIUS_RATIO: f64 = 0.618;
const GAP_WIDTH: f64 = 1.6;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct RingArc {
    pub(super) provider_id: String,
    pub(super) start_fraction: f64,
    pub(super) end_fraction: f64,
}

pub(super) fn compute_ring_arcs(ranked_amounts: &[(String, f64)], total: f64) -> Vec<RingArc> {
    if !total.is_finite() || total <= 0.0 {
        return Vec::new();
    }

    let visible = ranked_amounts
        .iter()
        .filter(|(_, amount)| amount.is_finite() && *amount > 0.0)
        .map(|(provider_id, amount)| (provider_id, (amount / total).max(MINIMUM_SLICE_SHARE)))
        .collect::<Vec<_>>();
    let normalized_total = visible.iter().map(|(_, share)| share).sum::<f64>();
    if normalized_total <= 0.0 {
        return Vec::new();
    }

    let mut cursor = 0.0;
    visible
        .into_iter()
        .map(|(provider_id, share)| {
            let start_fraction = cursor;
            cursor += share / normalized_total;
            RingArc {
                provider_id: provider_id.clone(),
                start_fraction,
                end_fraction: cursor,
            }
        })
        .collect()
}

pub(super) fn build_donut(arcs: &[RingArc]) -> gtk4::DrawingArea {
    let drawing = gtk4::DrawingArea::new();
    drawing.set_content_width(124);
    drawing.set_content_height(124);
    drawing.set_size_request(124, 124);
    let arcs = arcs.to_vec();
    drawing.set_draw_func(move |_, context, width, height| {
        if let Err(error) = draw_donut(context, width, height, &arcs) {
            eprintln!("Could not draw Total Spend donut: {error}");
        }
    });
    drawing
}

fn draw_donut(
    context: &gtk4::cairo::Context,
    width: i32,
    height: i32,
    arcs: &[RingArc],
) -> Result<(), gtk4::cairo::Error> {
    let diameter = f64::from(width.min(height).max(0));
    let outer_radius = (diameter / 2.0 - 2.0).max(0.0);
    if outer_radius <= 0.0 {
        return Ok(());
    }

    let inner_radius = outer_radius * INNER_RADIUS_RATIO;
    let center_x = f64::from(width) / 2.0;
    let center_y = f64::from(height) / 2.0;
    let half_gap = if arcs.len() > 1 {
        GAP_WIDTH / outer_radius / 2.0
    } else {
        0.0
    };

    for arc in arcs {
        let start_angle = -FRAC_PI_2 + arc.start_fraction * TAU + half_gap;
        let end_angle = -FRAC_PI_2 + arc.end_fraction * TAU - half_gap;
        if end_angle <= start_angle {
            continue;
        }

        let color = provider_color(&arc.provider_id);
        context.set_source_rgba(
            f64::from(color.red()),
            f64::from(color.green()),
            f64::from(color.blue()),
            f64::from(color.alpha()),
        );
        context.new_sub_path();
        context.arc(center_x, center_y, outer_radius, start_angle, end_angle);
        context.arc_negative(center_x, center_y, inner_radius, end_angle, start_angle);
        context.close_path();
        context.fill()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{compute_ring_arcs, GAP_WIDTH};

    fn width(arc: &super::RingArc) -> f64 {
        arc.end_fraction - arc.start_fraction
    }

    #[test]
    fn single_provider_fills_the_ring() {
        let arcs = compute_ring_arcs(&[("claude".to_owned(), 25.0)], 25.0);
        assert_eq!(arcs.len(), 1);
        assert!((arcs[0].start_fraction - 0.0).abs() < f64::EPSILON);
        assert!((arcs[0].end_fraction - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn equal_providers_split_the_ring_and_leave_a_drawn_gap() {
        let arcs = compute_ring_arcs(
            &[("claude".to_owned(), 50.0), ("codex".to_owned(), 50.0)],
            100.0,
        );
        assert!((width(&arcs[0]) - 0.5).abs() < f64::EPSILON);
        assert!((width(&arcs[1]) - 0.5).abs() < f64::EPSILON);

        let visible_share = width(&arcs[0]) - GAP_WIDTH / 62.0 / std::f64::consts::TAU;
        assert!(visible_share < 0.5);
    }

    #[test]
    fn tiny_provider_is_floored_and_normalized_ring_still_closes() {
        let arcs = compute_ring_arcs(
            &[("claude".to_owned(), 99.9), ("codex".to_owned(), 0.1)],
            100.0,
        );
        assert!(width(&arcs[1]) >= 0.025 / 1.025);
        assert!((arcs.last().map_or(0.0, |arc| arc.end_fraction) - 1.0).abs() < 1e-12);
        assert!((arcs.iter().map(width).sum::<f64>() - 1.0).abs() < 1e-12);
    }
}
