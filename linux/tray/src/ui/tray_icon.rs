use gtk4::cairo::{Context, FontSlant, FontWeight, Format, ImageSurface};
use gtk4::gdk;
use gtk4::prelude::*;
use ksni::Icon;

use super::icons::embedded_icon_png;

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

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PinnedMetric {
    pub provider_id: String,
    pub provider_display_name: String,
    pub values: Vec<String>,
}

pub fn render(pinned: &[PinnedMetric]) -> Vec<Icon> {
    let brand = match decode_icon("openusage") {
        Ok(surface) => Some(surface),
        Err(error) => {
            eprintln!("Could not prepare the embedded OpenUsage tray icon: {error}");
            None
        }
    };

    OUTPUT_HEIGHTS
        .into_iter()
        .map(
            |height| match render_at_height(height, pinned, brand.as_ref()) {
                Ok(icon) => icon,
                Err(error) => {
                    eprintln!("Could not render the {height}px OpenUsage tray icon: {error}");
                    fallback_icon(height)
                }
            },
        )
        .collect()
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
        paint_mask(&context, brand, brand_x, brand_y, brand_side, GLYPH_INSET)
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
            match decode_icon(&metric.provider_id) {
                Ok(provider_icon) => paint_mask(
                    &context,
                    &provider_icon,
                    x,
                    provider_y,
                    provider_side,
                    PROVIDER_INSET,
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

fn decode_icon(provider_id: &str) -> Result<ImageSurface, String> {
    let png = embedded_icon_png(provider_id)
        .ok_or_else(|| format!("no embedded icon exists for provider {provider_id}"))?;
    let texture = gdk::Texture::from_bytes(&glib::Bytes::from_static(png))
        .map_err(|error| error.to_string())?;
    let width = texture.width();
    let height = texture.height();
    if width <= 0 || height <= 0 {
        return Err(format!(
            "embedded {provider_id} icon decoded to invalid dimensions {width}x{height}"
        ));
    }
    let stride = Format::ARgb32
        .stride_for_width(width as u32)
        .map_err(|error| error.to_string())?;
    let buffer_len = (stride as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| format!("embedded {provider_id} icon dimensions overflowed"))?;
    let mut pixels = vec![0; buffer_len];
    texture.download(&mut pixels, stride as usize);
    ImageSurface::create_for_data(pixels, Format::ARgb32, width, height, stride)
        .map_err(|error| error.to_string())
}

fn configure_text(context: &Context, scale: f64) {
    context.select_font_face("Sans", FontSlant::Normal, FontWeight::Bold);
    context.set_font_size(FONT_SIZE * scale);
}

fn paint_mask(
    context: &Context,
    mask: &ImageSurface,
    x: f64,
    y: f64,
    side: f64,
    inset: f64,
) -> Result<(), gtk4::cairo::Error> {
    let inset_pixels = side * inset;
    let available = side - inset_pixels * 2.0;
    let source_width = f64::from(mask.width());
    let source_height = f64::from(mask.height());
    let source_side = source_width.max(source_height);
    let scale = available / source_side;
    let centered_x = x + inset_pixels + (available - source_width * scale) / 2.0;
    let centered_y = y + inset_pixels + (available - source_height * scale) / 2.0;

    context.save()?;
    context.translate(centered_x, centered_y);
    context.scale(scale, scale);
    context.set_source_rgba(FOREGROUND, FOREGROUND, FOREGROUND, 1.0);
    let mask_result = context.mask_surface(mask, 0.0, 0.0);
    let restore_result = context.restore();
    mask_result.and(restore_result)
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
    use super::argb32_to_network;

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
