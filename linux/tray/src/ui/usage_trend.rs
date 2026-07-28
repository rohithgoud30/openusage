use gtk4::prelude::*;

use crate::model::TrendPoint;
use crate::pace::MeterSeverity;

use super::meter::severity_color;

const CHART_HEIGHT: f64 = 28.0;
const MIN_CHART_WIDTH: i32 = 90;
const MAX_CHART_WIDTH: i32 = 150;
const MIN_BAR_WIDTH: f64 = 2.0;
const BAR_GAP: f64 = 1.0;
const ZERO_STUB_HEIGHT: f64 = 2.0;
const NON_ZERO_FLOOR_RATIO: f64 = 0.18;

pub(super) fn scaled_bar_heights(trend: &[TrendPoint], area_height: f64) -> Option<Vec<f64>> {
    if trend.is_empty() || !area_height.is_finite() || area_height <= 0.0 {
        return None;
    }
    let max_value = trend
        .iter()
        .map(|point| point.value)
        .filter(|value| value.is_finite() && *value > 0.0)
        .fold(0.0_f64, f64::max);
    if max_value <= 0.0 {
        return None;
    }

    Some(
        trend
            .iter()
            .map(|point| {
                if point.value.is_finite() && point.value > 0.0 {
                    (area_height * NON_ZERO_FLOOR_RATIO)
                        .max(area_height * point.value / max_value)
                        .clamp(0.0, area_height)
                } else {
                    ZERO_STUB_HEIGHT.min(area_height)
                }
            })
            .collect(),
    )
}

pub(super) fn build_usage_trend_row(trend: &[TrendPoint]) -> gtk4::Box {
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    row.add_css_class("provider-unbounded-row");

    let title = gtk4::Label::new(Some("Usage Trend"));
    title.add_css_class("heading");
    title.set_hexpand(true);
    title.set_halign(gtk4::Align::Start);
    title.set_xalign(0.0);
    row.append(&title);

    if let Some(heights) = scaled_bar_heights(trend, CHART_HEIGHT) {
        row.append(&build_chart(&heights));
    } else {
        let no_data = gtk4::Label::new(Some("— No data"));
        no_data.add_css_class("dim-label");
        no_data.set_halign(gtk4::Align::End);
        no_data.set_xalign(1.0);
        row.append(&no_data);
    }
    row
}

fn build_chart(heights: &[f64]) -> gtk4::DrawingArea {
    let chart = gtk4::DrawingArea::new();
    chart.set_content_width(MAX_CHART_WIDTH);
    chart.set_content_height(CHART_HEIGHT as i32);
    chart.set_size_request(MIN_CHART_WIDTH, CHART_HEIGHT as i32);
    chart.set_halign(gtk4::Align::End);
    let heights = heights.to_vec();
    chart.set_draw_func(move |widget, context, width, height| {
        if let Err(error) = draw_chart(widget, context, width, height, &heights) {
            eprintln!("Could not draw Usage Trend sparkline: {error}");
        }
    });
    chart
}

fn draw_chart(
    widget: &gtk4::DrawingArea,
    context: &gtk4::cairo::Context,
    width: i32,
    height: i32,
    heights: &[f64],
) -> Result<(), gtk4::cairo::Error> {
    if heights.is_empty() || width <= 0 || height <= 0 {
        return Ok(());
    }

    let width = f64::from(width);
    let height = f64::from(height);
    let count = heights.len() as f64;
    let gaps_width = BAR_GAP * (count - 1.0).max(0.0);
    let bar_width = ((width - gaps_width) / count).max(MIN_BAR_WIDTH);
    let strip_width = bar_width * count + gaps_width;
    let mut x = (width - strip_width).max(0.0);
    let height_scale = height / CHART_HEIGHT;
    let color = severity_color(widget, MeterSeverity::Normal);
    context.set_source_rgba(
        f64::from(color.red()),
        f64::from(color.green()),
        f64::from(color.blue()),
        f64::from(color.alpha()),
    );

    for bar_height in heights {
        let bar_height = (bar_height * height_scale).clamp(0.0, height);
        let y = height - bar_height;
        let radius = 1.0_f64.min(bar_width / 2.0).min(bar_height / 2.0);
        context.new_sub_path();
        context.arc(
            x + bar_width - radius,
            y + radius,
            radius,
            -std::f64::consts::FRAC_PI_2,
            0.0,
        );
        context.arc(
            x + bar_width - radius,
            height - radius,
            radius,
            0.0,
            std::f64::consts::FRAC_PI_2,
        );
        context.arc(
            x + radius,
            height - radius,
            radius,
            std::f64::consts::FRAC_PI_2,
            std::f64::consts::PI,
        );
        context.arc(
            x + radius,
            y + radius,
            radius,
            std::f64::consts::PI,
            std::f64::consts::PI + std::f64::consts::FRAC_PI_2,
        );
        context.close_path();
        x += bar_width + BAR_GAP;
    }
    context.fill()
}

#[cfg(test)]
mod tests {
    use super::scaled_bar_heights;
    use crate::model::TrendPoint;

    #[test]
    fn normal_series_scales_relative_heights_and_respects_floor() {
        let heights = scaled_bar_heights(&points(&[10.0, 50.0, 100.0]), 100.0)
            .unwrap_or_else(|| panic!("positive series has chart geometry"));

        assert_eq!(heights, [18.0, 50.0, 100.0]);
    }

    #[test]
    fn all_zero_series_is_no_data() {
        assert!(scaled_bar_heights(&points(&[0.0, 0.0, 0.0]), 28.0).is_none());
    }

    #[test]
    fn empty_series_is_no_data() {
        assert!(scaled_bar_heights(&[], 28.0).is_none());
    }

    #[test]
    fn spike_keeps_zero_stub_and_floors_small_non_zero_bars() {
        let heights = scaled_bar_heights(&points(&[0.0, 10.0, 100.0]), 100.0)
            .unwrap_or_else(|| panic!("series with a spike has chart geometry"));

        assert_eq!(heights, [2.0, 18.0, 100.0]);
    }

    fn points(values: &[f64]) -> Vec<TrendPoint> {
        values
            .iter()
            .enumerate()
            .map(|(index, value)| TrendPoint {
                date: format!("2026-07-{index:02}"),
                value: *value,
            })
            .collect()
    }
}
