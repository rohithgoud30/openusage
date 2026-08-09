use gtk4::cairo::{Context, FontSlant, FontWeight, Format, ImageSurface};
use gtk4::gdk;
use ksni::Icon;

use crate::settings::IconStyle;

use super::icons::{decode_icon_mask, paint_icon_mask};

const OUTPUT_HEIGHTS: [i32; 2] = [24, 48];
const LOGICAL_HEIGHT: f64 = 24.0;
const GLYPH_SIDE: f64 = 18.0;
const GLYPH_INSET: f64 = 0.08;
const PROVIDER_SIDE: f64 = 16.0;
const PROVIDER_INSET: f64 = 0.04;
const HORIZONTAL_PADDING: f64 = 2.0;
const BRAND_GROUP_GAP: f64 = 7.0;
const ICON_TEXT_GAP: f64 = 4.0;
const PROVIDER_GROUP_GAP: f64 = 11.0;
const FONT_SIZE: f64 = 12.0;
// SNI pixmaps cannot adapt to the host theme, so use a deliberate dark-bar tint.
const FOREGROUND: f64 = 0.93;

#[derive(Clone, Debug, PartialEq)]
pub struct PinnedMetric {
    pub provider_id: String,
    pub provider_display_name: String,
    pub values: Vec<String>,
    pub fractions: Vec<Option<f64>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct BarGeometry {
    y: f64,
    track_h: f64,
    rx: f64,
    pad: f64,
    gap: f64,
    track_x: f64,
    track_w: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct FillGeometry {
    fill_w: f64,
    remainder_w: f64,
    divider_x: Option<f64>,
}

#[derive(Clone, Copy)]
struct UnevenRoundedRect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    leading: f64,
    trailing: f64,
}

fn bars_layout(side: f64, bar_count: usize) -> Vec<BarGeometry> {
    let n = bar_count;
    // macOS baked an 8% inset because NSStatusItem art floats in the menu bar; waybar tray icons
    // ship edge-to-edge and are often capped small (icon-size), so a baked margin just shrinks the
    // glyph relative to its neighbors. 1px keeps antialiasing off the canvas edge.
    let pad = 1.0;
    let gap = (side * 0.03).round().max(1.0);
    let track_x = pad;
    let track_w = side - 2.0 * pad;
    let layout_n = n.max(2) as f64;
    let track_h = ((side - 2.0 * pad - (layout_n - 1.0) * gap) / layout_n)
        .floor()
        .max(1.0);
    let rx = (track_h / 3.0).floor().max(1.0);
    let total_bars_h = n as f64 * track_h + n.saturating_sub(1) as f64 * gap;
    let y_offset = pad + ((side - 2.0 * pad - total_bars_h) / 2.0).floor();

    (0..n)
        .map(|index| BarGeometry {
            y: y_offset + index as f64 * (track_h + gap) + 1.0,
            track_h,
            rx,
            pad,
            gap,
            track_x,
            track_w,
        })
        .collect()
}

fn visual_fraction(fraction: f64) -> f64 {
    if !fraction.is_finite() {
        return 0.0;
    }
    let clamped = fraction.clamp(0.0, 1.0);
    if clamped > 0.7 && clamped < 1.0 {
        let remainder = 1.0 - clamped;
        let quantized = ((remainder / 0.15).ceil() * 0.15).min(1.0);
        return (1.0 - quantized).max(0.0);
    }
    clamped
}

fn fill_geometry(track_w: f64, fraction: f64) -> FillGeometry {
    if !fraction.is_finite() || fraction <= 0.0 {
        return FillGeometry {
            fill_w: 0.0,
            remainder_w: 0.0,
            divider_x: None,
        };
    }
    let visual = visual_fraction(fraction);
    if visual >= 1.0 {
        return FillGeometry {
            fill_w: track_w,
            remainder_w: 0.0,
            divider_x: None,
        };
    }
    let min_visible = (track_w * 0.2).round().max(4.0);
    let max_fill_w = (track_w - min_visible).max(1.0);
    let fill_w = (track_w * visual).round().clamp(1.0, max_fill_w);
    let true_remainder = track_w - fill_w;
    let remainder_w = true_remainder.max(min_visible).min(track_w - 1.0);
    FillGeometry {
        fill_w,
        remainder_w,
        divider_x: Some(track_w - remainder_w),
    }
}

pub fn render(pinned: &[PinnedMetric], icon_style: IconStyle) -> Vec<Icon> {
    if icon_style == IconStyle::Bars {
        let fractions = pinned
            .iter()
            .flat_map(|metric| metric.fractions.iter().copied().flatten())
            .take(4)
            .collect::<Vec<_>>();
        if !fractions.is_empty() {
            return OUTPUT_HEIGHTS
                .into_iter()
                .map(|height| match render_bars_at_height(height, &fractions) {
                    Ok(icon) => icon,
                    Err(error) => {
                        eprintln!(
                            "Could not render the {height}px OpenUsage bars tray icon: {error}"
                        );
                        fallback_icon(height)
                    }
                })
                .collect();
        }
    }

    let brand = match decode_icon_mask("openusage") {
        Ok(surface) => Some(surface),
        Err(error) => {
            eprintln!("Could not prepare the embedded OpenUsage tray icon: {error}");
            None
        }
    };

    let text_pinned = if icon_style == IconStyle::Bars {
        &[]
    } else {
        pinned
    };
    OUTPUT_HEIGHTS
        .into_iter()
        .map(
            |height| match render_at_height(height, text_pinned, brand.as_ref()) {
                Ok(icon) => icon,
                Err(error) => {
                    eprintln!("Could not render the {height}px OpenUsage tray icon: {error}");
                    fallback_icon(height)
                }
            },
        )
        .collect()
}

fn render_bars_at_height(height: i32, fractions: &[f64]) -> Result<Icon, String> {
    let width = height;
    let scale = f64::from(height) / LOGICAL_HEIGHT;
    let glyph_side = GLYPH_SIDE * scale;
    let glyph_x = (f64::from(width) - glyph_side) / 2.0;
    let glyph_y = (f64::from(height) - glyph_side) / 2.0;
    let layout = bars_layout(glyph_side, fractions.len());
    let mut surface =
        ImageSurface::create(Format::ARgb32, width, height).map_err(|error| error.to_string())?;
    let context = Context::new(&surface).map_err(|error| error.to_string())?;

    for (bar, fraction) in layout.iter().zip(fractions) {
        let x = glyph_x + bar.track_x;
        let y = glyph_y + bar.y;
        set_foreground_alpha(&context, 0.16);
        fill_uneven_rounded_rect(
            &context,
            UnevenRoundedRect {
                x,
                y,
                w: bar.track_w,
                h: bar.track_h,
                leading: bar.rx,
                trailing: bar.rx,
            },
        )
        .map_err(|error| error.to_string())?;

        let fill = fill_geometry(bar.track_w, *fraction);
        if fill.fill_w > 0.0 {
            let trailing = if fill.fill_w >= bar.track_w {
                bar.rx
            } else {
                (bar.rx * 0.35).floor().max(0.0)
            };
            set_foreground_alpha(&context, 1.0);
            fill_uneven_rounded_rect(
                &context,
                UnevenRoundedRect {
                    x,
                    y,
                    w: fill.fill_w,
                    h: bar.track_h,
                    leading: bar.rx,
                    trailing,
                },
            )
            .map_err(|error| error.to_string())?;

            if fill.remainder_w > 0.0 {
                if let Some(divider_x) = fill.divider_x {
                    set_foreground_alpha(&context, 0.24);
                    fill_uneven_rounded_rect(
                        &context,
                        UnevenRoundedRect {
                            x: x + divider_x,
                            y,
                            w: fill.remainder_w,
                            h: bar.track_h,
                            leading: (bar.rx * 0.2).floor().max(0.0),
                            trailing: bar.rx,
                        },
                    )
                    .map_err(|error| error.to_string())?;
                }
            }
        }
    }

    drop(context);
    surface.flush();
    surface_to_icon(&mut surface, width, height)
}

fn render_at_height(
    height: i32,
    pinned: &[PinnedMetric],
    brand: Option<&ImageSurface>,
) -> Result<Icon, String> {
    let groups = pinned
        .iter()
        .filter_map(|metric| {
            let text = metric
                .values
                .iter()
                .filter(|value| !value.is_empty())
                .cloned()
                .collect::<Vec<_>>()
                .join(" ");
            (!text.is_empty()).then_some((metric, sanitize_text(text)))
        })
        .collect::<Vec<_>>();
    let scale = f64::from(height) / LOGICAL_HEIGHT;
    let measurement_surface =
        ImageSurface::create(Format::ARgb32, 1, 1).map_err(|error| error.to_string())?;
    let measurement_context =
        Context::new(&measurement_surface).map_err(|error| error.to_string())?;
    configure_text(&measurement_context, scale);

    let mut measured_groups = Vec::with_capacity(groups.len());
    for (metric, text) in groups {
        let extents = measurement_context
            .text_extents(&text)
            .map_err(|error| error.to_string())?;
        let width = extents
            .x_advance()
            .max(extents.x_bearing() + extents.width())
            .max(0.0);
        measured_groups.push((metric, text, extents, width));
    }
    drop(measurement_context);
    drop(measurement_surface);

    // These logical paddings mirror the compact macOS strip: an 18pt brand box, then
    // 16pt provider glyphs with 4pt value gaps and a looser 11pt provider-group gap.
    let width = if measured_groups.is_empty() {
        height
    } else {
        let group_widths = measured_groups
            .iter()
            .map(|(_, _, _, text_width)| PROVIDER_SIDE * scale + ICON_TEXT_GAP * scale + text_width)
            .sum::<f64>();
        let inter_group_gaps =
            PROVIDER_GROUP_GAP * scale * measured_groups.len().saturating_sub(1) as f64;
        (HORIZONTAL_PADDING * 2.0 * scale
            + GLYPH_SIDE * scale
            + BRAND_GROUP_GAP * scale
            + group_widths
            + inter_group_gaps)
            .ceil() as i32
    };

    let mut surface =
        ImageSurface::create(Format::ARgb32, width, height).map_err(|error| error.to_string())?;
    let context = Context::new(&surface).map_err(|error| error.to_string())?;
    context.set_source_rgba(FOREGROUND, FOREGROUND, FOREGROUND, 1.0);

    let brand_side = GLYPH_SIDE * scale;
    let brand_x = if measured_groups.is_empty() {
        (f64::from(width) - brand_side) / 2.0
    } else {
        HORIZONTAL_PADDING * scale
    };
    let brand_y = (f64::from(height) - brand_side) / 2.0;
    if let Some(brand) = brand {
        paint_icon_mask(
            &context,
            brand,
            brand_x,
            brand_y,
            brand_side,
            GLYPH_INSET,
            &foreground_color(),
        )
        .map_err(|error| error.to_string())?;
    } else {
        paint_fallback_glyph(&context, brand_x, brand_y, brand_side)
            .map_err(|error| error.to_string())?;
    }

    if !measured_groups.is_empty() {
        configure_text(&context, scale);
        let provider_side = PROVIDER_SIDE * scale;
        let provider_y = (f64::from(height) - provider_side) / 2.0;
        let mut x = brand_x + brand_side + BRAND_GROUP_GAP * scale;
        for (index, (metric, text, extents, text_width)) in measured_groups.iter().enumerate() {
            match decode_icon_mask(&metric.provider_id) {
                Ok(provider_icon) => paint_icon_mask(
                    &context,
                    &provider_icon,
                    x,
                    provider_y,
                    provider_side,
                    PROVIDER_INSET,
                    &foreground_color(),
                )
                .map_err(|error| error.to_string())?,
                Err(error) => {
                    eprintln!(
                        "Could not prepare the {} tray glyph: {error}",
                        metric.provider_display_name
                    );
                    paint_fallback_glyph(&context, x, provider_y, provider_side)
                        .map_err(|error| error.to_string())?;
                }
            }

            x += provider_side + ICON_TEXT_GAP * scale;
            let baseline = (f64::from(height) - extents.height()) / 2.0 - extents.y_bearing();
            context.move_to(x, baseline);
            context.show_text(text).map_err(|error| error.to_string())?;
            x += text_width;
            if index + 1 < measured_groups.len() {
                x += PROVIDER_GROUP_GAP * scale;
            }
        }
    }

    drop(context);
    surface.flush();
    surface_to_icon(&mut surface, width, height)
}

fn configure_text(context: &Context, scale: f64) {
    context.select_font_face("Sans", FontSlant::Normal, FontWeight::Bold);
    context.set_font_size(FONT_SIZE * scale);
}

fn foreground_color() -> gdk::RGBA {
    gdk::RGBA::new(FOREGROUND as f32, FOREGROUND as f32, FOREGROUND as f32, 1.0)
}

fn set_foreground_alpha(context: &Context, alpha: f64) {
    let color = foreground_color();
    context.set_source_rgba(
        f64::from(color.red()),
        f64::from(color.green()),
        f64::from(color.blue()),
        alpha,
    );
}

fn fill_uneven_rounded_rect(
    context: &Context,
    rect: UnevenRoundedRect,
) -> Result<(), gtk4::cairo::Error> {
    let radius_limit = (rect.w / 2.0).min(rect.h / 2.0).max(0.0);
    let leading = rect.leading.clamp(0.0, radius_limit);
    let trailing = rect.trailing.clamp(0.0, radius_limit);
    let right = rect.x + rect.w;
    let bottom = rect.y + rect.h;

    context.new_sub_path();
    context.move_to(rect.x + leading, rect.y);
    context.line_to(right - trailing, rect.y);
    if trailing > 0.0 {
        context.arc(
            right - trailing,
            rect.y + trailing,
            trailing,
            -std::f64::consts::FRAC_PI_2,
            0.0,
        );
    }
    context.line_to(right, bottom - trailing);
    if trailing > 0.0 {
        context.arc(
            right - trailing,
            bottom - trailing,
            trailing,
            0.0,
            std::f64::consts::FRAC_PI_2,
        );
    }
    context.line_to(rect.x + leading, bottom);
    if leading > 0.0 {
        context.arc(
            rect.x + leading,
            bottom - leading,
            leading,
            std::f64::consts::FRAC_PI_2,
            std::f64::consts::PI,
        );
    }
    context.line_to(rect.x, rect.y + leading);
    if leading > 0.0 {
        context.arc(
            rect.x + leading,
            rect.y + leading,
            leading,
            std::f64::consts::PI,
            std::f64::consts::PI + std::f64::consts::FRAC_PI_2,
        );
    }
    context.close_path();
    context.fill()
}

fn paint_fallback_glyph(
    context: &Context,
    x: f64,
    y: f64,
    side: f64,
) -> Result<(), gtk4::cairo::Error> {
    let radius = side * 0.36;
    context.arc(
        x + side / 2.0,
        y + side / 2.0,
        radius,
        0.0,
        std::f64::consts::TAU,
    );
    context.fill()
}

fn surface_to_icon(surface: &mut ImageSurface, width: i32, height: i32) -> Result<Icon, String> {
    let stride = surface.stride();
    let data = surface.data().map_err(|error| error.to_string())?;
    let network_data = argb32_to_network(
        data.as_ref(),
        width as usize,
        height as usize,
        stride as usize,
    )
    .ok_or_else(|| "rendered surface had inconsistent dimensions or stride".to_owned())?;
    Ok(Icon {
        width,
        height,
        data: network_data,
    })
}

fn argb32_to_network(data: &[u8], width: usize, height: usize, stride: usize) -> Option<Vec<u8>> {
    let row_bytes = width.checked_mul(4)?;
    if stride < row_bytes || data.len() < stride.checked_mul(height)? {
        return None;
    }
    let output_len = row_bytes.checked_mul(height)?;
    let mut output = Vec::with_capacity(output_len);
    for row in 0..height {
        let start = row.checked_mul(stride)?;
        let end = start.checked_add(row_bytes)?;
        for pixel in data.get(start..end)?.chunks_exact(4) {
            let native = u32::from_ne_bytes([pixel[0], pixel[1], pixel[2], pixel[3]]);
            output.extend_from_slice(&native.to_be_bytes());
        }
    }
    Some(output)
}

fn fallback_icon(size: i32) -> Icon {
    let pixel_count = (size as usize).saturating_mul(size as usize);
    let mut data = Vec::with_capacity(pixel_count.saturating_mul(4));
    for _ in 0..pixel_count {
        data.extend_from_slice(&[0xff, 0xed, 0xed, 0xed]);
    }
    Icon {
        width: size,
        height: size,
        data,
    }
}

fn sanitize_text(text: String) -> String {
    text.replace('\0', "\u{fffd}")
}

#[cfg(test)]
mod tests {
    use super::{argb32_to_network, bars_layout, fill_geometry, FillGeometry};

