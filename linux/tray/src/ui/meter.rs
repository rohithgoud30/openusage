use std::f64::consts::{FRAC_PI_2, PI};

use gtk4::gdk;
use gtk4::prelude::*;

use crate::pace::MeterSeverity;

pub(super) fn build_meter(
    fraction: Option<f64>,
    meter_severity: Option<MeterSeverity>,
    marker_fraction: Option<f64>,
) -> gtk4::DrawingArea {
    let meter = gtk4::DrawingArea::new();
    meter.set_hexpand(true);
    meter.add_css_class("provider-meter");
    meter.set_draw_func(move |widget, context, width, height| {
        if let Err(error) = draw_meter(
            widget,
            context,
            width,
            height,
            fraction,
            meter_severity,
            marker_fraction,
        ) {
            eprintln!("Could not draw provider meter: {error}");
        }
    });
    meter
}

fn draw_meter(
    widget: &gtk4::DrawingArea,
    context: &gtk4::cairo::Context,
    width: i32,
    height: i32,
    fraction: Option<f64>,
    meter_severity: Option<MeterSeverity>,
    marker_fraction: Option<f64>,
) -> Result<(), gtk4::cairo::Error> {
    let width = f64::from(width.max(0));
    let height = f64::from(height.max(0));
    let bar_height = 6.0_f64.min(height);
    let y = (height - bar_height) / 2.0;
    let track = named_color(
        widget,
        &["card_shade_color", "borders"],
        gdk::RGBA::new(0.55, 0.55, 0.55, 0.28),
    );
    set_source_rgba(context, &track);
    rounded_rectangle(context, 0.0, y, width, bar_height);
    context.fill()?;

    if let (Some(fraction), Some(meter_severity)) = (fraction, meter_severity) {
        let fill_width = width * fraction.clamp(0.0, 1.0);
        if fill_width > 0.0 {
            let fill = severity_color(widget, meter_severity);
            set_source_rgba(context, &fill);
            rounded_rectangle(context, 0.0, y, fill_width, bar_height);
            context.fill()?;
        }
    }

    if let Some(marker_fraction) = marker_fraction {
        let marker = named_color(
            widget,
            &["window_fg_color", "view_fg_color"],
            gdk::RGBA::new(0.25, 0.25, 0.25, 0.7),
        );
        set_source_rgba(context, &marker);
        let marker_width = 2.0;
        let x = (width * marker_fraction.clamp(0.0, 1.0) - marker_width / 2.0)
            .clamp(0.0, (width - marker_width).max(0.0));
        rounded_rectangle(context, x, 0.0, marker_width, height);
        context.fill()?;
    }
    Ok(())
}

pub(super) fn severity_color(
    widget: &gtk4::DrawingArea,
    meter_severity: MeterSeverity,
) -> gdk::RGBA {
    match meter_severity {
        MeterSeverity::Normal => named_color(
            widget,
            &["accent_bg_color", "accent_color"],
            gdk::RGBA::new(0.22, 0.52, 0.90, 1.0),
        ),
        MeterSeverity::Warning => named_color(
            widget,
            &["warning_bg_color", "warning_color"],
            gdk::RGBA::new(0.94, 0.56, 0.15, 1.0),
        ),
        MeterSeverity::Critical => named_color(
            widget,
            &["error_bg_color", "error_color"],
            gdk::RGBA::new(0.88, 0.20, 0.24, 1.0),
        ),
    }
}

pub(super) fn availability_color(widget: &gtk4::DrawingArea, available: bool) -> gdk::RGBA {
    if available {
        named_color(
            widget,
            &["success_bg_color", "success_color", "accent_color"],
            gdk::RGBA::new(0.18, 0.65, 0.34, 1.0),
        )
    } else {
        named_color(
            widget,
            &["error_bg_color", "error_color"],
            gdk::RGBA::new(0.88, 0.20, 0.24, 1.0),
        )
    }
}

#[allow(deprecated)]
fn named_color(widget: &gtk4::DrawingArea, names: &[&str], fallback: gdk::RGBA) -> gdk::RGBA {
    let context = widget.style_context();
    names
        .iter()
        .find_map(|name| context.lookup_color(name))
        .unwrap_or(fallback)
}

fn set_source_rgba(context: &gtk4::cairo::Context, color: &gdk::RGBA) {
    context.set_source_rgba(
        f64::from(color.red()),
        f64::from(color.green()),
        f64::from(color.blue()),
        f64::from(color.alpha()),
    );
}

fn rounded_rectangle(context: &gtk4::cairo::Context, x: f64, y: f64, width: f64, height: f64) {
    let radius = (height / 2.0).min(width / 2.0);
    context.new_sub_path();
    context.arc(x + width - radius, y + radius, radius, -FRAC_PI_2, 0.0);
    context.arc(
        x + width - radius,
        y + height - radius,
        radius,
        0.0,
        FRAC_PI_2,
    );
    context.arc(x + radius, y + height - radius, radius, FRAC_PI_2, PI);
    context.arc(x + radius, y + radius, radius, PI, PI + FRAC_PI_2);
    context.close_path();
}
