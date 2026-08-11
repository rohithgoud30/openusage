use gtk4::cairo::{Context, FontSlant, FontWeight, Format, ImageSurface};
use gtk4::gdk;
use ksni::Icon;

use crate::settings::IconStyle;

use super::icons::{decode_icon_mask, paint_icon_mask};

const OUTPUT_HEIGHTS: [i32; 2] = [24, 48];
const LOGICAL_HEIGHT: f64 = 24.0;
const GLYPH_SIDE: f64 = 18.0;
const PROVIDER_SIDE: f64 = 16.0;
const GLYPH_INSET: f64 = 0.08;
const PROVIDER_INSET: f64 = 0.04;
const HORIZONTAL_PADDING: f64 = 2.0;
const ICON_TEXT_GAP: f64 = 4.0;
const PROVIDER_GROUP_GAP: f64 = 11.0;
const MAX_STRIP_WIDTH_LOGICAL: f64 = 400.0;
const FONT_SIZE: f64 = 12.0;
const STACKED_FONT_SIZE: f64 = 9.0;
const STACKED_LINE_GAP: f64 = -2.0;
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

#[derive(Clone, Copy, Debug, PartialEq)]
struct SegmentLayout {
    glyph_x: f64,
    text_x: f64,
}

struct MeasuredLine {
    text: String,
    width: f64,
    height: f64,
    y_bearing: f64,
}

