use cmdb_view::{Database, ViewError};
use inventory_read::model::{
    ScopeFailureReason, ScopeFreshness, ScopeFreshnessReport, ScopeIssue, ScopeOutcomeCounts,
    ScopeProviderCode,
};
use std::time::Duration;

const SECONDS_PER_MINUTE: u64 = 60;
const SECONDS_PER_HOUR: u64 = 3_600;
const SECONDS_PER_DAY: u64 = 86_400;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FreshnessRow {
    pub account: String,
    pub region: String,
    pub service: String,
    pub operation: String,
    pub sweep_id: String,
    pub has_parent: bool,
    pub scope: String,
    pub outcome: &'static str,
    pub issue: Option<String>,
    pub age_ms: u64,
    pub age: String,
    pub last_complete: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FreshnessPanel {
    pub summary: String,
    pub total_scopes: u64,
    pub matching_scopes: u64,
    pub counts: ScopeOutcomeCounts,
    pub skipped_regions: u64,
    pub dns_failures: u64,
    pub setup_required: u64,
    pub access_denied: u64,
    pub rows: Vec<FreshnessRow>,
    pub truncated: bool,
}

#[must_use]
pub fn format_age(age_ms: u64) -> String {
    let seconds = Duration::from_millis(age_ms).as_secs();
    if seconds < SECONDS_PER_MINUTE {
        format!("{seconds}s")
    } else if seconds < SECONDS_PER_HOUR {
        format!("{}m", seconds / SECONDS_PER_MINUTE)
    } else if seconds < SECONDS_PER_DAY {
        format!(
            "{}h {:02}m",
            seconds / SECONDS_PER_HOUR,
            (seconds % SECONDS_PER_HOUR) / SECONDS_PER_MINUTE
        )
    } else {
        format!(
            "{}d {:02}h",
            seconds / SECONDS_PER_DAY,
            (seconds % SECONDS_PER_DAY) / SECONDS_PER_HOUR
        )
    }
}

fn row(scope: &ScopeFreshness) -> FreshnessRow {
    let children = if scope.has_parent { " (children)" } else { "" };
    FreshnessRow {
        account: scope.account.clone(),
        region: scope.region.clone(),
        service: scope.service.clone(),
        operation: scope.operation.clone(),
        sweep_id: scope.sweep_id.clone(),
        has_parent: scope.has_parent,
        scope: format!(
            "{}/{} {}:{}{children}",
            scope.account, scope.region, scope.service, scope.operation
        ),
        outcome: scope.outcome.as_str(),
        issue: match (scope.failure_reason, scope.provider_code, scope.issue) {
            (
                None | Some(ScopeFailureReason::Unknown | ScopeFailureReason::Transport),
                None,
                Some(issue),
            ) => Some(issue_copy(issue).to_owned()),
            (Some(reason), code, _) => Some(failure_copy(reason, code)),
            (None, _, _) => None,
        },
        age_ms: scope.age_ms,
        age: format_age(scope.age_ms),
        last_complete: scope
            .complete_age_ms
            .map_or_else(|| "never".to_owned(), format_age),
    }
}

fn issue_copy(issue: ScopeIssue) -> &'static str {
    match issue {
        ScopeIssue::ServiceError => "AWS internal error",
        ScopeIssue::NotFound => "HTTP 404",
        ScopeIssue::Throttled => "Throttled",
        ScopeIssue::Timeout => "Timed out",
        ScopeIssue::AccessDenied => "Access denied",
        ScopeIssue::NoEndpoint => "No reviewed endpoint",
        ScopeIssue::Dns => "DNS lookup failed",
    }
}

fn failure_copy(reason: ScopeFailureReason, code: Option<ScopeProviderCode>) -> String {
    let label = match reason {
        ScopeFailureReason::ConfirmedDisabled => "Service disabled",
        ScopeFailureReason::Denied => "Access denied",
        ScopeFailureReason::Prerequisite => "Setup prerequisite not met",
        ScopeFailureReason::Absent => "Provider reported absence during pagination",
        ScopeFailureReason::Throttled => "Throttled",
        ScopeFailureReason::Timeout => "Timed out",
        ScopeFailureReason::Transport => "Transport failure",
        ScopeFailureReason::Decode => "Response decode failure",
        ScopeFailureReason::InputShape => "Provider rejected request shape",
        ScopeFailureReason::Unknown => "Unknown scope failure",
    };
    match code {
        Some(present_code) => format!("{label} ({})", provider_code_copy(present_code)),
        None => label.to_owned(),
    }
}

