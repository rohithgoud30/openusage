use gtk4::prelude::*;

use crate::model::{SpendEnvelope, SpendPeriod, SpendProviderAmount};

use super::total_spend::{format_compact_tokens, format_row_dollars, SpendPeriodKind};

const PERIODS: [(SpendPeriodKind, &str); 3] = [
    (SpendPeriodKind::Today, "Today"),
    (SpendPeriodKind::Yesterday, "Yesterday"),
    (SpendPeriodKind::Last30Days, "Last 30 Days"),
];

pub(super) fn append_spend_rows(
    card: &gtk4::Box,
    provider_id: &str,
    spend: &SpendEnvelope,
    mut needs_separator: bool,
) {
    for (kind, label) in PERIODS {
        if needs_separator {
            card.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
        }
        card.append(&build_spend_row(
            label,
            spend_row_value(kind.period(spend), provider_id),
        ));
        needs_separator = true;
    }
}

fn build_spend_row(label: &str, value: String) -> gtk4::Box {
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    row.add_css_class("provider-unbounded-row");

    let title = gtk4::Label::new(Some(label));
    title.add_css_class("heading");
    title.set_hexpand(true);
    title.set_halign(gtk4::Align::Start);
    title.set_xalign(0.0);
    row.append(&title);

    let value = gtk4::Label::new(Some(&value));
    value.set_halign(gtk4::Align::End);
    value.set_xalign(1.0);
    row.append(&value);
    row
}

fn spend_row_value(period: Option<&SpendPeriod>, provider_id: &str) -> String {
    period
        .and_then(|period| {
            period
                .providers
                .iter()
                .find(|provider| provider.provider_id == provider_id)
        })
        .and_then(format_provider_spend)
        .unwrap_or_else(|| "No data".to_owned())
}

fn format_provider_spend(provider: &SpendProviderAmount) -> Option<String> {
    if !provider.amount_usd.is_finite() || !provider.tokens.is_finite() {
        return None;
    }
    Some(format!(
        "{} · {} tokens",
        format_row_dollars(provider.amount_usd),
        format_compact_tokens(provider.tokens)
    ))
}

#[cfg(test)]
mod tests {
    use super::spend_row_value;
    use crate::model::{SpendPeriod, SpendProviderAmount};

    fn provider(id: &str, amount: f64, tokens: f64) -> SpendProviderAmount {
        SpendProviderAmount {
            provider_id: id.to_owned(),
            display_name: id.to_owned(),
            amount_usd: amount,
            tokens,
            estimated: false,
        }
    }

    #[test]
    fn joins_each_period_by_provider_without_inventing_zeroes() {
        let today = SpendPeriod {
            total_usd: 2.0,
            providers: vec![provider("claude", 2.0, 1_500.0)],
        };
        assert_eq!(
            spend_row_value(Some(&today), "claude"),
            "$2.00 · 1.5K tokens"
        );
        assert_eq!(spend_row_value(Some(&today), "codex"), "No data");
        assert_eq!(spend_row_value(None, "claude"), "No data");
    }

    #[test]
    fn present_zero_values_remain_real_data() {
        let period = SpendPeriod {
            total_usd: 0.0,
            providers: vec![
                provider("zero", 0.0, 0.0),
                provider("tokens", 0.0, 420.0),
                provider("cost", 4.0, 0.0),
            ],
        };
        assert_eq!(spend_row_value(Some(&period), "zero"), "$0.00 · 0 tokens");
        assert_eq!(
            spend_row_value(Some(&period), "tokens"),
            "$0.00 · 420 tokens"
        );
        assert_eq!(spend_row_value(Some(&period), "cost"), "$4.00 · 0 tokens");
    }

    #[test]
    fn non_finite_wire_values_are_no_data() {
        let period = SpendPeriod {
            total_usd: 0.0,
            providers: vec![provider("bad", f64::NAN, 10.0)],
        };
        assert_eq!(spend_row_value(Some(&period), "bad"), "No data");
    }
}
