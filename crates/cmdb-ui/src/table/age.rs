use crate::data::Row;

const MINUTE_MS: i64 = 60_000;
const HOUR_MS: i64 = 3_600_000;
const DAY_MS: i64 = 86_400_000;
const WEEK_MS: i64 = 604_800_000;
const MONTH_MS: i64 = 2_592_000_000;
const YEAR_MS: i64 = 31_536_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgeBucket {
    Day,
    Week,
    Month,
    Older,
}

impl AgeBucket {
    #[must_use]
    pub fn dot_rgb(self) -> Option<u32> {
        match self {
            Self::Day => Some(0x55d9cb),
            Self::Week => Some(0x3aa99f),
            Self::Month => Some(0x2b6f73),
            Self::Older => None,
        }
    }
}

#[must_use]
pub fn age_bucket(now_ms: i64, last_changed_ms: i64) -> AgeBucket {
    if last_changed_ms > now_ms {
        return AgeBucket::Day;
    }
    let age = now_ms.saturating_sub(last_changed_ms);
    if age <= DAY_MS {
        return AgeBucket::Day;
    }
    if age <= WEEK_MS {
        return AgeBucket::Week;
    }
    if age <= MONTH_MS {
        return AgeBucket::Month;
    }
    AgeBucket::Older
}

#[must_use]
pub fn relative_age(now_ms: i64, then_ms: i64) -> String {
    let age = now_ms.saturating_sub(then_ms);
    if age < MINUTE_MS {
        return "just now".to_owned();
    }
    let (count, unit) = age_count_unit(age);
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{plural} ago")
}

fn age_count_unit(age: i64) -> (i64, &'static str) {
    if age < HOUR_MS {
        return (age / MINUTE_MS, "minute");
    }
    if age < DAY_MS {
        return (age / HOUR_MS, "hour");
    }
    if age < YEAR_MS {
        return (age / DAY_MS, "day");
    }
    (age / YEAR_MS, "year")
}

#[must_use]
pub fn recently_changed(now_ms: i64, last_changed_ms: Option<i64>) -> bool {
    last_changed_ms.is_some_and(|last_changed| {
        matches!(
            age_bucket(now_ms, last_changed),
            AgeBucket::Day | AgeBucket::Week
        )
    })
}

#[must_use]
pub fn row_bucket(row: &Row, now_ms: i64) -> Option<AgeBucket> {
    row.last_changed_ms
        .map(|last_changed| age_bucket(now_ms, last_changed))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChangedWithin {
    #[default]
    Any,
    Day,
    Week,
    Month,
}

impl ChangedWithin {
    #[must_use]
    pub fn admits(self, bucket: AgeBucket) -> bool {
        match self {
            Self::Any => true,
            Self::Day => bucket == AgeBucket::Day,
            Self::Week => matches!(bucket, AgeBucket::Day | AgeBucket::Week),
            Self::Month => !matches!(bucket, AgeBucket::Older),
        }
    }

    #[must_use]
    pub fn label(self) -> Option<&'static str> {
        match self {
            Self::Any => None,
            Self::Day => Some("changed in the last 24 hours"),
            Self::Week => Some("changed in the last 7 days"),
            Self::Month => Some("changed in the last 30 days"),
        }
    }
}

#[must_use]
pub fn changed_positions(rows: &[Row], within: ChangedWithin, now_ms: i64) -> Vec<usize> {
    rows.iter()
        .enumerate()
        .filter(|(_, row)| match within {
            ChangedWithin::Any => true,
            ChangedWithin::Day | ChangedWithin::Week | ChangedWithin::Month => {
                row_bucket(row, now_ms).is_some_and(|bucket| within.admits(bucket))
            }
        })
        .map(|(index, _)| index)
        .collect()
}