fn provider_code_copy(code: ScopeProviderCode) -> &'static str {
    match code {
        ScopeProviderCode::OptInRequired => "OptInRequired",
        ScopeProviderCode::OptInRequiredException => "OptInRequiredException",
        ScopeProviderCode::AwsServiceNotEnabledException => "AWSServiceNotEnabledException",
        ScopeProviderCode::ServiceNotEnabledException => "ServiceNotEnabledException",
        ScopeProviderCode::SubscriptionRequiredException => "SubscriptionRequiredException",
        ScopeProviderCode::AccessDenied => "AccessDenied",
        ScopeProviderCode::AccessDeniedException => "AccessDeniedException",
        ScopeProviderCode::Unauthorized => "Unauthorized",
        ScopeProviderCode::UnauthorizedException => "UnauthorizedException",
        ScopeProviderCode::UnauthorizedOperation => "UnauthorizedOperation",
        ScopeProviderCode::UnrecognizedClient => "UnrecognizedClient",
        ScopeProviderCode::UnrecognizedClientException => "UnrecognizedClientException",
        ScopeProviderCode::InvalidClientTokenId => "InvalidClientTokenId",
        ScopeProviderCode::ValidationException => "ValidationException",
        ScopeProviderCode::InvalidParameter => "InvalidParameter",
        ScopeProviderCode::InvalidParameterException => "InvalidParameterException",
        ScopeProviderCode::InvalidParameterValue => "InvalidParameterValue",
        ScopeProviderCode::MalformedQueryString => "MalformedQueryString",
    }
}

impl FreshnessPanel {
    pub fn from_report(report: &ScopeFreshnessReport) -> Self {
        let counts = report.counts;
        let listed = u64::try_from(report.scopes.len()).unwrap_or(u64::MAX);
        Self {
            summary: format!(
                "{} scopes: {} complete, {} partial, {} inaccessible, {} unsupported, {} failed, {} unobserved",
                report.total_scopes,
                counts.complete,
                counts.partial,
                counts.inaccessible,
                counts.unsupported,
                counts.failed,
                counts.unobserved
            ),
            total_scopes: report.total_scopes,
            matching_scopes: report.matching_scopes,
            counts,
            skipped_regions: report.issue_counts.skipped_regions,
            dns_failures: report.issue_counts.dns_failures,
            setup_required: report.issue_counts.setup_required,
            access_denied: report.issue_counts.access_denied,
            rows: report.scopes.iter().map(row).collect(),
            truncated: report.matching_scopes > listed,
        }
    }

