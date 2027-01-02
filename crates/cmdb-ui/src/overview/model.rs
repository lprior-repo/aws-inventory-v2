use std::collections::HashMap;

use crate::data::Row;
use crate::table::{AgeBucket, row_bucket};

pub(crate) const LIST_SLOTS: usize = 8;
pub(crate) const OTHER: &str = "Other";
pub(crate) const FIRST_SEEN_BUCKETS: usize = 5;
pub(crate) const CHANGED_BUCKETS: usize = 4;

pub(crate) const NO_FIGURE: &str = "—";

/// One classification pass over the saved snapshot, independent of the table's
/// selected class, search, page and graph node limit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct DeploymentTotals {
    pub deployed: usize,
    pub benchmarks: usize,
    pub excluded: usize,
    pub unclassified: usize,
    pub unreadable: usize,
}

impl DeploymentTotals {
    pub fn from_estate(estate: &crate::data::Estate, errored: bool) -> Option<Self> {
        if estate.records.is_empty() && (errored || !estate.nodes.is_empty()) {
            return None;
        }
        let mut totals = Self::default();
        for record in estate.records.iter() {
            totals.add_record(record);
        }
        Some(totals)
    }

    fn add_record(&mut self, record: &inventory_assessment::evidence::estate::EstateRecord) {
        use inventory_assessment::evidence::estate::EstateDisposition;

        match record.disposition {
            EstateDisposition::Deployed => self.add_deployed(record),
            EstateDisposition::Excluded => self.excluded = self.excluded.saturating_add(1),
            EstateDisposition::Unknown => self.unclassified = self.unclassified.saturating_add(1),
            EstateDisposition::Unreadable => self.unreadable = self.unreadable.saturating_add(1),
        }
    }

    fn add_deployed(&mut self, record: &inventory_assessment::evidence::estate::EstateRecord) {
        use crate::data::RecordClass;

        self.deployed = self.deployed.saturating_add(1);
        if !RecordClass::WithoutBenchmarks.includes(record.disposition, &record.id) {
            self.benchmarks = self.benchmarks.saturating_add(1);
        }
    }
}

const DAY_MS: i64 = 86_400_000;
const FIRST_SEEN_LIMIT_DAYS: [i64; FIRST_SEEN_BUCKETS - 1] = [7, 30, 90, 365];

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct OverviewModel {
    pub total: usize,
    pub accounts: Vec<(String, usize)>,
    pub regions: Vec<(String, usize)>,
    pub kinds: Vec<(String, usize)>,
    pub tags: Vec<(String, usize)>,
    pub tag_filters: Vec<inventory_read::model::TagFilter>,
    pub accounts_seen: usize,
    pub regions_seen: usize,
    pub kinds_seen: usize,
    pub accounts_folded: bool,
    pub regions_folded: bool,
    pub kinds_folded: bool,
    pub untagged: usize,
    pub unknown_tags: usize,
    pub tagged_fraction: f32,
    pub first_seen: [usize; FIRST_SEEN_BUCKETS],
    pub changed: [usize; CHANGED_BUCKETS],
}

fn count_history_row(
    row: &Row,
    now_ms: i64,
    first_seen: &mut [usize; FIRST_SEEN_BUCKETS],
    changed: &mut [usize; CHANGED_BUCKETS],
) {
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

pub(crate) fn overview_model(rows: &[Row], now_ms: i64) -> OverviewModel {
    let (accounts, accounts_seen, accounts_folded) =
        ranked(rows.iter().map(|row| row.account.as_str()));
    let (regions, regions_seen, regions_folded) =
        ranked(rows.iter().map(|row| row.region.as_str()));
    let (kinds, kinds_seen, kinds_folded) = ranked(rows.iter().map(|row| row.kind.as_str()));
    let untagged = rows
        .iter()
        .filter(|row| row.tags.is_empty() && confirmed_untagged(row))
        .count();
    let unknown_tags = rows
        .iter()
        .filter(|row| row.tags.is_empty() && !confirmed_untagged(row))
        .count();
    let total = rows.len();
    let mut first_seen = [0_usize; FIRST_SEEN_BUCKETS];
    let mut changed = [0_usize; CHANGED_BUCKETS];
    for row in rows {
        count_history_row(row, now_ms, &mut first_seen, &mut changed);
    }
    let (tags, tag_filters) = ranked_tags(rows)
        .into_iter()
        .map(|((key, value), count)| {
            let tag = inventory_read::model::TagFilter {
                key: key.to_owned(),
                value: Some(value.to_owned()),
            };
            ((super::tag_label(&tag), count), tag)
        })
        .unzip();
    OverviewModel {
        total,
        tags,
        tag_filters,
        accounts,
        regions,
        kinds,
        accounts_seen,
        regions_seen,
        kinds_seen,
        accounts_folded,
        regions_folded,
        kinds_folded,
        untagged,
        unknown_tags,
        tagged_fraction: share(
            total.saturating_sub(untagged).saturating_sub(unknown_tags),
            total,
        ),
        first_seen,
        changed,
    }
}

fn ranked_tags(rows: &[Row]) -> Vec<((&str, &str), usize)> {
    let mut list: Vec<_> = crate::tags::counts(rows.iter()).collect();
    let by_frequency = |a: &((&str, &str), usize), b: &((&str, &str), usize)| {
        b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0))
    };
    if list.len() > LIST_SLOTS {
        list.select_nth_unstable_by(LIST_SLOTS, by_frequency);
        list.truncate(LIST_SLOTS);
    }
    list.sort_unstable_by(by_frequency);
    list
}