#[must_use]
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| i64::try_from(elapsed.as_millis()).ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    const NOW: i64 = 1_800_000_000_000;

    #[test]
    fn given_an_age_exactly_one_day_when_bucketed_then_it_is_day() {
        assert_eq!(age_bucket(NOW, NOW - DAY_MS), AgeBucket::Day);
    }

    #[test]
    fn given_an_age_one_millisecond_past_a_day_when_bucketed_then_it_is_week() {
        assert_eq!(age_bucket(NOW, NOW - DAY_MS - 1), AgeBucket::Week);
    }

    #[test]
    fn given_an_age_one_millisecond_under_a_day_when_bucketed_then_it_is_day() {
        assert_eq!(age_bucket(NOW, NOW - DAY_MS + 1), AgeBucket::Day);
    }

    #[test]
    fn given_an_age_exactly_one_week_when_bucketed_then_it_is_week() {
        assert_eq!(age_bucket(NOW, NOW - WEEK_MS), AgeBucket::Week);
    }

    #[test]
    fn given_an_age_one_millisecond_past_a_week_when_bucketed_then_it_is_month() {
        assert_eq!(age_bucket(NOW, NOW - WEEK_MS - 1), AgeBucket::Month);
    }

    #[test]
    fn given_an_age_exactly_thirty_days_when_bucketed_then_it_is_month() {
        assert_eq!(age_bucket(NOW, NOW - MONTH_MS), AgeBucket::Month);
    }

    #[test]
    fn given_an_age_one_millisecond_past_thirty_days_when_bucketed_then_it_is_older() {
        assert_eq!(age_bucket(NOW, NOW - MONTH_MS - 1), AgeBucket::Older);
    }

    #[test]
    fn given_a_future_timestamp_when_bucketed_then_it_is_day() {
        assert_eq!(age_bucket(NOW, NOW + 5 * HOUR_MS), AgeBucket::Day);
    }

    #[test]
    fn given_each_bucket_when_asked_for_its_dot_then_only_older_has_none() {
        assert_eq!(AgeBucket::Day.dot_rgb(), Some(0x55d9cb));
        assert_eq!(AgeBucket::Week.dot_rgb(), Some(0x3aa99f));
        assert_eq!(AgeBucket::Month.dot_rgb(), Some(0x2b6f73));
        assert_eq!(AgeBucket::Older.dot_rgb(), None);
    }

    #[test]
    fn given_recent_changes_when_described_then_minutes_and_hours_are_singular_or_plural()
    -> TestResult {
        assert_eq!(relative_age(NOW, NOW - 30_000), "just now");
        assert_eq!(relative_age(NOW, NOW - MINUTE_MS), "1 minute ago");
        assert_eq!(relative_age(NOW, NOW - 5 * MINUTE_MS), "5 minutes ago");
        assert_eq!(relative_age(NOW, NOW - HOUR_MS), "1 hour ago");
        assert_eq!(relative_age(NOW, NOW - 3 * HOUR_MS), "3 hours ago");
        Ok(())
    }

    #[test]
    fn given_older_changes_when_described_then_days_and_years_are_singular_or_plural() -> TestResult
    {
        assert_eq!(relative_age(NOW, NOW - DAY_MS), "1 day ago");
        assert_eq!(relative_age(NOW, NOW - 12 * DAY_MS), "12 days ago");
        assert_eq!(relative_age(NOW, NOW - YEAR_MS), "1 year ago");
        assert_eq!(relative_age(NOW, NOW - 2 * YEAR_MS), "2 years ago");
        Ok(())
    }

    #[test]
    fn given_a_future_change_when_described_then_it_reads_as_just_now() {
        assert_eq!(relative_age(NOW, NOW + HOUR_MS), "just now");
    }

    fn changed(last_changed_ms: Option<i64>) -> Row {
        Row {
            last_changed_ms,
            ..Row::default()
        }
    }

    #[test]
    fn given_a_changed_within_filter_when_rows_are_filtered_then_only_newer_rows_remain() {
        let rows = vec![
            changed(Some(NOW - HOUR_MS)),
            changed(Some(NOW - 3 * DAY_MS)),
            changed(Some(NOW - 20 * DAY_MS)),
            changed(Some(NOW - 90 * DAY_MS)),
            changed(None),
        ];
        assert_eq!(changed_positions(&rows, ChangedWithin::Day, NOW), vec![0]);
        assert_eq!(
            changed_positions(&rows, ChangedWithin::Week, NOW),
            vec![0, 1]
        );
        assert_eq!(
            changed_positions(&rows, ChangedWithin::Month, NOW),
            vec![0, 1, 2]
        );
        assert_eq!(
            changed_positions(&rows, ChangedWithin::Any, NOW),
            vec![0, 1, 2, 3, 4]
        );
    }

    #[test]
    fn given_a_row_without_a_change_time_when_filtered_then_only_any_keeps_it() {
        let rows = vec![changed(None)];
        assert!(changed_positions(&rows, ChangedWithin::Month, NOW).is_empty());
        assert_eq!(changed_positions(&rows, ChangedWithin::Any, NOW), vec![0]);
    }

    #[test]
    fn given_a_change_within_a_day_when_recency_is_decided_then_it_is_recent() {
        assert!(recently_changed(NOW, Some(NOW - HOUR_MS)));
        assert!(recently_changed(NOW, Some(NOW - DAY_MS)));
    }

    #[test]
    fn given_a_change_exactly_seven_days_old_when_recency_is_decided_then_it_is_recent() {
        assert!(recently_changed(NOW, Some(NOW - WEEK_MS)));
    }

    #[test]
    fn given_a_change_one_millisecond_past_seven_days_when_recency_is_decided_then_it_is_not() {
        assert!(!recently_changed(NOW, Some(NOW - WEEK_MS - 1)));
    }

    #[test]
    fn given_a_change_in_the_last_month_when_recency_is_decided_then_it_is_not_recent() {
        assert!(!recently_changed(NOW, Some(NOW - 20 * DAY_MS)));
    }

    #[test]
    fn given_an_old_change_when_recency_is_decided_then_it_is_not_recent() {
        assert!(!recently_changed(NOW, Some(NOW - 90 * DAY_MS)));
    }

    #[test]
    fn given_no_change_time_when_recency_is_decided_then_it_is_not_recent() {
        assert!(!recently_changed(NOW, None));
    }

    #[test]
    fn given_a_future_change_when_recency_is_decided_then_it_is_recent() {
        assert!(recently_changed(NOW, Some(NOW + HOUR_MS)));
    }

    #[test]
    fn given_no_rows_when_filtered_then_nothing_is_kept_and_the_clock_reads_after_2023() {
        assert!(changed_positions(&[], ChangedWithin::Day, NOW).is_empty());
        assert!(now_ms() > 1_700_000_000_000);
    }
}
