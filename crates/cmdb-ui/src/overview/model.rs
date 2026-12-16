//! The Overview's numbers: one pass over the loaded rows that counts them by
//! account, region and kind, counts their tags and buckets their first-seen and
//! last-changed ages. Rebuilt when the rows change, never per frame.

use std::collections::HashMap;

use crate::data::Row;
use crate::table::{AgeBucket, row_bucket};

/// Entries shown in one ranked list; a longer list folds its rest into `OTHER`.
pub(crate) const LIST_SLOTS: usize = 8;
/// Label of the folded remainder of a ranked list.
pub(crate) const OTHER: &str = "Other";
/// Buckets of the first-seen histogram.
pub(crate) const FIRST_SEEN_BUCKETS: usize = 5;
/// Buckets of the last-changed histogram.
pub(crate) const CHANGED_BUCKETS: usize = 4;

const DAY_MS: i64 = 86_400_000;
/// Upper bounds in days of the first-seen buckets 7d, 30d, 90d and 365d; the
/// fifth bucket takes everything older.
const FIRST_SEEN_LIMIT_DAYS: [i64; FIRST_SEEN_BUCKETS - 1] = [7, 30, 90, 365];

/// What the Overview shows for a set of loaded rows.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct OverviewModel {
    pub total: usize,
    pub accounts: Vec<(String, usize)>,
    pub regions: Vec<(String, usize)>,
    pub kinds: Vec<(String, usize)>,
    /// Distinct accounts, regions and kinds before the lists fold their rest.
    pub accounts_seen: usize,
    pub regions_seen: usize,
    pub kinds_seen: usize,
    pub untagged: usize,
    /// Share of rows that carry at least one tag, 0 to 1; 0 with no rows.
    pub tagged_fraction: f32,
    pub first_seen: [usize; FIRST_SEEN_BUCKETS],
    pub changed: [usize; CHANGED_BUCKETS],
}

/// Counts `rows` for the Overview as of `now_ms`.
pub(crate) fn overview_model(rows: &[Row], now_ms: i64) -> OverviewModel {
    let (accounts, accounts_seen) = ranked(rows.iter().map(|row| row.account.as_str()));
    let (regions, regions_seen) = ranked(rows.iter().map(|row| row.region.as_str()));
    let (kinds, kinds_seen) = ranked(rows.iter().map(|row| row.kind.as_str()));
    let untagged = rows.iter().filter(|row| row.tags.is_empty()).count();
    let total = rows.len();
    let mut first_seen = [0_usize; FIRST_SEEN_BUCKETS];
    let mut changed = [0_usize; CHANGED_BUCKETS];
    for row in rows {
        if let Some(first) = row.first_seen_ms {
            let bucket = first_seen_bucket(now_ms, first);
            if let Some(count) = first_seen.get_mut(bucket) {
                *count = count.saturating_add(1);
            }
        }
        if let Some(bucket) = row_bucket(row, now_ms)
            && let Some(count) = changed.get_mut(changed_index(bucket))
        {
            *count = count.saturating_add(1);
        }
    }
    OverviewModel {
        total,
        accounts,
        regions,
        kinds,
        accounts_seen,
        regions_seen,
        kinds_seen,
        untagged,
        tagged_fraction: share(total.saturating_sub(untagged), total),
        first_seen,
        changed,
    }
}

/// The values ranked by how many rows carry them (most first, then by name),
/// with the list folded to `LIST_SLOTS` entries, and how many distinct values
/// there were before folding.
fn ranked<'a>(values: impl Iterator<Item = &'a str>) -> (Vec<(String, usize)>, usize) {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for value in values {
        let count = counts.entry(value).or_insert(0);
        *count = count.saturating_add(1);
    }
    let seen = counts.len();
    let mut list: Vec<(String, usize)> = counts
        .into_iter()
        .map(|(value, count)| (value.to_owned(), count))
        .collect();
    list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    if list.len() > LIST_SLOTS {
        let rest = list.split_off(LIST_SLOTS.saturating_sub(1));
        let folded = rest
            .iter()
            .fold(0_usize, |sum, (_, count)| sum.saturating_add(*count));
        list.push((OTHER.to_owned(), folded));
    }
    (list, seen)
}

/// The first-seen bucket of a row first seen at `first_ms`. A timestamp in the
/// future reads as seen today.
fn first_seen_bucket(now_ms: i64, first_ms: i64) -> usize {
    let age = now_ms.saturating_sub(first_ms);
    FIRST_SEEN_LIMIT_DAYS
        .iter()
        .position(|days| age <= days.saturating_mul(DAY_MS))
        .unwrap_or(FIRST_SEEN_LIMIT_DAYS.len())
}

/// Where an age bucket sits in the last-changed histogram, newest first.
fn changed_index(bucket: AgeBucket) -> usize {
    match bucket {
        AgeBucket::Day => 0,
        AgeBucket::Week => 1,
        AgeBucket::Month => 2,
        AgeBucket::Older => 3,
    }
}

