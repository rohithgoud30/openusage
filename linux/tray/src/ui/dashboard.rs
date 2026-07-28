use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::collections::HashMap;
use std::rc::Rc;

use gtk4::prelude::*;
use libadwaita::prelude::*;

use crate::model::{LimitsEnvelope, ProviderError, ProviderLimits};
use crate::rfc3339::parse_rfc3339_utc;
use crate::settings::{Density, TraySettings};

use super::appearance;
use super::provider_card::{build_provider_group, install_css, ExpansionState};
use super::provider_links::build_provider_link_buttons;
use super::total_spend::{
    build_total_spend_card, install_css as install_total_spend_css, SpendPeriodKind,
    SpendPeriodState, TotalSpendMetric, TotalSpendMetricState,
};

pub struct Dashboard {
    window: libadwaita::ApplicationWindow,
    content: gtk4::Box,
    expansion_state: ExpansionState,
    spend_period_state: SpendPeriodState,
    spend_metric_state: TotalSpendMetricState,
    footer_status: gtk4::Label,
}

impl Dashboard {
    pub fn new(app: &libadwaita::Application, settings: &TraySettings) -> Self {
        let window = libadwaita::ApplicationWindow::builder()
            .application(app)
            .title("OpenUsage")
            .default_width(520)
            .default_height(680)
            .build();
        install_css(&gtk4::prelude::WidgetExt::display(&window));
        install_total_spend_css(&gtk4::prelude::WidgetExt::display(&window));
        appearance::apply(settings, &gtk4::prelude::WidgetExt::display(&window));
        window.connect_close_request(|window| {
            window.set_visible(false);
            glib::Propagation::Stop
        });

        let toolbar = libadwaita::ToolbarView::new();
        let header = libadwaita::HeaderBar::new();
        let refresh = gtk4::Button::from_icon_name("view-refresh-symbolic");
        refresh.connect_clicked(|button| {
            if let Err(error) = button.activate_action("app.refresh", None) {
                eprintln!("Could not activate refresh action: {error}");
            }
        });
        header.pack_start(&refresh);

        toolbar.add_top_bar(&header);

        let content = gtk4::Box::new(gtk4::Orientation::Vertical, 18);
        content.set_margin_top(18);
        content.set_margin_bottom(18);
        content.set_margin_start(18);
        content.set_margin_end(18);
        let scroller = gtk4::ScrolledWindow::new();
        scroller.set_child(Some(&content));
        toolbar.set_content(Some(&scroller));

        let footer = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
        footer.set_margin_top(8);
        footer.set_margin_bottom(8);
        footer.set_margin_start(14);
        footer.set_margin_end(14);
        let identity = gtk4::Box::new(gtk4::Orientation::Vertical, 1);
        identity.set_hexpand(true);
        let version = gtk4::Label::new(Some(&format!("OpenUsage {}", env!("CARGO_PKG_VERSION"))));
        version.set_halign(gtk4::Align::Start);
        version.set_xalign(0.0);
        identity.append(&version);
        let footer_status = gtk4::Label::new(Some("Next update unavailable"));
        footer_status.add_css_class("caption");
        footer_status.add_css_class("dim-label");
        footer_status.set_halign(gtk4::Align::Start);
        footer_status.set_xalign(0.0);
        identity.append(&footer_status);
        footer.append(&identity);

        let options_menu = gio::Menu::new();
        options_menu.append(Some("Customize"), Some("app.customize"));
        options_menu.append(Some("Settings"), Some("app.settings"));
        let account = gio::Menu::new();
        account.append(Some("About"), Some("app.about"));
        account.append(Some("Quit"), Some("app.quit"));
        options_menu.append_section(None, &account);
        let options = gtk4::MenuButton::new();
        options.set_label("Options");
        options.set_menu_model(Some(&options_menu));
        options.set_valign(gtk4::Align::Center);
        footer.append(&options);
        toolbar.add_bottom_bar(&footer);
        window.set_content(Some(&toolbar));

        let dashboard = Self {
            window,
            content,
            expansion_state: Rc::new(RefCell::new(HashMap::new())),
            spend_period_state: Rc::new(Cell::new(SpendPeriodKind::Today)),
            spend_metric_state: Rc::new(Cell::new(TotalSpendMetric::Cost)),
            footer_status,
        };
        dashboard.render_loading();
        dashboard
    }

    pub fn toggle(&self) {
        if self.window.is_visible() {
            self.window.set_visible(false);
        } else {
            self.window.present();
        }
    }

    pub fn present(&self) {
        self.window.present();
    }

