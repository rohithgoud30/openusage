mod format;
mod palette;
mod ring;

use std::cell::Cell;
use std::cmp::Ordering;
use std::rc::Rc;

use gtk4::gdk;
use gtk4::prelude::*;

use crate::model::{SpendEnvelope, SpendPeriod, SpendProviderAmount};

use self::format::{format_compact_dollars, format_full_dollars};
use self::palette::provider_color;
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

impl SpendPeriodKind {
    const ALL: [(Self, &'static str); 3] = [
        (Self::Today, "Today"),
        (Self::Yesterday, "Yesterday"),
        (Self::Last30Days, "30 Days"),
    ];

    fn period(self, spend: &SpendEnvelope) -> Option<&SpendPeriod> {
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
) -> Option<gtk4::Box> {
    if !has_any_period_data(spend) {
        return None;
    }

    let card = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    card.add_css_class("card");
    card.add_css_class("total-spend-card");

    let header = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    let title = gtk4::Label::new(Some("Total Spend"));
    title.add_css_class("heading");
    title.set_xalign(0.0);
    header.append(&title);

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
    render_selected_body(&body, &info, &spend, period_state.get());
    for (kind, button) in &buttons {
        let selected_kind = *kind;
        let buttons = buttons.clone();
        let body = body.clone();
        let info = info.clone();
        let spend = Rc::clone(&spend);
        let period_state = Rc::clone(period_state);
        button.connect_clicked(move |_| {
            period_state.set(selected_kind);
            update_segment_styles(&buttons, selected_kind);
            render_selected_body(&body, &info, &spend, selected_kind);
        });
    }

    Some(card)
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
) {
    clear_box(body);
    let Some(period) = selected.period(spend) else {
        info.set_visible(false);
        body.append(&empty_state());
        return;
    };
    let ranked = ranked_cost_providers(period);
    if ranked.is_empty() || !period.total_usd.is_finite() || period.total_usd <= 0.0 {
        info.set_visible(false);
        body.append(&empty_state());
        return;
    }

    let estimated = ranked.iter().any(|provider| provider.estimated);
    info.set_visible(estimated);

    let content = gtk4::Box::new(gtk4::Orientation::Horizontal, 20);
    content.set_valign(gtk4::Align::Center);
    content.append(&build_ring(&ranked, period.total_usd, estimated));
    content.append(&build_legend(&ranked));
    body.append(&content);
}

fn ranked_cost_providers(period: &SpendPeriod) -> Vec<&SpendProviderAmount> {
    let mut providers = period
        .providers
        .iter()
        .filter(|provider| provider.amount_usd.is_finite() && provider.amount_usd > 0.0)
        .collect::<Vec<_>>();
    providers.sort_by(|left, right| {
        right
            .amount_usd
            .total_cmp(&left.amount_usd)
            .then_with(|| compare_names(&left.display_name, &right.display_name))
            .then_with(|| left.provider_id.cmp(&right.provider_id))
    });
    providers
}

fn compare_names(left: &str, right: &str) -> Ordering {
    left.to_lowercase()
        .cmp(&right.to_lowercase())
        .then_with(|| left.cmp(right))
}

fn build_ring(
    providers: &[&SpendProviderAmount],
    total_usd: f64,
    estimated: bool,
) -> gtk4::Overlay {
    let amounts = providers
        .iter()
        .map(|provider| (provider.provider_id.clone(), provider.amount_usd))
        .collect::<Vec<_>>();
    let arcs = compute_ring_arcs(&amounts, total_usd);
    let overlay = gtk4::Overlay::new();
    overlay.set_child(Some(&build_donut(&arcs)));
    overlay.set_halign(gtk4::Align::Center);
    overlay.set_valign(gtk4::Align::Center);

    let center = gtk4::Box::new(gtk4::Orientation::Vertical, 1);
    center.set_halign(gtk4::Align::Center);
    center.set_valign(gtk4::Align::Center);
    let amount = gtk4::Label::new(Some(&format_compact_dollars(total_usd)));
    amount.add_css_class("heading");
    amount.set_max_width_chars(8);
    amount.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    center.append(&amount);
    if estimated {
        let note = gtk4::Label::new(Some("estimated"));
        note.add_css_class("caption");
        note.add_css_class("dim-label");
        center.append(&note);
    }
    overlay.add_overlay(&center);

    let tooltip = if estimated {
        format!("{} · {ESTIMATE_TOOLTIP}", format_full_dollars(total_usd))
    } else {
        format_full_dollars(total_usd)
    };
    overlay.set_tooltip_text(Some(&tooltip));
    overlay
}

fn build_legend(providers: &[&SpendProviderAmount]) -> gtk4::Box {
    let legend = gtk4::Box::new(gtk4::Orientation::Vertical, 7);
    legend.set_hexpand(true);
    for provider in providers {
        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 7);
        row.append(&build_legend_dot(&provider.provider_id));

        let name = gtk4::Label::new(Some(&provider.display_name));
        name.set_hexpand(true);
        name.set_halign(gtk4::Align::Start);
        name.set_xalign(0.0);
        name.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        row.append(&name);

        let amount = gtk4::Label::new(Some(&format_full_dollars(provider.amount_usd)));
        amount.add_css_class("dim-label");
        amount.set_halign(gtk4::Align::End);
        amount.set_xalign(1.0);
        row.append(&amount);
        legend.append(&row);
    }
    legend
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
    use super::{compare_names, ranked_cost_providers};
    use crate::model::{SpendPeriod, SpendProviderAmount};

    fn provider(id: &str, name: &str, amount: f64) -> SpendProviderAmount {
        SpendProviderAmount {
            provider_id: id.to_owned(),
            display_name: name.to_owned(),
            amount_usd: amount,
            tokens: 1.0,
            estimated: true,
        }
    }

    #[test]
    fn ranks_by_amount_then_case_insensitive_name() {
        let period = SpendPeriod {
            total_usd: 5.0,
            providers: vec![
                provider("z", "zeta", 1.0),
                provider("b", "Beta", 2.0),
                provider("a", "alpha", 2.0),
            ],
        };
        let ranked = ranked_cost_providers(&period);
        assert_eq!(
            ranked
                .iter()
                .map(|provider| provider.provider_id.as_str())
                .collect::<Vec<_>>(),
            vec!["a", "b", "z"]
        );
        assert!(compare_names("alpha", "Beta").is_lt());
    }
}