    #[test]
    fn lays_out_one_to_four_bars_in_a_24_pixel_square() {
        let expected = [(1, 10.0, 3.0), (2, 10.0, 3.0), (3, 6.0, 2.0), (4, 4.0, 1.0)];

        for (count, track_h, rx) in expected {
            let bars = bars_layout(24.0, count);
            assert_eq!(bars.len(), count);
            assert!(bars.iter().all(|bar| bar.pad == 1.0 && bar.gap == 1.0));
            assert!(bars
                .iter()
                .all(|bar| bar.track_h == track_h && bar.rx == rx));
        }
    }

    #[test]
    fn computes_regular_near_full_and_full_fill_geometry() {
        assert_eq!(
            fill_geometry(20.0, 0.5),
            FillGeometry {
                fill_w: 10.0,
                remainder_w: 10.0,
                divider_x: Some(10.0),
            }
        );
        assert_eq!(
            fill_geometry(20.0, 0.97),
            FillGeometry {
                fill_w: 16.0,
                remainder_w: 4.0,
                divider_x: Some(16.0),
            }
        );
        assert_eq!(
            fill_geometry(20.0, 1.0),
            FillGeometry {
                fill_w: 20.0,
                remainder_w: 0.0,
                divider_x: None,
            }
        );
    }

    #[test]
    fn converts_native_argb32_words_to_network_byte_order_with_stride() {
        let first = 0x1122_3344_u32.to_ne_bytes();
        let second = 0xaabb_ccdd_u32.to_ne_bytes();
        let mut native = Vec::new();
        native.extend_from_slice(&first);
        native.extend_from_slice(&[0; 4]);
        native.extend_from_slice(&second);
        native.extend_from_slice(&[0; 4]);

        assert_eq!(
            argb32_to_network(&native, 1, 2, 8),
            Some(vec![0x11, 0x22, 0x33, 0x44, 0xaa, 0xbb, 0xcc, 0xdd])
        );
    }
}