struct MeasuredText {
    lines: Vec<MeasuredLine>,
    width: f64,
    stacked_layout: Option<(f64, Vec<f64>)>,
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

/// Positions segments and drops trailing entries until their combined width fits `max_width`.
fn layout_segments(
    start_x: f64,
    glyph_side: f64,
    icon_text_gap: f64,
    group_gap: f64,
    text_widths: &[f64],
    max_width: f64,
) -> (Vec<SegmentLayout>, f64, usize) {
    let mut kept = text_widths.len();
    let total_width = loop {
        let segment_widths = text_widths[..kept]
            .iter()
            .map(|text_width| glyph_side + icon_text_gap + text_width)
            .sum::<f64>();
        let gaps = group_gap * kept.saturating_sub(1) as f64;
        let total = segment_widths + gaps;
        if total <= max_width || kept == 0 {
            break total;
        }
        kept -= 1;
    };

    let mut x = start_x;
    let layouts = text_widths[..kept]
        .iter()
        .map(|text_width| {
            let layout = SegmentLayout {
                glyph_x: x,
                text_x: x + glyph_side + icon_text_gap,
            };
            x = layout.text_x + text_width + group_gap;
            layout
        })
        .collect();

    (layouts, total_width, text_widths.len() - kept)
}

/// Baseline y-offsets (from the top of the stacked block) and the block's total height, for
/// `line_count` lines of a font with the given ascent/descent, spaced `gap` apart (gap may be
/// negative for tighter-than-natural spacing). Clamps line pitch to a minimum of 1.0 so a
/// pathological negative gap can't collapse or invert the stack.
fn stacked_line_offsets(ascent: f64, descent: f64, gap: f64, line_count: usize) -> (f64, Vec<f64>) {
    if line_count == 0 {
        return (0.0, Vec::new());
    }

    let line_height = ascent + descent;
    let pitch = (line_height + gap).max(1.0);
    let offsets = (0..line_count)
        .map(|index| ascent + index as f64 * pitch)
        .collect();
    let block_height = line_height + line_count.saturating_sub(1) as f64 * pitch;
    (block_height, offsets)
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
            let lines = metric
                .values
                .iter()
                .filter(|value| !value.is_empty())
                .cloned()
                .map(sanitize_text)
                .collect::<Vec<_>>();
            (!lines.is_empty()).then_some((metric, lines))
        })
        .collect::<Vec<_>>();
    let scale = f64::from(height) / LOGICAL_HEIGHT;
    let measurement_surface =
        ImageSurface::create(Format::ARgb32, 1, 1).map_err(|error| error.to_string())?;
    let measurement_context =
        Context::new(&measurement_surface).map_err(|error| error.to_string())?;

    let mut measured_groups = Vec::with_capacity(groups.len());
    for (metric, lines) in groups {
        let is_stacked = lines.len() > 1;
        if is_stacked {
            configure_stacked_text(&measurement_context, scale);
        } else {
            configure_text(&measurement_context, scale);
        }

        let mut measured_lines = Vec::with_capacity(lines.len());
        let mut width: f64 = 0.0;
        for text in lines {
            let extents = measurement_context
                .text_extents(&text)
                .map_err(|error| error.to_string())?;
            let line_width = extents
                .x_advance()
                .max(extents.x_bearing() + extents.width())
                .max(0.0);
            width = width.max(line_width);
            measured_lines.push(MeasuredLine {
                text,
                width: line_width,
                height: extents.height(),
                y_bearing: extents.y_bearing(),
            });
        }
        let stacked_layout = if is_stacked {
            let extents = measurement_context
                .font_extents()
                .map_err(|error| error.to_string())?;
            Some(stacked_line_offsets(
                extents.ascent(),
                extents.descent(),
                STACKED_LINE_GAP * scale,
                measured_lines.len(),
            ))
        } else {
            None
        };
        measured_groups.push((
            metric,
            MeasuredText {
                lines: measured_lines,
                width,
                stacked_layout,
            },
        ));
    }
    drop(measurement_context);
    drop(measurement_surface);

    let outer_padding = HORIZONTAL_PADDING * scale;
    let text_widths = measured_groups
        .iter()
        .map(|(_, text)| text.width)
        .collect::<Vec<_>>();
    let (segment_layouts, segment_width, dropped) = layout_segments(
        outer_padding,
        PROVIDER_SIDE * scale,
        ICON_TEXT_GAP * scale,
        PROVIDER_GROUP_GAP * scale,
        &text_widths,
        (MAX_STRIP_WIDTH_LOGICAL - 2.0 * HORIZONTAL_PADDING) * scale,
    );
    if dropped > 0 {
        eprintln!(
            "OpenUsage tray text strip: dropping {dropped} trailing segment(s), width capped at {MAX_STRIP_WIDTH_LOGICAL}px"
        );
    }
    let width = if measured_groups.is_empty() {
        height
    } else {
        (segment_width + 2.0 * outer_padding).ceil() as i32
    };

    let mut surface =
        ImageSurface::create(Format::ARgb32, width, height).map_err(|error| error.to_string())?;
    let context = Context::new(&surface).map_err(|error| error.to_string())?;
    context.set_source_rgba(FOREGROUND, FOREGROUND, FOREGROUND, 1.0);

    let brand_side = GLYPH_SIDE * scale;
    let brand_x = (f64::from(width) - brand_side) / 2.0;
    let brand_y = (f64::from(height) - brand_side) / 2.0;
    if measured_groups.is_empty() {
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
    } else {
        let glyph_side = PROVIDER_SIDE * scale;
        let glyph_y = (f64::from(height) - glyph_side) / 2.0;
        for (layout, (metric, text)) in segment_layouts.iter().zip(&measured_groups) {
            match decode_icon_mask(&metric.provider_id) {
                Ok(provider_icon) => paint_icon_mask(
                    &context,
                    &provider_icon,
                    layout.glyph_x,
                    glyph_y,
                    glyph_side,
                    PROVIDER_INSET,
                    &foreground_color(),
                )
                .map_err(|error| error.to_string())?,
                Err(error) => {
                    eprintln!(
                        "Could not prepare the {} tray glyph: {error}",
                        metric.provider_display_name
                    );
                    paint_fallback_glyph(&context, layout.glyph_x, glyph_y, glyph_side)
                        .map_err(|error| error.to_string())?;
                }
            }

            if let Some((block_height, baseline_offsets)) = &text.stacked_layout {
                configure_stacked_text(&context, scale);
                let block_top = (f64::from(height) - block_height) / 2.0;
                for (line, baseline_offset) in text.lines.iter().zip(baseline_offsets) {
                    let x = layout.text_x + text.width - line.width;
                    context.move_to(x, block_top + baseline_offset);
                    context
                        .show_text(&line.text)
                        .map_err(|error| error.to_string())?;
                }
            } else {
                configure_text(&context, scale);
                for line in &text.lines {
                    let baseline = (f64::from(height) - line.height) / 2.0 - line.y_bearing;
                    context.move_to(layout.text_x, baseline);
                    context
                        .show_text(&line.text)
                        .map_err(|error| error.to_string())?;
                }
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

fn configure_stacked_text(context: &Context, scale: f64) {
    context.select_font_face("Sans", FontSlant::Normal, FontWeight::Bold);
    context.set_font_size(STACKED_FONT_SIZE * scale);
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
    use super::{
        argb32_to_network, bars_layout, fill_geometry, layout_segments, stacked_line_offsets,
        FillGeometry, SegmentLayout,
    };

    #[test]
    fn lays_out_multiple_text_segments() {
        let (layouts, total_width, dropped) =
            layout_segments(2.0, 22.0, 4.0, 11.0, &[10.0, 20.0, 30.0], 200.0);

        assert_eq!(
            layouts,
            vec![
                SegmentLayout {
                    glyph_x: 2.0,
                    text_x: 28.0,
                },
                SegmentLayout {
                    glyph_x: 49.0,
                    text_x: 75.0,
                },
                SegmentLayout {
                    glyph_x: 106.0,
                    text_x: 132.0,
                },
            ]
        );
        assert_eq!(total_width, 160.0);
        assert_eq!(dropped, 0);
    }

    #[test]
    fn drops_trailing_text_segments_to_fit_width_cap() {
        let (layouts, total_width, dropped) =
            layout_segments(2.0, 22.0, 4.0, 11.0, &[10.0, 20.0, 30.0], 100.0);

        assert_eq!(layouts.len(), 2);
        assert_eq!(total_width, 93.0);
        assert!(total_width <= 100.0);
        assert_eq!(dropped, 1);
    }

    #[test]
    fn computes_tight_stacked_line_offsets() {
        let (height, offsets) = stacked_line_offsets(9.0, 3.0, -2.0, 2);

        assert_eq!(height, 22.0);
        assert_eq!(offsets, vec![9.0, 19.0]);
    }

    #[test]
    fn clamps_stacked_line_pitch_to_one() {
        let (height, offsets) = stacked_line_offsets(9.0, 3.0, -20.0, 3);

        assert_eq!(height, 14.0);
        assert_eq!(offsets, vec![9.0, 10.0, 11.0]);
    }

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
