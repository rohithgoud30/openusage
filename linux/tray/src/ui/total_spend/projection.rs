use std::cmp::Ordering;

use crate::model::{SpendPeriod, SpendProviderAmount};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TotalSpendMetric {
    Cost,
    CostPerMtok,
    Tokens,
}

impl TotalSpendMetric {
    pub(super) const ALL: [(Self, &'static str); 3] = [
        (Self::Cost, "Cost"),
        (Self::CostPerMtok, "Cost per MTok"),
        (Self::Tokens, "Tokens"),
    ];

    pub(super) fn label(self) -> &'static str {
        Self::ALL
            .iter()
            .find_map(|(metric, label)| (*metric == self).then_some(*label))
            .unwrap_or("Cost")
    }

    pub(super) fn display_amount(self, provider: &SpendProviderAmount) -> Option<f64> {
        match self {
            Self::Cost => positive_finite(provider.amount_usd),
            Self::Tokens => positive_finite(provider.tokens),
            Self::CostPerMtok => {
                let amount = positive_finite(provider.amount_usd)?;
                let tokens = positive_finite(provider.tokens)?;
                positive_finite(amount / tokens * 1_000_000.0)
            }
        }
    }
}

#[derive(Debug)]
pub(super) struct Projection<'a> {
    pub(super) metric: TotalSpendMetric,
    pub(super) providers: Vec<&'a SpendProviderAmount>,
    pub(super) center_value: f64,
    pub(super) ring_total: f64,
    pub(super) estimated: bool,
}

pub(super) fn project(period: &SpendPeriod, metric: TotalSpendMetric) -> Projection<'_> {
    let mut providers = period
        .providers
        .iter()
        .filter(|provider| metric.display_amount(provider).is_some())
        .collect::<Vec<_>>();
    providers.sort_by(|left, right| {
        let left_amount = metric.display_amount(left).unwrap_or_default();
        let right_amount = metric.display_amount(right).unwrap_or_default();
        right_amount
            .total_cmp(&left_amount)
            .then_with(|| compare_names(&left.display_name, &right.display_name))
            .then_with(|| left.provider_id.cmp(&right.provider_id))
    });
    let ring_total = providers
        .iter()
        .filter_map(|provider| metric.display_amount(provider))
        .sum();
    let center_value = match metric {
        TotalSpendMetric::Cost => providers.iter().map(|provider| provider.amount_usd).sum(),
        TotalSpendMetric::Tokens => providers.iter().map(|provider| provider.tokens).sum(),
        TotalSpendMetric::CostPerMtok => {
            let usd = providers
                .iter()
                .map(|provider| provider.amount_usd)
                .sum::<f64>();
            let tokens = providers
                .iter()
                .map(|provider| provider.tokens)
                .sum::<f64>();
            if tokens > 0.0 {
                usd / tokens * 1_000_000.0
            } else {
                0.0
            }
        }
    };
    let estimated = providers.iter().any(|provider| provider.estimated);
    Projection {
        metric,
        providers,
        center_value,
        ring_total,
        estimated,
    }
}

fn positive_finite(value: f64) -> Option<f64> {
    (value.is_finite() && value > 0.0).then_some(value)
}

fn compare_names(left: &str, right: &str) -> Ordering {
    left.to_lowercase()
        .cmp(&right.to_lowercase())
        .then_with(|| left.cmp(right))
}

#[cfg(test)]
mod tests {
    use super::{project, TotalSpendMetric};
    use crate::model::{SpendPeriod, SpendProviderAmount};

    fn provider(id: &str, name: &str, amount: f64, tokens: f64) -> SpendProviderAmount {
        SpendProviderAmount {
            provider_id: id.to_owned(),
            display_name: name.to_owned(),
            amount_usd: amount,
            tokens,
            estimated: true,
        }
    }

    #[test]
    fn ranks_each_metric_with_case_insensitive_name_ties() {
        let period = SpendPeriod {
            total_usd: 5.0,
            providers: vec![
                provider("z", "zeta", 1.0, 4_000_000.0),
                provider("b", "Beta", 2.0, 1_000_000.0),
                provider("a", "alpha", 2.0, 1_000_000.0),
            ],
        };
        let cost = project(&period, TotalSpendMetric::Cost);
        assert_eq!(
            cost.providers
                .iter()
                .map(|provider| provider.provider_id.as_str())
                .collect::<Vec<_>>(),
            vec!["a", "b", "z"]
        );
        let tokens = project(&period, TotalSpendMetric::Tokens);
        assert_eq!(
            tokens
                .providers
                .iter()
                .map(|provider| provider.provider_id.as_str())
                .collect::<Vec<_>>(),
            vec!["z", "a", "b"]
        );
    }

    #[test]
    fn cost_per_mtok_is_weighted_and_guards_zero_tokens() {
        let period = SpendPeriod {
            total_usd: 3.0,
            providers: vec![
                provider("valid", "Valid", 2.0, 1_000_000.0),
                provider("zero", "Zero", 1.0, 0.0),
            ],
        };
        let projection = project(&period, TotalSpendMetric::CostPerMtok);
        assert_eq!(projection.providers.len(), 1);
        assert_eq!(projection.center_value, 2.0);

        let empty = SpendPeriod {
            total_usd: 1.0,
            providers: vec![provider("zero", "Zero", 1.0, 0.0)],
        };
        assert_eq!(
            project(&empty, TotalSpendMetric::CostPerMtok).center_value,
            0.0
        );
    }
}
