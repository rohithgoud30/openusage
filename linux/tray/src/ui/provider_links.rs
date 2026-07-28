use gtk4::prelude::*;

use crate::model::ProviderLink;

pub(super) fn build_provider_link_buttons(links: &[ProviderLink]) -> Option<gtk4::Box> {
    if links.is_empty() {
        return None;
    }

    let buttons = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    buttons.set_halign(gtk4::Align::End);
    for (link, button_label) in links.iter().zip(provider_link_button_labels(links)) {
        let button = gtk4::Button::with_label(&button_label);
        let link_label = link.label.clone();
        let uri = link.url.clone();
        button.connect_clicked(move |_| {
            if let Err(error) =
                gio::AppInfo::launch_default_for_uri(&uri, None::<&gio::AppLaunchContext>)
            {
                eprintln!("Could not open provider link {link_label:?} ({uri}): {error}");
            }
        });
        buttons.append(&button);
    }
    Some(buttons)
}

fn provider_link_button_labels(links: &[ProviderLink]) -> Vec<String> {
    links
        .iter()
        .map(|link| format!("{} ↗", link.label))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::provider_link_button_labels;
    use crate::model::ProviderLink;

    #[test]
    fn no_links_produce_no_button_labels() {
        assert!(provider_link_button_labels(&[]).is_empty());
    }

    #[test]
    fn one_link_preserves_its_label() {
        assert_eq!(
            provider_link_button_labels(&[link("Dashboard")]),
            ["Dashboard ↗"]
        );
    }

    #[test]
    fn many_links_preserve_count_labels_and_order() {
        assert_eq!(
            provider_link_button_labels(&[
                link("Status"),
                link("Activity"),
                link("Credits"),
                link("Dashboard"),
            ]),
            ["Status ↗", "Activity ↗", "Credits ↗", "Dashboard ↗"]
        );
    }

    fn link(label: &str) -> ProviderLink {
        ProviderLink {
            label: label.to_owned(),
            url: format!("https://example.com/{label}"),
        }
    }
}
