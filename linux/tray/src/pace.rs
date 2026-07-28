#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PaceStatus {
    Ahead,
    OnTrack,
    Behind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaceResult {
    pub status: PaceStatus,
    pub projected_usage: f64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MeterSeverity {
    Normal,
    Warning,
    Critical,
}

pub fn evaluate(
    used: f64,
    limit: f64,
    resets_at_epoch: i64,
    window_seconds: f64,
    now_epoch: i64,
) -> Option<PaceResult> {
    if limit <= 0.0 || window_seconds <= 0.0 {
        return None;
    }

    let elapsed = window_seconds - (resets_at_epoch - now_epoch) as f64;
    let minimum_elapsed = 60.0_f64.max(window_seconds * 0.01);
    if elapsed < minimum_elapsed || now_epoch >= resets_at_epoch {
        return None;
    }
    if used <= 0.0 {
        return Some(PaceResult {
            status: PaceStatus::Ahead,
            projected_usage: 0.0,
        });
    }

    let projected_usage = used / elapsed * window_seconds;
    let status = if used >= limit {
        PaceStatus::Behind
    } else if projected_usage <= limit * 0.9 {
        PaceStatus::Ahead
    } else if projected_usage <= limit {
        PaceStatus::OnTrack
    } else {
        PaceStatus::Behind
    };
    Some(PaceResult {
        status,
        projected_usage,
    })
}

pub fn severity(
    used: Option<f64>,
    limit: Option<f64>,
    resets_at_epoch: Option<i64>,
    window_seconds: Option<f64>,
    now_epoch: i64,
) -> Option<MeterSeverity> {
    let (Some(used), Some(limit)) = (used, limit) else {
        return None;
    };
    if limit <= 0.0 {
        return None;
    }
    if used >= limit {
        return Some(MeterSeverity::Critical);
    }

    if let (Some(resets_at_epoch), Some(window_seconds)) = (resets_at_epoch, window_seconds) {
        if let Some(result) = evaluate(used, limit, resets_at_epoch, window_seconds, now_epoch) {
            match result.status {
                PaceStatus::Ahead => return Some(MeterSeverity::Normal),
                PaceStatus::OnTrack if used / limit >= 0.05 => {
                    return Some(MeterSeverity::Warning);
                }
                PaceStatus::Behind if used / limit >= 0.05 => {
                    return Some(MeterSeverity::Critical);
                }
                PaceStatus::OnTrack | PaceStatus::Behind => {}
            }
        }
    }

    Some(absolute_severity(used, limit))
}

pub fn expected_progress(resets_at_epoch: i64, window_seconds: f64, now_epoch: i64) -> Option<f64> {
    if window_seconds <= 0.0 {
        return None;
    }
    let elapsed = window_seconds - (resets_at_epoch - now_epoch) as f64;
    Some((elapsed / window_seconds).clamp(0.0, 1.0))
}

pub fn pace_note(
    used: f64,
    limit: f64,
    resets_at_epoch: i64,
    window_seconds: f64,
    now_epoch: i64,
) -> Option<String> {
    let result = evaluate(used, limit, resets_at_epoch, window_seconds, now_epoch)?;
    let percent_left = ((1.0 - result.projected_usage / limit) * 100.0)
        .round()
        .clamp(0.0, 100.0);
    Some(format!("~{percent_left:.0}% left at reset"))
}

fn absolute_severity(used: f64, limit: f64) -> MeterSeverity {
    let percent_used = ((used / limit).clamp(0.0, 1.0) * 100.0).round();
    if percent_used >= 90.0 {
        MeterSeverity::Critical
    } else if percent_used >= 80.0 {
        MeterSeverity::Warning
    } else {
        MeterSeverity::Normal
    }
}

#[cfg(test)]
mod tests {
    use super::{evaluate, expected_progress, pace_note, severity, MeterSeverity, PaceStatus};

    #[test]
    fn classifies_ahead_on_track_and_behind() {
        let reset = 10_000;
        let window = 1_000.0;
        assert_eq!(
            evaluate(40.0, 100.0, reset, window, 9_500).map(|result| result.status),
            Some(PaceStatus::Ahead)
        );
        assert_eq!(
            evaluate(48.0, 100.0, reset, window, 9_500).map(|result| result.status),
            Some(PaceStatus::OnTrack)
        );
        assert_eq!(
            evaluate(51.0, 100.0, reset, window, 9_500).map(|result| result.status),
            Some(PaceStatus::Behind)
        );
    }

    #[test]
    fn waits_for_sixty_seconds_or_one_percent_of_the_window() {
        assert!(evaluate(1.0, 100.0, 10_000, 1_000.0, 9_059).is_none());
        assert!(evaluate(1.0, 100.0, 10_000, 1_000.0, 9_060).is_some());
        assert!(evaluate(1.0, 100.0, 20_000, 10_000.0, 10_099).is_none());
        assert!(evaluate(1.0, 100.0, 20_000, 10_000.0, 10_100).is_some());
        assert!(evaluate(1.0, 100.0, 10_000, 1_000.0, 10_000).is_none());
    }

    #[test]
    fn maxed_usage_is_behind_even_when_projection_would_be_small() {
        let result = evaluate(100.0, 100.0, 10_000, 1_000.0, 9_900);
        assert_eq!(result.map(|value| value.status), Some(PaceStatus::Behind));
    }

    #[test]
    fn early_low_usage_on_track_and_behind_fall_back_to_absolute_bands() {
        assert_eq!(
            severity(Some(4.0), Some(100.0), Some(10_000), Some(10_000.0), 425,),
            Some(MeterSeverity::Normal)
        );
        assert_eq!(
            severity(Some(4.0), Some(100.0), Some(10_000), Some(10_000.0), 399,),
            Some(MeterSeverity::Normal)
        );
    }

    #[test]
    fn uses_exact_absolute_warning_and_critical_bands() {
        assert_eq!(
            severity(Some(79.49), Some(100.0), None, None, 0),
            Some(MeterSeverity::Normal)
        );
        assert_eq!(
            severity(Some(79.5), Some(100.0), None, None, 0),
            Some(MeterSeverity::Warning)
        );
        assert_eq!(
            severity(Some(89.5), Some(100.0), None, None, 0),
            Some(MeterSeverity::Critical)
        );
        assert_eq!(
            severity(Some(100.0), Some(100.0), None, None, 0),
            Some(MeterSeverity::Critical)
        );
        assert_eq!(severity(None, Some(100.0), None, None, 0), None);
        assert_eq!(severity(Some(10.0), Some(0.0), None, None, 0), None);
    }

    #[test]
    fn pace_status_selects_all_severity_colors() {
        assert_eq!(
            severity(Some(40.0), Some(100.0), Some(10_000), Some(1_000.0), 9_500,),
            Some(MeterSeverity::Normal)
        );
        assert_eq!(
            severity(Some(48.0), Some(100.0), Some(10_000), Some(1_000.0), 9_500,),
            Some(MeterSeverity::Warning)
        );
        assert_eq!(
            severity(Some(51.0), Some(100.0), Some(10_000), Some(1_000.0), 9_500,),
            Some(MeterSeverity::Critical)
        );
    }

    #[test]
    fn expected_progress_is_left_space_ready_and_clamped() {
        assert_eq!(expected_progress(1_000, 500.0, 400), Some(0.0));
        assert_eq!(expected_progress(1_000, 500.0, 750), Some(0.5));
        assert_eq!(expected_progress(1_000, 500.0, 1_100), Some(1.0));
        assert_eq!(expected_progress(1_000, 0.0, 750), None);
    }

    #[test]
    fn pace_note_rounds_and_clamps_projected_left_percent() {
        assert_eq!(
            pace_note(20.0, 100.0, 1_000, 1_000.0, 500).as_deref(),
            Some("~60% left at reset")
        );
        assert_eq!(
            pace_note(16.4, 100.0, 1_000, 1_000.0, 500).as_deref(),
            Some("~67% left at reset")
        );
        assert_eq!(
            pace_note(0.0, 100.0, 1_000, 1_000.0, 500).as_deref(),
            Some("~100% left at reset")
        );
        assert_eq!(
            pace_note(99.0, 100.0, 1_000, 1_000.0, 100).as_deref(),
            Some("~0% left at reset")
        );
        assert!(pace_note(20.0, 100.0, 1_000, 1_000.0, 1_000).is_none());
    }
}