/// `part / whole` as a fraction, 0 when there is nothing to divide by.
pub(crate) fn share(part: usize, whole: usize) -> f32 {
    if whole == 0 {
        return 0.0;
    }
    let part = u32::try_from(part).unwrap_or(u32::MAX);
    let whole = u32::try_from(whole).unwrap_or(u32::MAX);
    crate::dag::view::f32_of(f64::from(part) / f64::from(whole))
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_read::model::ResourceTag;

    const NOW: i64 = 10_000 * DAY_MS;

    fn row(account: &str, region: &str, kind: &str, tagged: bool) -> Row {
        Row {
            account: account.to_owned(),
            region: region.to_owned(),
            kind: kind.to_owned(),
            tags: if tagged {
                vec![ResourceTag {
                    key: "owner".to_owned(),
                    value: "製品 · Göteborg".to_owned(),
                }]
            } else {
                Vec::new()
            },
            ..Row::default()
        }
    }

    fn aged(first_seen_days: Option<i64>, last_changed_days: Option<i64>) -> Row {
        Row {
            first_seen_ms: first_seen_days.map(|days| NOW - days * DAY_MS),
            last_changed_ms: last_changed_days.map(|days| NOW - days * DAY_MS),
            ..Row::default()
        }
    }

    #[test]
    fn given_no_rows_then_the_model_is_all_zero_and_fraction_is_zero() {
        let model = overview_model(&[], NOW);
        assert_eq!(model, OverviewModel::default());
        assert_eq!(model.total, 0);
        assert_eq!(model.tagged_fraction, 0.0);
        assert!(model.kinds.is_empty() && model.accounts.is_empty() && model.regions.is_empty());
    }

    #[test]
    fn given_rows_then_kinds_are_ranked_by_count_then_name() {
        let rows = [
            row("prod", "us-east-1", "AWS::Lambda::Function", true),
            row("prod", "us-east-1", "AWS::EC2::Instance", true),
            row("prod", "us-east-1", "AWS::Lambda::Function", true),
            row("staging", "eu-west-1", "AWS::S3::Bucket", true),
            row("prod", "us-east-1", "AWS::EC2::Instance", true),
            row("prod", "us-east-1", "AWS::Lambda::Function", true),
        ];
        let model = overview_model(&rows, NOW);
        assert_eq!(
            model.kinds,
            vec![
                ("AWS::Lambda::Function".to_owned(), 3),
                ("AWS::EC2::Instance".to_owned(), 2),
                ("AWS::S3::Bucket".to_owned(), 1),
            ]
        );
        assert_eq!(
            model.accounts,
            vec![("prod".to_owned(), 5), ("staging".to_owned(), 1)]
        );
        assert_eq!(model.kinds_seen, 3);
        assert_eq!(model.accounts_seen, 2);
        assert_eq!(model.regions_seen, 2);
    }

    #[test]
    fn given_more_than_eight_kinds_then_the_rest_fold_into_other() {
        let mut rows = Vec::new();
        for index in 0..10_usize {
            for _ in 0..10_usize.saturating_sub(index) {
                rows.push(row(
                    "prod",
                    "us-east-1",
                    &format!("AWS::Kind{index}::Thing"),
                    true,
                ));
            }
        }
        let model = overview_model(&rows, NOW);
        assert_eq!(model.kinds.len(), LIST_SLOTS);
        assert_eq!(model.kinds_seen, 10);
        assert_eq!(
            model.kinds.first(),
            Some(&("AWS::Kind0::Thing".to_owned(), 10))
        );
        assert_eq!(
            model.kinds.get(6),
            Some(&("AWS::Kind6::Thing".to_owned(), 4))
        );
        assert_eq!(model.kinds.last(), Some(&(OTHER.to_owned(), 3 + 2 + 1)));
    }

    #[test]
    fn given_rows_with_and_without_tags_then_untagged_and_fraction_agree() {
        let rows = [
            row("prod", "us-east-1", "AWS::S3::Bucket", true),
            row("prod", "us-east-1", "AWS::S3::Bucket", true),
            row("prod", "us-east-1", "AWS::S3::Bucket", true),
            row("prod", "us-east-1", "AWS::S3::Bucket", false),
        ];
        let model = overview_model(&rows, NOW);
        assert_eq!(model.untagged, 1);
        assert!(
            (model.tagged_fraction - 0.75).abs() < 1e-6,
            "{}",
            model.tagged_fraction
        );
    }

    #[test]
    fn given_first_seen_ages_then_each_lands_in_its_bucket() {
        let rows = [
            aged(Some(1), None),
            aged(Some(7), None),
            aged(Some(8), None),
            aged(Some(30), None),
            aged(Some(31), None),
            aged(Some(90), None),
            aged(Some(91), None),
            aged(Some(365), None),
            aged(Some(366), None),
            aged(None, None),
        ];
        let model = overview_model(&rows, NOW);
        assert_eq!(model.first_seen, [2, 2, 2, 2, 1]);
    }

    #[test]
    fn given_last_changed_ages_then_each_lands_in_its_age_bucket() {
        let rows = [
            aged(None, Some(0)),
            aged(None, Some(3)),
            aged(None, Some(20)),
            aged(None, Some(200)),
            aged(None, None),
        ];
        let model = overview_model(&rows, NOW);
        assert_eq!(model.changed, [1, 1, 1, 1]);
    }
}
