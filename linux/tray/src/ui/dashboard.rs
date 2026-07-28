use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::collections::HashMap;
use std::rc::Rc;

use gtk4::prelude::*;
use libadwaita::prelude::*;

use crate::model::{LimitsEnvelope, ProviderError, ProviderLimits};
use crate::settings::TraySettings;

use super::provider_card::{build_provider_group, install_css, ExpansionState};
use super::total_spend::{
    build_total_spend_card, install_css as install_total_spend_css, SpendPeriodKind,
    SpendPeriodState,
};

pub struct Dashboard {
    window: libadwaita::ApplicationWindow,
    content: gtk4::Box,
    expansion_state: ExpansionState,
    spend_period_state: SpendPeriodState,
}

impl Dashboard {
    pub fn new(app: &libadwaita::Application) -> Self {
        let window = libadwaita::ApplicationWindow::builder()
            .application(app)
            .title("OpenUsage")
            .default_width(520)
            .default_height(680)
            .build();
        install_css(&gtk4::prelude::WidgetExt::display(&window));
        install_total_spend_css(&gtk4::prelude::WidgetExt::display(&window));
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

        let menu = gio::Menu::new();
        menu.append(Some("Settings"), Some("app.settings"));
        let menu_button = gtk4::MenuButton::new();
        menu_button.set_icon_name("open-menu-symbolic");
        menu_button.set_menu_model(Some(&menu));
        header.pack_end(&menu_button);
        toolbar.add_top_bar(&header);

        let content = gtk4::Box::new(gtk4::Orientation::Vertical, 18);
        content.set_margin_top(18);
        content.set_margin_bottom(18);
        content.set_margin_start(18);
        content.set_margin_end(18);
        let scroller = gtk4::ScrolledWindow::new();
        scroller.set_child(Some(&content));
        toolbar.set_content(Some(&scroller));
        window.set_content(Some(&toolbar));

        let dashboard = Self {
            window,
            content,
            expansion_state: Rc::new(RefCell::new(HashMap::new())),
            spend_period_state: Rc::new(Cell::new(SpendPeriodKind::Today)),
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

        if let Some(spend) = envelope.spend.as_ref() {
            if let Some(card) = build_total_spend_card(spend, &self.spend_period_state) {
                self.content.append(&card);
            }
        }

        for (provider_id, provider) in ordered_providers(&envelope.providers) {
            if settings.provider_enabled(provider_id) {
                self.content.append(&build_provider_group(
                    provider_id,
                    provider,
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
    use super::error_group_title;
    use crate::model::ProviderError;

    #[test]
    fn error_group_title_prefers_provider_display_name() {
        let error = ProviderError {
            provider_id: "opencode".to_owned(),
            display_name: Some("OpenCode".to_owned()),
            message: "Not configured".to_owned(),
        };

        assert_eq!(error_group_title(&error), "OpenCode");
    }

    #[test]
    fn error_group_title_honestly_falls_back_to_title_casing() {
        let error = ProviderError {
            provider_id: "opencode".to_owned(),
            display_name: None,
            message: "Not configured".to_owned(),
        };

        assert_eq!(error_group_title(&error), "Opencode");
    }
}