fn confirmed_untagged(row: &Row) -> bool {
    !row.tags_truncated
        && row.tag_observation.as_ref().is_some_and(|observation| {
            observation.coverage == inventory_core::inventory::TagCoverage::Complete
        })
}

fn by_frequency<'a>(values: impl Iterator<Item = &'a str>) -> Vec<(String, usize)> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for value in values {
        let count = counts.entry(value).or_insert(0);
        *count = count.saturating_add(1);
    }
    let mut list: Vec<(String, usize)> = counts
        .into_iter()
        .map(|(value, count)| (value.to_owned(), count))
        .collect();
    list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    list
}

pub(crate) fn remaining(rows: &[Row], facet: crate::data::Facet) -> Vec<String> {
    use crate::data::Facet;
    by_frequency(rows.iter().map(|row| match facet {
        Facet::Kind => row.kind.as_str(),
        Facet::Account => row.account.as_str(),
        Facet::Region => row.region.as_str(),
    }))
    .into_iter()
    .skip(LIST_SLOTS.saturating_sub(1))
    .map(|(value, _)| value)
    .collect()
}

fn ranked<'a>(values: impl Iterator<Item = &'a str>) -> (Vec<(String, usize)>, usize, bool) {
    let mut list = by_frequency(values);
    let seen = list.len();
    let folded = list.len() > LIST_SLOTS;
    if folded {
        let rest = list.split_off(LIST_SLOTS.saturating_sub(1));
        let remainder = rest
            .iter()
            .fold(0_usize, |sum, (_, count)| sum.saturating_add(*count));
        list.push((OTHER.to_owned(), remainder));
    }
    (list, seen, folded)
}

pub(crate) fn is_folded_entry(list_folded: bool, index: usize, len: usize) -> bool {
    list_folded && index.saturating_add(1) == len
}

pub(crate) fn can_drill(value: &str, folded: bool) -> bool {
    !folded && !value.is_empty()
}

pub(crate) fn coverage_label(tagged: usize, total: usize) -> String {
    if total == 0 {
        return NO_FIGURE.to_owned();
    }
    if tagged >= total {
        return "100%".to_owned();
    }
    if tagged == 0 {
        return "0%".to_owned();
    }
    let converted_tagged = u128::from(u64::try_from(tagged).unwrap_or(u64::MAX));
    let converted_total = u128::from(u64::try_from(total).unwrap_or(u64::MAX));
    let tenths = converted_tagged
        .checked_mul(1000)
        .and_then(|scaled| scaled.checked_div(converted_total))
        .unwrap_or(0);
    if tenths == 0 {
        return "<0.1%".to_owned();
    }
    format!("{}.{}%", tenths / 10, tenths % 10)
}

fn first_seen_bucket(now_ms: i64, first_ms: i64) -> usize {
    let age = now_ms.saturating_sub(first_ms);
    FIRST_SEEN_LIMIT_DAYS
        .iter()
        .position(|days| age <= days.saturating_mul(DAY_MS))
        .unwrap_or(FIRST_SEEN_LIMIT_DAYS.len())
}

fn changed_index(bucket: AgeBucket) -> usize {
    match bucket {
        AgeBucket::Day => 0,
        AgeBucket::Week => 1,
        AgeBucket::Month => 2,
        AgeBucket::Older => 3,
    }
}

