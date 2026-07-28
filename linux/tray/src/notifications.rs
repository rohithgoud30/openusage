use std::collections::{HashMap, HashSet};

use gio::{BusType, DBusCallFlags};
use glib::variant::ToVariant;

use crate::model::{LimitResource, LimitsEnvelope};
use crate::pace::{evaluate, PaceStatus};
use crate::rfc3339::parse_rfc3339_utc;
use crate::settings::TraySettings;
use crate::tray::display_key;

const NOTIFICATIONS_BUS: &str = "org.freedesktop.Notifications";
const NOTIFICATIONS_PATH: &str = "/org/freedesktop/Notifications";

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Milestone {
    AlmostOut,
    CuttingItClose,
    WillRunOut,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum PaceBucket {
    Healthy,
    Close,
    RunningOut,
    Level,
    NoData,
}

#[derive(Debug)]
struct Observation {
    reset_epoch: Option<i64>,
    bucket: PaceBucket,
    almost_out: bool,
    delivered: HashSet<Milestone>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuotaNotification {
    pub summary: String,
    pub body: String,
}

#[derive(Default)]
pub struct QuotaNotificationEvaluator {
    observations: HashMap<String, Observation>,
}

impl QuotaNotificationEvaluator {
    pub fn evaluate(
        &mut self,
        envelope: &LimitsEnvelope,
        settings: &TraySettings,
        now_epoch: i64,
    ) -> Vec<QuotaNotification> {
        let mut notifications = Vec::new();
        for (provider_id, provider) in &envelope.providers {
            if !settings.provider_enabled(provider_id) {
                continue;
            }
            for (metric_id, resource) in &provider.resources {
                let key = format!("{provider_id}.{metric_id}");
                let reset_epoch = resource.resets_at.as_deref().and_then(parse_reset_or_log);
                let bucket = pace_bucket(resource, reset_epoch, now_epoch);
                let almost_out = bucket != PaceBucket::NoData
                    && remaining_share(resource).is_some_and(|share| share < 0.10);
                let Some(previous) = self.observations.get_mut(&key) else {
                    self.observations.insert(
                        key,
                        Observation {
                            reset_epoch,
                            bucket,
                            almost_out,
                            delivered: HashSet::new(),
                        },
                    );
                    continue;
                };

                if reset_window_changed(previous.reset_epoch, reset_epoch) {
                    *previous = Observation {
                        reset_epoch,
                        bucket,
                        almost_out,
                        delivered: HashSet::new(),
                    };
                    continue;
                }

                let milestones = [
                    (
                        Milestone::AlmostOut,
                        settings.notify_almost_out && almost_out && !previous.almost_out,
                    ),
                    (
                        Milestone::CuttingItClose,
                        settings.notify_cutting_it_close
                            && bucket == PaceBucket::Close
                            && previous.bucket == PaceBucket::Healthy,
                    ),
                    (
                        Milestone::WillRunOut,
                        settings.notify_will_run_out
                            && bucket == PaceBucket::RunningOut
                            && previous.bucket != PaceBucket::RunningOut
                            && pace_verdict(previous.bucket),
                    ),
                ];
                for (milestone, crossed) in milestones {
                    if crossed && previous.delivered.insert(milestone) {
                        notifications.push(notification(
                            milestone,
                            &provider.display_name,
                            metric_id,
                        ));
                    }
                }
                previous.bucket = bucket;
                previous.almost_out = almost_out;
            }
        }
        notifications
    }
}

pub fn deliver(notification: &QuotaNotification) -> anyhow::Result<()> {
    let connection = gio::bus_get_sync(BusType::Session, gio::Cancellable::NONE)?;
    let actions = Vec::<String>::new();
    let hints = HashMap::<String, glib::Variant>::new();
    let parameters = (
        "OpenUsage",
        0_u32,
        "io.openusage.Tray",
        notification.summary.as_str(),
        notification.body.as_str(),
        actions,
        hints,
        10_000_i32,
    )
        .to_variant();
    connection.call_sync(
        Some(NOTIFICATIONS_BUS),
        NOTIFICATIONS_PATH,
        NOTIFICATIONS_BUS,
        "Notify",
        Some(&parameters),
        None,
        DBusCallFlags::NONE,
        2_000,
        gio::Cancellable::NONE,
    )?;
    Ok(())
}

fn notification(milestone: Milestone, provider_name: &str, metric_id: &str) -> QuotaNotification {
    let metric = display_key(metric_id);
    let (summary, detail) = match milestone {
        Milestone::AlmostOut => ("Almost out", "has less than 10% remaining"),
        Milestone::CuttingItClose => ("Cutting it close", "is approaching its limit"),
        Milestone::WillRunOut => ("Will run out", "is projected to run out before reset"),
    };
    QuotaNotification {
        summary: format!("{provider_name}: {summary}"),
        body: format!("{metric} {detail}."),
    }
}

fn pace_bucket(resource: &LimitResource, reset_epoch: Option<i64>, now_epoch: i64) -> PaceBucket {
    let Some(used) = resource.used else {
        return PaceBucket::NoData;
    };
    let Some(limit) = resource.limit else {
        return PaceBucket::Level;
    };
    let Some(reset_epoch) = reset_epoch else {
        return PaceBucket::Level;
    };
    let Some(window_seconds) = resource.window_seconds else {
        return PaceBucket::Level;
    };
    match evaluate(used, limit, reset_epoch, window_seconds, now_epoch) {
        Some(result) => match result.status {
            PaceStatus::Ahead => PaceBucket::Healthy,
            PaceStatus::OnTrack => PaceBucket::Close,
            PaceStatus::Behind => PaceBucket::RunningOut,
        },
        None => PaceBucket::Level,
    }
}

fn remaining_share(resource: &LimitResource) -> Option<f64> {
    let limit = resource.limit.filter(|limit| *limit > 0.0)?;
    let remaining = resource
        .remaining
        .or_else(|| resource.used.map(|used| limit - used))?;
    Some((remaining / limit).clamp(0.0, 1.0))
}

fn pace_verdict(bucket: PaceBucket) -> bool {
    matches!(
        bucket,
        PaceBucket::Healthy | PaceBucket::Close | PaceBucket::RunningOut
    )
}

fn reset_window_changed(previous: Option<i64>, current: Option<i64>) -> bool {
    match (previous, current) {
        (Some(previous), Some(current)) => current.saturating_sub(previous) > 1,
        (None, None) => false,
        _ => true,
    }
}

fn parse_reset_or_log(value: &str) -> Option<i64> {
    match parse_rfc3339_utc(value) {
        Ok(timestamp) => Some(timestamp),
        Err(error) => {
            eprintln!("Could not parse notification reset timestamp {value:?}: {error:#}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::QuotaNotificationEvaluator;
    use crate::model::LimitsEnvelope;
    use crate::settings::TraySettings;

    fn envelope(used: f64, reset: &str) -> LimitsEnvelope {
        serde_json::from_str(&format!(
            r#"{{
                "schema":"openusage.limits.v1",
                "generatedAt":"2026-07-28T00:00:00.000Z",
                "providers":{{
                    "claude":{{
                        "displayName":"Claude",
                        "plan":null,
                        "fetchedAt":"2026-07-28T00:00:00.000Z",
                        "expiresAt":"2026-07-28T00:05:00.000Z",
                        "stale":false,
                        "resources":{{
                            "session":{{
                                "kind":"consumption",
                                "unit":"percent",
                                "used":{used},
                                "limit":100.0,
                                "remaining":{},
                                "resetsAt":"{reset}",
                                "windowSeconds":1000.0
                            }}
                        }}
                    }}
                }},
                "errors":[]
            }}"#,
            100.0 - used
        ))
        .unwrap_or_else(|error| panic!("test envelope must parse: {error}"))
    }

    #[test]
    fn primes_then_fires_edges_once_per_reset_window() {
        let mut evaluator = QuotaNotificationEvaluator::default();
        let settings = TraySettings {
            notify_almost_out: true,
            notify_cutting_it_close: true,
            notify_will_run_out: true,
            ..TraySettings::default()
        };
        let reset = "1970-01-01T02:46:40.000Z";
        assert!(evaluator
            .evaluate(&envelope(40.0, reset), &settings, 9_500)
            .is_empty());
        assert_eq!(
            evaluator
                .evaluate(&envelope(48.0, reset), &settings, 9_500)
                .len(),
            1
        );
        assert_eq!(
            evaluator
                .evaluate(&envelope(91.0, reset), &settings, 9_500)
                .len(),
            2
        );
        assert!(evaluator
            .evaluate(&envelope(95.0, reset), &settings, 9_500)
            .is_empty());
    }

    #[test]
    fn already_bad_first_observation_does_not_notify() {
        let mut evaluator = QuotaNotificationEvaluator::default();
        let settings = TraySettings {
            notify_almost_out: true,
            notify_will_run_out: true,
            ..TraySettings::default()
        };
        assert!(evaluator
            .evaluate(
                &envelope(95.0, "1970-01-01T02:46:40.000Z"),
                &settings,
                9_500
            )
            .is_empty());
    }

    #[test]
    fn level_can_fire_almost_out_but_no_data_fires_nothing() {
        let settings = TraySettings {
            notify_almost_out: true,
            ..TraySettings::default()
        };
        let reset = "1970-01-01T02:46:40.000Z";

        let mut evaluator = QuotaNotificationEvaluator::default();
        let mut level = envelope(20.0, reset);
        if let Some(resource) = level
            .providers
            .get_mut("claude")
            .and_then(|provider| provider.resources.get_mut("session"))
        {
            resource.window_seconds = None;
        }
        assert!(evaluator.evaluate(&level, &settings, 9_500).is_empty());
        if let Some(resource) = level
            .providers
            .get_mut("claude")
            .and_then(|provider| provider.resources.get_mut("session"))
        {
            resource.remaining = Some(5.0);
        }
        assert_eq!(evaluator.evaluate(&level, &settings, 9_500).len(), 1);

        let mut evaluator = QuotaNotificationEvaluator::default();
        let healthy = envelope(40.0, reset);
        assert!(evaluator.evaluate(&healthy, &settings, 9_500).is_empty());
        let mut no_data = envelope(95.0, reset);
        let resource = no_data
            .providers
            .get_mut("claude")
            .and_then(|provider| provider.resources.get_mut("session"))
            .unwrap_or_else(|| panic!("test resource must exist"));
        resource.used = None;
        assert!(evaluator.evaluate(&no_data, &settings, 9_500).is_empty());
    }
}
