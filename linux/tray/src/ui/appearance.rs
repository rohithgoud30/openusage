use gtk4::gdk;

use crate::settings::{Density, Theme, TraySettings};

pub fn apply(settings: &TraySettings, display: &gdk::Display) {
    let color_scheme = match settings.theme {
        Theme::System => libadwaita::ColorScheme::Default,
        Theme::Light => libadwaita::ColorScheme::ForceLight,
        Theme::Dark => libadwaita::ColorScheme::ForceDark,
    };
    libadwaita::StyleManager::default().set_color_scheme(color_scheme);
    install_density_css(display, settings.density);
}

fn install_density_css(display: &gdk::Display, density: Density) {
    let values = match density {
        Density::Compact => DensityValues {
            label: 11,
            supporting: 11,
            header: 13,
            badge: 10,
            bar_padding: 5,
            meter_height: 4,
            text_padding: 4,
            row_spacing: 3,
            card_gutter: 3,
            control_padding: 6,
        },
        Density::Comfortable => DensityValues {
            label: 12,
            supporting: 12,
            header: 14,
            badge: 11,
            bar_padding: 10,
            meter_height: 5,
            text_padding: 6,
            row_spacing: 4,
            card_gutter: 5,
            control_padding: 9,
        },
    };
    let css = format!(
        "
        .provider-metrics-card {{
            margin-left: {gutter}px;
            margin-right: {gutter}px;
        }}
        .provider-metric-row {{
            padding: {bar_padding}px 16px;
            border-spacing: {row_spacing}px;
        }}
        .provider-unbounded-row {{
            padding: {text_padding}px 16px;
        }}
        .provider-metric-row label,
        .provider-unbounded-row label {{
            font-size: {label}px;
        }}
        .provider-metric-row .dim-label,
        .provider-unbounded-row .dim-label {{
            font-size: {supporting}px;
        }}
        .provider-header .heading {{
            font-size: {header}px;
        }}
        .provider-plan {{
            font-size: {badge}px;
        }}
        .provider-meter {{
            min-height: {meter_height}px;
        }}
        .provider-chevron {{
            padding-top: {control_padding}px;
            padding-bottom: {control_padding}px;
        }}
        ",
        gutter = values.card_gutter,
        bar_padding = values.bar_padding,
        row_spacing = values.row_spacing,
        text_padding = values.text_padding,
        label = values.label,
        supporting = values.supporting,
        header = values.header,
        badge = values.badge,
        meter_height = values.meter_height,
        control_padding = values.control_padding,
    );
    let provider = gtk4::CssProvider::new();
    provider.load_from_data(&css);
    gtk4::style_context_add_provider_for_display(
        display,
        &provider,
        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

struct DensityValues {
    label: u8,
    supporting: u8,
    header: u8,
    badge: u8,
    bar_padding: u8,
    meter_height: u8,
    text_padding: u8,
    row_spacing: u8,
    card_gutter: u8,
    control_padding: u8,
}