    pub fn render(
        &self,
        envelope: Option<&LimitsEnvelope>,
        settings: &TraySettings,
        hard_error: Option<&str>,
    ) {
        let (top_padding, section_spacing) = match settings.density {
            Density::Compact => (10, 8),
            Density::Comfortable => (14, 14),
        };
        self.content.set_margin_top(top_padding);
        self.content.set_margin_bottom(top_padding);
        self.content.set_spacing(section_spacing);
        clear_box(&self.content);
        if let Some(error) = hard_error {
            let group = libadwaita::PreferencesGroup::builder()
                .title("Refresh Error")
                .build();
            let row = libadwaita::ActionRow::builder()
                .title("OpenUsage CLI")
                .subtitle(error)
                .build();
            row.add_css_class("error");
            group.add(&row);
            self.content.append(&group);
        }

        let Some(envelope) = envelope else {
            if hard_error.is_none() {
                self.render_loading();
            }
            return;
        };

        if settings.show_total_spend {
            if let Some(card) = envelope.spend.as_ref().and_then(|spend| {
                build_total_spend_card(spend, &self.spend_period_state, &self.spend_metric_state)
            }) {
                self.content.append(&card);
            }
        }

        for (provider_id, provider) in ordered_providers(&envelope.providers) {
            if settings.provider_enabled(provider_id) {
                self.content.append(&build_provider_group(
                    provider_id,
                    provider,
                    envelope.spend.as_ref(),
                    settings,
                    &self.expansion_state,
                ));
            }
        }

        for error in &envelope.errors {
            if !settings.provider_enabled(&error.provider_id) {
                continue;
            }
            let group = libadwaita::PreferencesGroup::builder()
                .title(error_group_title(error))
                .build();
            let row = libadwaita::ActionRow::builder()
                .title("Unavailable")
                .subtitle(&error.message)
                .build();
            if let Some(buttons) = build_provider_link_buttons(&error.links) {
                buttons.set_valign(gtk4::Align::Center);
                row.add_suffix(&buttons);
            }
            group.add(&row);
            self.content.append(&group);
        }
    }

    fn render_loading(&self) {
        let status = gtk4::Label::new(Some("Refreshing usage data…"));
        status.add_css_class("dim-label");
        status.set_margin_top(24);
        self.content.append(&status);
    }

    pub fn update_footer(&self, envelope: Option<&LimitsEnvelope>, refresh_in_flight: bool) {
        let text = if refresh_in_flight {
            "Updating…".to_owned()
        } else {
            envelope
                .and_then(soonest_provider_expiry)
                .map(|expiry| format_next_update(expiry, now_epoch_seconds()))
                .unwrap_or_else(|| "Next update unavailable".to_owned())
        };
        self.footer_status.set_label(&text);
    }
}

fn soonest_provider_expiry(envelope: &LimitsEnvelope) -> Option<i64> {
    envelope
        .providers
        .values()
        .filter_map(|provider| match parse_rfc3339_utc(&provider.expires_at) {
            Ok(expiry) => Some(expiry),
            Err(error) => {
                eprintln!(
                    "Could not parse provider expiry {:?}: {error:#}",
                    provider.expires_at
                );
                None
            }
        })
        .min()
}

fn format_next_update(expiry: i64, now: i64) -> String {
    let remaining = expiry.saturating_sub(now).max(0);
    if remaining >= 60 {
        format!("Next update in {}m", remaining.saturating_add(59) / 60)
    } else {
        format!("Next update in {remaining}s")
    }
}

fn now_epoch_seconds() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};

    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(duration) => i64::try_from(duration.as_secs()).unwrap_or(i64::MAX),
        Err(_) => 0,
    }
}

fn ordered_providers(providers: &BTreeMap<String, ProviderLimits>) -> Vec<(&str, &ProviderLimits)> {
    let mut providers = providers
        .iter()
        .map(|(id, provider)| (id.as_str(), provider))
        .collect::<Vec<_>>();
    providers.sort_by(|(left, _), (right, _)| {
        provider_rank(left)
            .cmp(&provider_rank(right))
            .then_with(|| left.cmp(right))
    });
    providers
}

fn provider_rank(provider_id: &str) -> usize {
    match provider_id {
        "claude" => 0,
        "codex" => 1,
        "grok" => 2,
        "opencode" => 3,
        _ => 4,
    }
}

fn error_group_title(error: &ProviderError) -> String {
    error
        .display_name
        .clone()
        .unwrap_or_else(|| display_provider_id(&error.provider_id))
}

fn display_provider_id(provider_id: &str) -> String {
    let mut characters = provider_id.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => "Unknown Provider".to_owned(),
    }
}

fn clear_box(container: &gtk4::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

#[cfg(test)]
mod tests {
    use super::{error_group_title, format_next_update, soonest_provider_expiry};
    use crate::model::{LimitsEnvelope, ProviderError};

    #[test]
    fn error_group_title_prefers_provider_display_name() {
        let error = ProviderError {
            provider_id: "opencode".to_owned(),
            display_name: Some("OpenCode".to_owned()),
            message: "Not configured".to_owned(),
            links: Vec::new(),
        };

        assert_eq!(error_group_title(&error), "OpenCode");
    }

    #[test]
    fn error_group_title_honestly_falls_back_to_title_casing() {
        let error = ProviderError {
            provider_id: "opencode".to_owned(),
            display_name: None,
            message: "Not configured".to_owned(),
            links: Vec::new(),
        };

        assert_eq!(error_group_title(&error), "Opencode");
    }

    #[test]
    fn footer_uses_soonest_provider_expiry_and_ceil_minutes() {
        let envelope: LimitsEnvelope =
            serde_json::from_str(include_str!("../../tests/fixtures/limits.json"))
                .unwrap_or_else(|error| panic!("fixture must parse: {error}"));
        assert_eq!(soonest_provider_expiry(&envelope), Some(1_785_182_400));
        assert_eq!(format_next_update(10_000 + 61, 10_000), "Next update in 2m");
        assert_eq!(
            format_next_update(10_000 + 59, 10_000),
            "Next update in 59s"
        );
        assert_eq!(format_next_update(9_000, 10_000), "Next update in 0s");
    }
}
