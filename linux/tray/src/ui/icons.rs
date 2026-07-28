use std::cell::RefCell;
use std::rc::Rc;

use gtk4::cairo::{Context, Format, ImageSurface};
use gtk4::gdk;
use gtk4::prelude::*;

const ANTIGRAVITY: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/antigravity.png"));
const CLAUDE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/claude.png"));
const CODEX: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/codex.png"));
const COPILOT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/copilot.png"));
const CURSOR: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/cursor.png"));
const DEVIN: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/devin.png"));
const GROK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/grok.png"));
const OPENCODE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/opencode.png"));
const OPENROUTER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/openrouter.png"));
const OPENUSAGE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/openusage.png"));
const ZAI: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/zai.png"));

pub(crate) fn embedded_icon_png(provider_id: &str) -> Option<&'static [u8]> {
    let png: &'static [u8] = match provider_id {
        "antigravity" => ANTIGRAVITY,
        "claude" => CLAUDE,
        "codex" => CODEX,
        "copilot" => COPILOT,
        "cursor" => CURSOR,
        "devin" => DEVIN,
        "grok" => GROK,
        "opencode" => OPENCODE,
        "openrouter" => OPENROUTER,
        "openusage" => OPENUSAGE,
        "zai" => ZAI,
        _ => return None,
    };
    Some(png)
}

pub(crate) fn decode_icon_mask(provider_id: &str) -> Result<ImageSurface, String> {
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

pub(crate) fn paint_icon_mask(
    context: &Context,
    mask: &ImageSurface,
    x: f64,
    y: f64,
    side: f64,
    inset: f64,
    color: &gdk::RGBA,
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
    context.set_source_rgba(
        f64::from(color.red()),
        f64::from(color.green()),
        f64::from(color.blue()),
        f64::from(color.alpha()),
    );
    let mask_result = context.mask_surface(mask, 0.0, 0.0);
    let restore_result = context.restore();
    mask_result.and(restore_result)
}

pub(crate) fn build_provider_icon(
    provider_id: &str,
    provider_display_name: &str,
    icon_size: i32,
) -> gtk4::DrawingArea {
    let icon = gtk4::DrawingArea::new();
    icon.add_css_class("dim-label");
    icon.set_size_request(icon_size, icon_size);
    let accessible_label = format!("{provider_display_name} icon");
    icon.update_property(&[gtk4::accessible::Property::Label(&accessible_label)]);

    let mask = match decode_icon_mask(provider_id) {
        Ok(mask) => Some(mask),
        Err(error) => {
            eprintln!("Could not decode embedded {provider_id} provider icon: {error}");
            None
        }
    };
    icon.set_draw_func(move |widget, context, width, height| {
        let Some(mask) = mask.as_ref() else {
            return;
        };
        let width = f64::from(width.max(0));
        let height = f64::from(height.max(0));
        let side = width.min(height);
        let x = (width - side) / 2.0;
        let y = (height - side) / 2.0;
        let color = provider_icon_color(widget);
        if let Err(error) = paint_icon_mask(context, mask, x, y, side, 0.0, &color) {
            eprintln!("Could not draw provider icon: {error}");
        }
    });

    let style_manager = libadwaita::StyleManager::default();
    let weak_icon = icon.downgrade();
    let dark_handler = style_manager.connect_dark_notify(move |_| {
        if let Some(icon) = weak_icon.upgrade() {
            icon.queue_draw();
        }
    });
    let dark_handler = Rc::new(RefCell::new(Some(dark_handler)));
    icon.connect_destroy(move |_| {
        if let Some(dark_handler) = dark_handler.borrow_mut().take() {
            style_manager.disconnect(dark_handler);
        }
    });

    icon
}

#[allow(deprecated)]
fn provider_icon_color(widget: &gtk4::DrawingArea) -> gdk::RGBA {
    let context = widget.style_context();
    resolve_provider_icon_color(|name| context.lookup_color(name))
}

pub(crate) fn resolve_provider_icon_color(
    mut lookup: impl FnMut(&str) -> Option<gdk::RGBA>,
) -> gdk::RGBA {
    ["window_fg_color", "view_fg_color"]
        .into_iter()
        .find_map(&mut lookup)
        .unwrap_or_else(provider_icon_fallback_color)
}

pub(crate) fn provider_icon_fallback_color() -> gdk::RGBA {
    gdk::RGBA::new(0.5, 0.5, 0.5, 1.0)
}
