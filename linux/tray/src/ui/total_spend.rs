mod format;
mod palette;
mod projection;
mod ring;

use std::cell::Cell;
use std::rc::Rc;

use gtk4::gdk;
use gtk4::prelude::*;

use crate::model::{SpendEnvelope, SpendPeriod};

use self::format::{format_compact_dollars, format_full_dollars, format_scaled_tokens};
pub(super) use self::format::{format_compact_tokens, format_row_dollars};
use self::palette::provider_color;
pub use self::projection::TotalSpendMetric;
use self::projection::{project, Projection};
use self::ring::{build_donut, compute_ring_arcs};

const ESTIMATE_TOOLTIP: &str =
    "Spend is estimated from token counts and model pricing, not provider-billed figures.";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SpendPeriodKind {
    Today,
    Yesterday,
    Last30Days,
}

pub type SpendPeriodState = Rc<Cell<SpendPeriodKind>>;
pub type TotalSpendMetricState = Rc<Cell<TotalSpendMetric>>;

impl SpendPeriodKind {
    const ALL: [(Self, &'static str); 3] = [
        (Self::Today, "Today"),
        (Self::Yesterday, "Yesterday"),
        (Self::Last30Days, "30 Days"),
    ];

    pub(super) fn period(self, spend: &SpendEnvelope) -> Option<&SpendPeriod> {
        match self {
            Self::Today => spend.today.as_ref(),
            Self::Yesterday => spend.yesterday.as_ref(),
            Self::Last30Days => spend.last30_days.as_ref(),
        }
    }
}

pub fn install_css(display: &gdk::Display) {
    let provider = gtk4::CssProvider::new();
    provider.load_from_data(
        "
        .total-spend-card {
            border-radius: 12px;
            padding: 12px 14px;
        }
        .total-spend-segments {
            background-color: alpha(@window_fg_color, 0.06);
            border-radius: 999px;
            padding: 3px;
        }
        .total-spend-segment {
            border-radius: 999px;
            min-height: 28px;
            padding: 0 12px;
        }
        .total-spend-segment.selected {
            background-color: @card_bg_color;
        }
        ",
    );
    gtk4::style_context_add_provider_for_display(
        display,
        &provider,
        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

pub fn build_total_spend_card(
    spend: &SpendEnvelope,
    period_state: &SpendPeriodState,
    metric_state: &TotalSpendMetricState,
) -> Option<gtk4::Box> {
    if !has_any_period_data(spend) {
        return None;
    }

    let card = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    card.add_css_class("card");
    card.add_css_class("total-spend-card");

    let header = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    let metric_button = build_metric_picker();
    metric_button.set_label(metric_state.get().label());
    header.append(&metric_button);

    let info = gtk4::Image::from_icon_name("dialog-information-symbolic");
    info.set_pixel_size(14);
    info.add_css_class("dim-label");
    info.set_tooltip_text(Some(ESTIMATE_TOOLTIP));
    header.append(&info);
    card.append(&header);

    let selector = gtk4::Box::new(gtk4::Orientation::Horizontal, 2);
    selector.add_css_class("total-spend-segments");
    selector.set_homogeneous(true);
    let buttons = SpendPeriodKind::ALL
        .into_iter()
        .map(|(kind, label)| {
            let button = gtk4::Button::with_label(label);
            button.add_css_class("flat");
            button.add_css_class("total-spend-segment");
            button.set_hexpand(true);
            selector.append(&button);
            (kind, button)
        })
        .collect::<Vec<_>>();
    update_segment_styles(&buttons, period_state.get());
    card.append(&selector);

    let body = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    card.append(&body);

    let spend = Rc::new(spend.clone());
    render_selected_body(&body, &info, &spend, period_state.get(), metric_state.get());
    for (kind, button) in &buttons {
        let selected_kind = *kind;
        let buttons = buttons.clone();
        let body = body.clone();
        let info = info.clone();
        let spend = Rc::clone(&spend);
        let period_state = Rc::clone(period_state);
        let metric_state = Rc::clone(metric_state);
        button.connect_clicked(move |_| {
            period_state.set(selected_kind);
            update_segment_styles(&buttons, selected_kind);
            render_selected_body(&body, &info, &spend, selected_kind, metric_state.get());
        });
    }

    if let Some(list) = metric_button.popover().and_then(|popover| popover.child()) {
        let mut child = list.first_child();
        for (metric, _) in TotalSpendMetric::ALL {
            if let Some(button) = child
                .as_ref()
                .and_then(|widget| widget.clone().downcast::<gtk4::Button>().ok())
            {
                let body = body.clone();
                let info = info.clone();
                let spend = Rc::clone(&spend);
                let period_state = Rc::clone(period_state);
                let metric_state = Rc::clone(metric_state);
                let metric_button = metric_button.clone();
                button.connect_clicked(move |_| {
                    metric_state.set(metric);
                    metric_button.set_label(metric.label());
                    render_selected_body(&body, &info, &spend, period_state.get(), metric);
                    metric_button.popdown();
                });
            }
            child = child.and_then(|widget| widget.next_sibling());
        }
    }

    Some(card)
}

fn build_metric_picker() -> gtk4::MenuButton {
    let menu = gtk4::MenuButton::new();
    menu.add_css_class("flat");
    let popover = gtk4::Popover::new();
    let choices = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    choices.set_margin_top(6);
    choices.set_margin_bottom(6);
    choices.set_margin_start(6);
    choices.set_margin_end(6);
    for (_, label) in TotalSpendMetric::ALL {
        let button = gtk4::Button::with_label(label);
        button.add_css_class("flat");
        button.set_halign(gtk4::Align::Fill);
        choices.append(&button);
    }
    popover.set_child(Some(&choices));
    menu.set_popover(Some(&popover));
    menu
}

fn has_any_period_data(spend: &SpendEnvelope) -> bool {
    SpendPeriodKind::ALL
        .iter()
        .filter_map(|(kind, _)| kind.period(spend))
        .any(|period| !period.providers.is_empty())
}

fn update_segment_styles(buttons: &[(SpendPeriodKind, gtk4::Button)], selected: SpendPeriodKind) {
    for (kind, button) in buttons {
        if *kind == selected {
            button.add_css_class("selected");
        } else {
            button.remove_css_class("selected");
        }
    }
}

fn render_selected_body(
    body: &gtk4::Box,
    info: &gtk4::Image,
    spend: &SpendEnvelope,
    selected: SpendPeriodKind,
    metric: TotalSpendMetric,
) {
    clear_box(body);
    let Some(period) = selected.period(spend) else {
        info.set_visible(false);
        body.append(&empty_state());
        return;
    };
    let projection = project(period, metric);
    if projection.providers.is_empty() || projection.ring_total <= 0.0 {
        info.set_visible(false);
        body.append(&empty_state());
        return;
    }

    info.set_visible(projection.estimated);
    let content = gtk4::Box::new(gtk4::Orientation::Horizontal, 20);
    content.set_valign(gtk4::Align::Center);
    content.append(&build_ring(&projection));
    content.append(&build_legend(&projection));
    body.append(&content);
}

fn build_ring(projection: &Projection<'_>) -> gtk4::Overlay {
    let amounts = projection
        .providers
        .iter()
        .filter_map(|provider| {
            projection
                .metric
                .display_amount(provider)
                .map(|amount| (provider.provider_id.clone(), amount))
        })
        .collect::<Vec<_>>();
    let arcs = compute_ring_arcs(&amounts, projection.ring_total);
    let overlay = gtk4::Overlay::new();
    overlay.set_child(Some(&build_donut(&arcs)));
    overlay.set_halign(gtk4::Align::Center);
    overlay.set_valign(gtk4::Align::Center);

    let (primary, unit) = ring_center_text(projection.metric, projection.center_value);
    let center = gtk4::Box::new(gtk4::Orientation::Vertical, 1);
    center.set_halign(gtk4::Align::Center);
    center.set_valign(gtk4::Align::Center);
    let amount = gtk4::Label::new(Some(&primary));
    amount.add_css_class("heading");
    amount.set_max_width_chars(8);
    amount.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    center.append(&amount);
    let note = gtk4::Label::new(Some(unit));
    note.add_css_class("caption");
    note.add_css_class("dim-label");
    center.append(&note);
    overlay.add_overlay(&center);

    let tooltip = if projection.estimated {
        format!(
            "{} · {ESTIMATE_TOOLTIP}",
            legend_value(projection.metric, projection.center_value)
        )
    } else {
        legend_value(projection.metric, projection.center_value)
    };
    overlay.set_tooltip_text(Some(&tooltip));
    overlay
}

fn ring_center_text(metric: TotalSpendMetric, value: f64) -> (String, &'static str) {
    match metric {
        TotalSpendMetric::Cost => (format_compact_dollars(value), "dollars"),
        TotalSpendMetric::Tokens => format_scaled_tokens(value),
        TotalSpendMetric::CostPerMtok => (format_compact_dollars(value), "MTok"),
    }
}

fn build_legend(projection: &Projection<'_>) -> gtk4::Box {
    let legend = gtk4::Box::new(gtk4::Orientation::Vertical, 7);
    legend.set_hexpand(true);
    for provider in &projection.providers {
        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 7);
        row.append(&build_legend_dot(&provider.provider_id));
        let name = gtk4::Label::new(Some(&provider.display_name));
        name.set_hexpand(true);
        name.set_halign(gtk4::Align::Start);
        name.set_xalign(0.0);
        name.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        row.append(&name);
        let value = projection
            .metric
            .display_amount(provider)
            .map(|value| legend_value(projection.metric, value))
            .unwrap_or_else(|| "No data".to_owned());
        let amount = gtk4::Label::new(Some(&value));
        amount.add_css_class("dim-label");
        amount.set_halign(gtk4::Align::End);
        amount.set_xalign(1.0);
        row.append(&amount);
        legend.append(&row);
    }
    legend
}

fn legend_value(metric: TotalSpendMetric, value: f64) -> String {
    match metric {
        TotalSpendMetric::Tokens => format_compact_tokens(value),
        TotalSpendMetric::Cost | TotalSpendMetric::CostPerMtok => format_full_dollars(value),
    }
}

fn build_legend_dot(provider_id: &str) -> gtk4::DrawingArea {
    let dot = gtk4::DrawingArea::new();
    dot.set_content_width(9);
    dot.set_content_height(9);
    dot.set_size_request(9, 9);
    let provider_id = provider_id.to_owned();
    dot.set_draw_func(move |_, context, width, height| {
        let color = provider_color(&provider_id);
        context.set_source_rgba(
            f64::from(color.red()),
            f64::from(color.green()),
            f64::from(color.blue()),
            f64::from(color.alpha()),
        );
        let radius = f64::from(width.min(height).max(0)) / 2.0;
        context.arc(
            f64::from(width) / 2.0,
            f64::from(height) / 2.0,
            radius,
            0.0,
            std::f64::consts::TAU,
        );
        if let Err(error) = context.fill() {
            eprintln!("Could not draw Total Spend legend dot: {error}");
        }
    });
    dot
}

fn empty_state() -> gtk4::Label {
    let message = gtk4::Label::new(Some("No spend data for this period."));
    message.add_css_class("caption");
    message.add_css_class("dim-label");
    message.set_margin_top(18);
    message.set_margin_bottom(18);
    message
}

fn clear_box(container: &gtk4::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

#[cfg(test)]
mod tests {
    use super::{ring_center_text, TotalSpendMetric};

    #[test]
    fn ring_center_text_tracks_metric_units() {
        assert_eq!(
            ring_center_text(TotalSpendMetric::Cost, 25.9),
            ("$26".to_owned(), "dollars")
        );
        assert_eq!(
            ring_center_text(TotalSpendMetric::Tokens, 16_900_000.0),
            ("16.9".to_owned(), "million")
        );
        assert_eq!(
            ring_center_text(TotalSpendMetric::CostPerMtok, 3.5),
            ("$4".to_owned(), "MTok")
        );
    }
}