pub(crate) fn share(part: usize, whole: usize) -> f32 {
    if whole == 0 {
        return 0.0;
    }
    crate::dag::view::f32_of(count_as_f64(part) / count_as_f64(whole))
}

fn count_as_f64(value: usize) -> f64 {
    let converted_value = u64::try_from(value).unwrap_or(u64::MAX);
    let high = u32::try_from(converted_value >> 32).unwrap_or(0);
    let low = u32::try_from(converted_value & u64::from(u32::MAX)).unwrap_or(0);
    f64::from(high) * 4_294_967_296.0 + f64::from(low)
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_read::model::ResourceTag;

    #[test]
    fn given_an_empty_value_or_the_folded_entry_when_drill_is_asked_then_the_row_cannot_drill() {
        assert!(!can_drill("", false));
        assert!(!can_drill("eu-north-1", true));
        assert!(!can_drill("", true));
        assert!(can_drill("eu-north-1", false));
    }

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
    fn given_an_untagged_row_whose_tag_read_failed_then_it_is_unknown_not_untagged() {
        let observed = |coverage| inventory_read::model::StoredTagObservation {
            coverage,
            observed_at_ms: 0,
            last_complete_at_ms: None,
            sweep_id: String::new(),
            scope_key: None,
        };
        let confirmed_empty = Row {
            tag_observation: Some(observed(inventory_core::inventory::TagCoverage::Complete)),
            ..row("prod", "us-east-1", "AWS::EC2::Instance", false)
        };
        let failed_read = Row {
            tag_observation: Some(observed(inventory_core::inventory::TagCoverage::Failed)),
            ..row("prod", "us-east-1", "AWS::EC2::Instance", false)
        };
        let model = overview_model(&[confirmed_empty, failed_read], NOW);
        assert_eq!(model.untagged, 1);
        assert_eq!(model.unknown_tags, 1);
        assert_eq!(model.tagged_fraction, 0.0);
    }

    #[test]
    fn truncated_empty_tags_are_unknown_not_confirmed_untagged() {
        let observed = || inventory_read::model::StoredTagObservation {
            coverage: inventory_core::inventory::TagCoverage::Complete,
            observed_at_ms: 0,
            last_complete_at_ms: None,
            sweep_id: String::new(),
            scope_key: None,
        };
        let rows = [
            Row {
                tag_observation: Some(observed()),
                tags_truncated: false,
                ..row("prod", "us-east-1", "AWS::S3::Bucket", false)
            },
            Row {
                tag_observation: Some(observed()),
                tags_truncated: true,
                ..row("prod", "us-east-1", "AWS::S3::Bucket", false)
            },
            Row {
                tag_observation: Some(observed()),
                tags_truncated: true,
                ..row("prod", "us-east-1", "AWS::S3::Bucket", true)
            },
        ];
        let model = overview_model(&rows, NOW);
        assert_eq!(model.untagged, 1);
        assert_eq!(model.unknown_tags, 1);
        assert!((model.tagged_fraction - 1.0 / 3.0).abs() < 1e-6);
    }

    #[test]
    fn given_rows_with_and_without_tags_then_untagged_and_fraction_agree() {
        let rows = [
            row("prod", "us-east-1", "AWS::S3::Bucket", true),
            row("prod", "us-east-1", "AWS::S3::Bucket", true),
            row("prod", "us-east-1", "AWS::S3::Bucket", true),
            Row {
                tag_observation: Some(inventory_read::model::StoredTagObservation {
                    coverage: inventory_core::inventory::TagCoverage::Complete,
                    observed_at_ms: 0,
                    last_complete_at_ms: None,
                    sweep_id: String::new(),
                    scope_key: None,
                }),
                ..row("prod", "us-east-1", "AWS::S3::Bucket", false)
            },
        ];
        let model = overview_model(&rows, NOW);
        assert_eq!(model.untagged, 1);
        assert_eq!(model.unknown_tags, 0);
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
    fn first_seen_buckets_advance_immediately_after_each_day_bound() {
        for (index, days) in FIRST_SEEN_LIMIT_DAYS.iter().copied().enumerate() {
            let boundary = NOW.saturating_sub(days.saturating_mul(DAY_MS));
            assert_eq!(first_seen_bucket(NOW, boundary), index);
            assert_eq!(
                first_seen_bucket(NOW, boundary.saturating_sub(1)),
                index.saturating_add(1)
            );
        }
    }

    #[test]
    fn given_a_real_value_named_other_then_it_is_still_clickable_and_the_folded_row_is_not() {
        let mut rows = vec![row("prod", "us-east-1", "AWS::S3::Bucket", true)];
        rows.push(row("Other", "us-east-1", "AWS::S3::Bucket", true));
        let model = overview_model(&rows, NOW);
        assert!(!model.accounts_folded);
        let last = model.accounts.len();
        let real = model.accounts.iter().position(|(name, _)| name == OTHER);
        let inner_real = real.unwrap_or(usize::MAX);
        assert!(!is_folded_entry(model.accounts_folded, inner_real, last));

        let mut many = Vec::new();
        for index in 0..10_usize {
            for _ in 0..10_usize.saturating_sub(index) {
                many.push(row(
                    "prod",
                    "us-east-1",
                    &format!("AWS::Kind{index}::Thing"),
                    true,
                ));
            }
        }
        many.push(row("prod", "us-east-1", OTHER, true));
        let next_model = overview_model(&many, NOW);
        assert!(next_model.kinds_folded);
        let len = next_model.kinds.len();
        assert!(is_folded_entry(
            next_model.kinds_folded,
            len.saturating_sub(1),
            len
        ));
        assert!(!is_folded_entry(next_model.kinds_folded, 0, len));
    }

    #[test]
    fn given_no_rows_then_the_coverage_label_is_a_dash() {
        assert_eq!(coverage_label(0, 0), "—");
    }

    #[test]
    fn given_every_row_tagged_then_the_coverage_label_reads_100_percent() {
        assert_eq!(coverage_label(1_206, 1_206), "100%");
    }

    #[test]
    fn given_no_row_tagged_then_the_coverage_label_reads_0_percent() {
        assert_eq!(coverage_label(0, 1_206), "0%");
    }

    #[test]
    fn given_1201_of_1206_tagged_then_the_coverage_label_truncates_to_99_5_percent() {
        assert_eq!(coverage_label(1_201, 1_206), "99.5%");
    }

    #[test]
    fn given_1_of_100000_tagged_then_the_coverage_label_is_below_a_tenth() {
        assert_eq!(coverage_label(1, 100_000), "<0.1%");
    }

    #[test]
    fn given_99999_of_100000_tagged_then_the_coverage_label_is_99_9_percent_not_100() {
        assert_eq!(coverage_label(99_999, 100_000), "99.9%");
    }

    #[test]
    fn coverage_label_preserves_ratio_at_maximum_count() {
        assert_eq!(coverage_label(usize::MAX - 1, usize::MAX), "99.9%");
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn share_preserves_ratio_above_u32_maximum() {
        let half = 1_usize << 32;
        assert_eq!(share(half, half * 2), 0.5);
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

#[cfg(test)]
mod tag_tests {
    use super::*;
    use inventory_read::model::ResourceTag;

    #[test]
    fn tag_drills_preserve_exact_identity_and_count_each_row_once() {
        let tag = |key: &str, value: &str| ResourceTag {
            key: key.into(),
            value: value.into(),
        };
        let rows = [
            Row {
                tags: vec![tag("A=B", "C"), tag("A", "B=C"), tag("A", "B=C")],
                ..Default::default()
            },
            Row {
                tags: vec![tag("A", "B=C"), tag("env", "")],
                ..Default::default()
            },
        ];
        let model = overview_model(&rows, 0);
        assert_eq!(
            model.tags,
            [
                (r#""A" = "B=C""#.into(), 2),
                (r#""A=B" = "C""#.into(), 1),
                ("env=\"\"".into(), 1)
            ]
        );
        assert_eq!(model.tag_filters[0].key, "A");
        assert_eq!(model.tag_filters[1].key, "A=B");
        assert_eq!(model.tag_filters[2].value.as_deref(), Some(""));
    }

    #[test]
    fn top_tag_ties_have_stable_order_and_never_invent_an_other_tag() {
        let row = Row {
            tags: (0..31)
                .rev()
                .map(|i| ResourceTag {
                    key: format!("k{i:02}"),
                    value: "test".into(),
                })
                .collect(),
            ..Default::default()
        };
        let model = overview_model(&[row], 0);
        assert_eq!(model.tags.len(), LIST_SLOTS);
        assert_eq!(
            model.tag_filters.last().map(|t| t.key.as_str()),
            Some("k07")
        );
    }
}