    pub async fn load(database: &Database, now_ms: i64, limit: usize) -> Result<Self, ViewError> {
        Ok(Self::from_report(
            &database.scope_freshness(now_ms, limit).await?,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cmdb_view::ScopeOutcome;
    use inventory_read::model::ScopeIssueCounts;

    fn scope(outcome: ScopeOutcome, age_ms: u64, complete_age_ms: Option<u64>) -> ScopeFreshness {
        ScopeFreshness {
            account: "111111111111".to_owned(),
            region: "us-east-1".to_owned(),
            service: "ec2".to_owned(),
            operation: "DescribeVpcs".to_owned(),
            has_parent: false,
            sweep_id: "sweep-1".to_owned(),
            outcome,
            issue: None,
            failure_reason: None,
            provider_code: None,
            observed_at_ms: 0,
            last_complete_at_ms: None,
            age_ms,
            complete_age_ms,
        }
    }

    #[test]
    fn ages_pick_the_largest_two_units() {
        assert_eq!(format_age(0), "0s");
        assert_eq!(format_age(59_999), "59s");
        assert_eq!(format_age(60_000), "1m");
        assert_eq!(format_age(3_599_000), "59m");
        assert_eq!(format_age(3_600_000), "1h 00m");
        assert_eq!(format_age(11_100_000), "3h 05m");
        assert_eq!(format_age(86_400_000), "1d 00h");
        assert_eq!(format_age(187_200_000), "2d 04h");
    }

    #[test]
    fn rows_show_stored_outcome_and_both_ages() {
        let report = ScopeFreshnessReport {
            now_ms: 0,
            scopes: vec![
                scope(ScopeOutcome::Partial, 120_000, Some(3_600_000)),
                scope(ScopeOutcome::Failed, 1_000, None),
            ],
            total_scopes: 2,
            matching_scopes: 2,
            issue_counts: ScopeIssueCounts::default(),
            counts: ScopeOutcomeCounts {
                partial: 1,
                failed: 1,
                ..ScopeOutcomeCounts::default()
            },
        };
        let panel = FreshnessPanel::from_report(&report);
        assert_eq!(
            panel.rows,
            vec![
                FreshnessRow {
                    account: "111111111111".to_owned(),
                    region: "us-east-1".to_owned(),
                    service: "ec2".to_owned(),
                    operation: "DescribeVpcs".to_owned(),
                    sweep_id: "sweep-1".to_owned(),
                    has_parent: false,
                    scope: "111111111111/us-east-1 ec2:DescribeVpcs".to_owned(),
                    outcome: "partial",
                    issue: None,
                    age_ms: 120_000,
                    age: "2m".to_owned(),
                    last_complete: "1h 00m".to_owned(),
                },
                FreshnessRow {
                    account: "111111111111".to_owned(),
                    region: "us-east-1".to_owned(),
                    service: "ec2".to_owned(),
                    operation: "DescribeVpcs".to_owned(),
                    sweep_id: "sweep-1".to_owned(),
                    has_parent: false,
                    scope: "111111111111/us-east-1 ec2:DescribeVpcs".to_owned(),
                    outcome: "failed",
                    issue: None,
                    age_ms: 1_000,
                    age: "1s".to_owned(),
                    last_complete: "never".to_owned(),
                },
            ]
        );
        assert_eq!(
            panel.summary,
            "2 scopes: 0 complete, 1 partial, 0 inaccessible, 0 unsupported, 1 failed, 0 unobserved"
        );
        assert!(!panel.truncated);
    }

    #[test]
    fn issue_display_uses_only_reviewed_fixed_copy() {
        for (issue, expected) in [
            (ScopeIssue::ServiceError, "AWS internal error"),
            (ScopeIssue::NotFound, "HTTP 404"),
            (ScopeIssue::Throttled, "Throttled"),
            (ScopeIssue::Timeout, "Timed out"),
            (ScopeIssue::AccessDenied, "Access denied"),
            (ScopeIssue::NoEndpoint, "No reviewed endpoint"),
            (ScopeIssue::Dns, "DNS lookup failed"),
        ] {
            assert_eq!(issue_copy(issue), expected);
        }
        let mut failed = scope(ScopeOutcome::Failed, 1_000, None);
        failed.issue = Some(ScopeIssue::ServiceError);
        failed.failure_reason = Some(ScopeFailureReason::Transport);
        assert_eq!(row(&failed).issue.as_deref(), Some("AWS internal error"));
        failed.issue = Some(ScopeIssue::NotFound);
        failed.failure_reason = Some(ScopeFailureReason::Unknown);
        let row = row(&failed);
        assert_eq!(row.issue.as_deref(), Some("HTTP 404"));
        assert!(
            !row.issue
                .as_deref()
                .unwrap_or_default()
                .contains("hidden-sentinel")
        );
    }

    #[test]
    fn typed_failure_rows_show_only_fixed_reason_and_allowlisted_code() {
        let mut disabled = scope(ScopeOutcome::Inaccessible, 1_000, None);
        disabled.failure_reason = Some(ScopeFailureReason::ConfirmedDisabled);
        disabled.provider_code = Some(ScopeProviderCode::OptInRequired);
        disabled.issue = Some(ScopeIssue::AccessDenied);
        let mut unknown = scope(ScopeOutcome::Failed, 2_000, None);
        unknown.failure_reason = Some(ScopeFailureReason::Unknown);
        let mut prerequisite = scope(ScopeOutcome::Inaccessible, 1_500, None);
        prerequisite.failure_reason = Some(ScopeFailureReason::Prerequisite);
        let mut absent = scope(ScopeOutcome::Partial, 1_750, None);
        absent.failure_reason = Some(ScopeFailureReason::Absent);

        let report = ScopeFreshnessReport {
            now_ms: 0,
            scopes: vec![disabled, prerequisite, absent, unknown],
            total_scopes: 4,
            matching_scopes: 4,
            issue_counts: ScopeIssueCounts {
                setup_required: 1,
                ..ScopeIssueCounts::default()
            },
            counts: ScopeOutcomeCounts {
                inaccessible: 2,
                partial: 1,
                failed: 1,
                ..ScopeOutcomeCounts::default()
            },
        };
        let panel = FreshnessPanel::from_report(&report);
        assert_eq!(
            panel.rows[0].issue.as_deref(),
            Some("Service disabled (OptInRequired)")
        );
        assert_eq!(
            panel.rows[1].issue.as_deref(),
            Some("Setup prerequisite not met")
        );
        assert_eq!(
            panel.rows[2].issue.as_deref(),
            Some("Provider reported absence during pagination")
        );
        assert_eq!(
            panel.rows[3].issue.as_deref(),
            Some("Unknown scope failure")
        );
        assert!(!panel.rows.iter().any(|row| {
            row.issue
                .as_deref()
                .is_some_and(|text| text.contains("secret"))
        }));
    }

    #[test]
    fn panel_reports_truncation_and_marks_parented_scopes() {
        let mut parented = scope(ScopeOutcome::Complete, 0, Some(0));
        parented.has_parent = true;
        let report = ScopeFreshnessReport {
            now_ms: 0,
            scopes: vec![parented],
            total_scopes: 15,
            matching_scopes: 5,
            counts: ScopeOutcomeCounts {
                complete: 5,
                unobserved: 3,
                inaccessible: 7,
                ..ScopeOutcomeCounts::default()
            },
            issue_counts: ScopeIssueCounts {
                skipped_regions: 1,
                dns_failures: 2,
                setup_required: 3,
                access_denied: 4,
            },
        };
        let panel = FreshnessPanel::from_report(&report);
        assert!(panel.truncated);
        assert_eq!(panel.skipped_regions, 1);
        assert_eq!(panel.dns_failures, 2);
        assert_eq!(panel.setup_required, 3);
        assert_eq!(panel.access_denied, 4);
        assert!(
            panel
                .rows
                .iter()
                .all(|row| row.scope.ends_with("(children)"))
        );
    }

    #[test]

    fn age_boundaries_stay_in_the_lower_bucket() {
        for (age_ms, expected) in [
            (1, "0s"),
            (59_000, "59s"),
            (60_000, "1m"),
            (119_999, "1m"),
            (3_599_999, "59m"),
            (3_600_000, "1h 00m"),
            (3_660_000, "1h 01m"),
            (86_399_999, "23h 59m"),
            (86_400_000, "1d 00h"),
            (900_000, "15m"),
        ] {
            assert_eq!(format_age(age_ms), expected, "{age_ms}");
        }
    }

    #[test]
    fn very_old_scopes_use_whole_days() {
        assert_eq!(format_age(u64::MAX), "213503982334d 14h");
        assert_eq!(format_age(1_000_000_000 * 3_600_000), "41666666d 16h");
    }

    #[test]
    fn rows_name_each_outcome_in_the_summary() {
        let outcomes = [
            ScopeOutcome::Complete,
            ScopeOutcome::Partial,
            ScopeOutcome::Inaccessible,
            ScopeOutcome::Unsupported,
            ScopeOutcome::Failed,
            ScopeOutcome::Unobserved,
        ];
        let labels = [
            "complete",
            "partial",
            "inaccessible",
            "unsupported",
            "failed",
            "unobserved",
        ];
        let mut report = ScopeFreshnessReport {
            now_ms: 0,
            scopes: vec![],
            total_scopes: 6,
            matching_scopes: 6,
            issue_counts: ScopeIssueCounts::default(),
            counts: ScopeOutcomeCounts {
                complete: 1,
                partial: 2,
                inaccessible: 3,
                unsupported: 4,
                failed: 5,
                unobserved: 6,
            },
        };
        for ((outcome, label), index) in outcomes.into_iter().zip(labels).zip(0u64..) {
            report.scopes.push(scope(outcome, 0, Some(0)));
            let panel = FreshnessPanel::from_report(&report);
            let row = panel.rows.last();
            assert_eq!(row.map(|item_row| item_row.outcome), Some(label));
            assert_eq!(row.map(|item_row| item_row.age.as_str()), Some("0s"));
            let summary_count = panel.summary.rsplit_once(':').and_then(|(_, counts)| {
                counts.split(", ").find_map(|entry| {
                    entry
                        .strip_suffix(label)
                        .and_then(|count| count.trim().parse::<u64>().ok())
                })
            });
            assert_eq!(
                summary_count,
                Some(index.saturating_add(1)),
                "{}",
                panel.summary
            );
        }
        assert_eq!(
            FreshnessPanel::from_report(&report).summary,
            "6 scopes: 1 complete, 2 partial, 3 inaccessible, 4 unsupported, 5 failed, 6 unobserved"
        );
    }
}
