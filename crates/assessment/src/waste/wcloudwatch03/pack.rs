//! wcloudwatch03 consumer boundary: pack-level evaluation over the two
//! CloudWatch check IDs.
//!
//! The one public API is [`evaluate_pack`]: it runs the pure `classify` core
//! for each (check, subject) pair, keeps only that ID's own evidence and priced
//! component, drops duplicates by stable (check ID, subject) key so no subject
//! is ever double counted, and applies all-or-nothing failure: one malformed or
//! missing-evidence item fails the whole pack closed rather than publishing
//! partial results. Output is deterministically sorted by ID then subject.
//! Duplicate evidence and protection/retention exclusions never produce a
//! savings claim.

use super::{
    CheckId, Classification, CloudWatchEvidence, CloudWatchPolicy, ExclusionReason,
    NotAssessedReason, classify,
};

/// Hard cap on pack inputs so a runaway caller is rejected, not absorbed.
pub const MAX_PACK_ITEMS: usize = 256;

/// A stable subject identity: one AWS resource in one account/region.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SubjectKey {
    pub account: String,
    pub region: String,
    pub resource_id: String,
}

impl SubjectKey {
    /// Fail-closed constructor: no empty component is accepted, and every
    /// component is length-bounded.
    pub fn new(
        account: impl Into<String>,
        region: impl Into<String>,
        resource_id: impl Into<String>,
    ) -> Option<Self> {
        let account = account.into();
        let region = region.into();
        let resource_id = resource_id.into();
        const MAX_LEN: usize = 512;
        if account.is_empty() || region.is_empty() || resource_id.is_empty() {
            return None;
        }
        if account.len() > MAX_LEN || region.len() > MAX_LEN || resource_id.len() > MAX_LEN {
            return None;
        }
        Some(Self {
            account,
            region,
            resource_id,
        })
    }
}

/// One inbound pack entry: which check to run, against which subject, with the
/// evidence observed for that subject.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackInput {
    pub check: CheckId,
    pub subject: SubjectKey,
    /// Timestamp of this input's observation; the price quote must have been
    /// resolved for the same UTC calendar date.
    pub observed_at_ms: u64,
    pub evidence: CloudWatchEvidence,
}

/// Why a pack was refused outright.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackRejection {
    /// More than [`MAX_PACK_ITEMS`] entries.
    TooManyItems,
    /// An entry failed closed: unknown or partial evidence is never a negative
    /// or a zero, and never a silent drop.
    NotAssessed(NotAssessedReason),
    ConflictingDuplicate,
}

/// One published pack finding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    /// The stable check ID string, e.g. `"wcloudwatch03.unused_custom_metrics"`.
    pub check_id: &'static str,
    pub subject: SubjectKey,
    /// Monthly savings in USD micros; present only for priced
    /// results.
    pub monthly_savings: i128,
    /// Remediation guidance; blocked whenever an exclusion applies.
    pub remediation: &'static str,
}

impl Finding {
    /// Cleanup guidance is suppressed whenever protection or retention blocks
    /// it.
    pub fn cleanup_blocked(&self, classification: Classification) -> bool {
        matches!(
            classification,
            Classification::Excluded(ExclusionReason::Protection)
                | Classification::Excluded(ExclusionReason::Retention)
        )
    }
}

/// Outcome for one pack: either published findings or a single refusal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackOutcome {
    Published(Vec<Finding>),
    Rejected(PackRejection),
}

fn classify_input(input: &PackInput, policy: CloudWatchPolicy) -> Classification {
    if input.evidence.rate_quote.is_some_and(|quote| {
        !quote.matches_observation(input.check, &input.subject.region, input.observed_at_ms)
    }) {
        return Classification::NotAssessed(NotAssessedReason::MissingRate);
    }
    classify(input.check, input.evidence, policy)
}

fn classified_amount(input: &PackInput, policy: CloudWatchPolicy) -> Option<i128> {
    match classify_input(input, policy) {
        Classification::Priced { monthly_savings } => Some(monthly_savings),
        _ => None,
    }
}

fn has_conflicting_duplicate(inputs: &[PackInput], policy: CloudWatchPolicy) -> bool {
    inputs.iter().enumerate().any(|(index, input)| {
        inputs.get(index.saturating_add(1)..).is_some_and(|later| {
            later.iter().any(|candidate| {
                candidate.check == input.check
                    && candidate.subject == input.subject
                    && classified_amount(candidate, policy) != classified_amount(input, policy)
            })
        })
    })
}

/// The consumer boundary: classify every entry through the one shared core,
/// then publish or refuse the whole pack. Never publishes a partial result.
pub fn evaluate_pack(inputs: &[PackInput], policy: CloudWatchPolicy) -> PackOutcome {
    if inputs.len() > MAX_PACK_ITEMS {
        return PackOutcome::Rejected(PackRejection::TooManyItems);
    }
    if has_conflicting_duplicate(inputs, policy) {
        return PackOutcome::Rejected(PackRejection::ConflictingDuplicate);
    }
    let mut findings: Vec<Finding> = Vec::new();
    for input in inputs {
        match classify_input(input, policy) {
            Classification::Priced { monthly_savings } => findings.push(Finding {
                check_id: input.check.as_str(),
                subject: input.subject.clone(),
                monthly_savings,
                remediation: input.check.remediation(),
            }),
            Classification::BelowThreshold { .. } => {}
            Classification::NotEligible => {}
            Classification::Excluded(_) => {}
            Classification::NotAssessed(reason) => {
                return PackOutcome::Rejected(PackRejection::NotAssessed(reason));
            }
        }
    }
    findings.sort_by(|a, b| (a.check_id, &a.subject).cmp(&(b.check_id, &b.subject)));
    findings.dedup_by(|a, b| a.check_id == b.check_id && a.subject == b.subject);
    PackOutcome::Published(findings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::waste::wcloudwatch03::{
        AlarmKind, CloudWatchRateQuote, NamespaceClass, ResourceKind,
    };

    fn subject(id: &str) -> SubjectKey {
        SubjectKey {
            account: "111122223333".to_owned(),
            region: "us-east-1".to_owned(),
            resource_id: id.to_owned(),
        }
    }

    fn test_published(outcome: PackOutcome) -> Vec<Finding> {
        let is_published = matches!(outcome, PackOutcome::Published(_));
        assert!(is_published, "unexpected pack rejection: {outcome:?}");
        match outcome {
            PackOutcome::Published(findings) => findings,
            PackOutcome::Rejected(_) => std::process::abort(),
        }
    }

    fn metric_evidence(count: i128) -> CloudWatchEvidence {
        CloudWatchEvidence {
            resource_kind: ResourceKind::CustomMetric,
            namespace_class: NamespaceClass::CustomNamespace,
            unused_metric_count: count,
            datapoints: Some(0),
            metric_reads: Some(0),
            dashboard_references: Some(0),
            metric_queries: Some(0),
            dependency_references: Some(0),
            alarm_kind: None,
            alarm_metric_present: None,
            alarm_target_exists: None,
            required_notification: None,
            orphaned_alarm_count: None,
            lookback_days: Some(30),
            rate_quote: Some(CloudWatchRateQuote::test_fixture(
                CheckId::UnusedCustomMetrics,
                "us-east-1",
                2_000_000,
            )),
            rate_failure: None,
            protection: Some(false),
            retention_days: Some(1),
        }
    }

    fn alarm_evidence(count: i128) -> CloudWatchEvidence {
        CloudWatchEvidence {
            resource_kind: ResourceKind::Alarm,
            namespace_class: NamespaceClass::CustomNamespace,
            unused_metric_count: 0,
            datapoints: None,
            metric_reads: None,
            dashboard_references: None,
            metric_queries: None,
            dependency_references: Some(0),
            alarm_kind: Some(AlarmKind::StandardResolution),
            alarm_metric_present: Some(false),
            alarm_target_exists: Some(false),
            required_notification: Some(false),
            orphaned_alarm_count: Some(count),
            lookback_days: Some(14),
            rate_quote: Some(CloudWatchRateQuote::test_fixture(
                CheckId::OrphanedPaidAlarms,
                "us-east-1",
                10_000_000,
            )),
            rate_failure: None,
            protection: Some(false),
            retention_days: None,
        }
    }

    #[test]
    fn pack_publishes_one_finding_per_priced_subject() {
        let inputs = vec![
            PackInput {
                check: CheckId::UnusedCustomMetrics,
                subject: subject("metric/app/latency"),
                observed_at_ms: 1_735_689_600_000,
                evidence: metric_evidence(40),
            },
            PackInput {
                check: CheckId::OrphanedPaidAlarms,
                subject: subject("alarm/orphaned"),
                observed_at_ms: 1_735_689_600_000,
                evidence: alarm_evidence(3),
            },
        ];
        let out = evaluate_pack(&inputs, CloudWatchPolicy::default_policy());
        let expected = [
            ("wcloudwatch03.orphaned_paid_alarms", 30_000_000),
            ("wcloudwatch03.unused_custom_metrics", 80_000_000),
        ];
        let findings = test_published(out);
        assert_eq!(findings.len(), expected.len());
        for (finding, (check_id, savings)) in findings.iter().zip(expected) {
            assert_eq!(finding.check_id, check_id);
            assert_eq!(finding.monthly_savings, savings);
        }
    }

    #[test]
    fn conflicting_duplicate_amounts_are_rejected_in_either_order() {
        let first = PackInput {
            check: CheckId::UnusedCustomMetrics,
            subject: subject("metric/app/conflict"),
            observed_at_ms: 1_735_689_600_000,
            evidence: metric_evidence(40),
        };
        let second = PackInput {
            check: CheckId::UnusedCustomMetrics,
            subject: subject("metric/app/conflict"),
            observed_at_ms: 1_735_689_600_000,
            evidence: metric_evidence(50),
        };
        let policy = CloudWatchPolicy::default_policy();
        assert_eq!(
            evaluate_pack(&[first.clone(), second.clone()], policy),
            PackOutcome::Rejected(PackRejection::ConflictingDuplicate)
        );
        assert_eq!(
            evaluate_pack(&[second, first], policy),
            PackOutcome::Rejected(PackRejection::ConflictingDuplicate)
        );
    }

    #[test]
    fn duplicate_evidence_yields_one_finding_per_subject_and_id() {
        let entry = PackInput {
            check: CheckId::UnusedCustomMetrics,
            subject: subject("metric/app/latency"),
            observed_at_ms: 1_735_689_600_000,
            evidence: metric_evidence(40),
        };
        let inputs = vec![entry.clone(), entry.clone(), entry];
        let out = evaluate_pack(&inputs, CloudWatchPolicy::default_policy());
        let findings = test_published(out);
        assert_eq!(findings.len(), 1);
        assert_eq!(
            findings.first().map(|finding| finding.monthly_savings),
            Some(80_000_000)
        );
    }

    #[test]
    fn quote_region_must_match_pack_subject() {
        let mut evidence = metric_evidence(40);
        evidence.rate_quote = Some(CloudWatchRateQuote::test_fixture(
            CheckId::UnusedCustomMetrics,
            "eu-west-1",
            2_000_000,
        ));
        let inputs = [PackInput {
            check: CheckId::UnusedCustomMetrics,
            subject: subject("metric/eu-west-1"),
            observed_at_ms: 1_735_689_600_000,
            evidence,
        }];
        assert_eq!(
            evaluate_pack(&inputs, CloudWatchPolicy::default_policy()),
            PackOutcome::Rejected(PackRejection::NotAssessed(NotAssessedReason::MissingRate))
        );
    }

    #[test]
    fn missing_rate_evidence_is_rejected_not_mispriced_for_each_check() {
        let mut metric = metric_evidence(40);
        metric.rate_quote = None;
        let mut alarm = alarm_evidence(3);
        alarm.rate_quote = None;
        let policy = CloudWatchPolicy::default_policy();
        for (check, evidence) in [
            (CheckId::UnusedCustomMetrics, metric),
            (CheckId::OrphanedPaidAlarms, alarm),
        ] {
            let input = PackInput {
                check,
                subject: subject("missing-price"),
                observed_at_ms: 1_735_689_600_000,
                evidence,
            };
            assert_eq!(
                evaluate_pack(&[input], policy),
                PackOutcome::Rejected(PackRejection::NotAssessed(NotAssessedReason::MissingRate)),
            );
        }
    }

    #[test]
    fn all_or_nothing_on_missing_evidence() {
        let mut bad = metric_evidence(40);
        bad.rate_quote = None;
        let inputs = vec![
            PackInput {
                check: CheckId::UnusedCustomMetrics,
                subject: subject("metric/good"),
                observed_at_ms: 1_735_689_600_000,
                evidence: metric_evidence(40),
            },
            PackInput {
                check: CheckId::UnusedCustomMetrics,
                subject: subject("metric/bad"),
                observed_at_ms: 1_735_689_600_000,
                evidence: bad,
            },
        ];
        let out = evaluate_pack(&inputs, CloudWatchPolicy::default_policy());
        assert_eq!(
            out,
            PackOutcome::Rejected(PackRejection::NotAssessed(NotAssessedReason::MissingRate))
        );
    }

    #[test]
    fn oversized_pack_is_rejected_not_truncated() {
        let inputs: Vec<PackInput> = (0..=MAX_PACK_ITEMS)
            .map(|i| PackInput {
                check: CheckId::UnusedCustomMetrics,
                subject: subject(&format!("metric/{i}")),
                observed_at_ms: 1_735_689_600_000,
                evidence: metric_evidence(1),
            })
            .collect();
        let out = evaluate_pack(&inputs, CloudWatchPolicy::default_policy());
        assert_eq!(out, PackOutcome::Rejected(PackRejection::TooManyItems));
    }

    #[test]
    fn excluded_subjects_produce_no_findings() {
        let mut protected = metric_evidence(40);
        protected.protection = Some(true);
        let mut retained = metric_evidence(40);
        retained.retention_days = Some(30);
        let inputs = vec![
            PackInput {
                check: CheckId::UnusedCustomMetrics,
                subject: subject("metric/protected"),
                observed_at_ms: 1_735_689_600_000,
                evidence: protected,
            },
            PackInput {
                check: CheckId::UnusedCustomMetrics,
                subject: subject("metric/retained"),
                observed_at_ms: 1_735_689_600_000,
                evidence: retained,
            },
        ];
        let out = evaluate_pack(&inputs, CloudWatchPolicy::default_policy());
        assert_eq!(out, PackOutcome::Published(Vec::new()));
    }

    #[test]
    fn output_is_deterministically_sorted() {
        let inputs = vec![
            PackInput {
                check: CheckId::OrphanedPaidAlarms,
                subject: subject("alarm/b"),
                observed_at_ms: 1_735_689_600_000,
                evidence: alarm_evidence(1),
            },
            PackInput {
                check: CheckId::OrphanedPaidAlarms,
                subject: subject("alarm/a"),
                observed_at_ms: 1_735_689_600_000,
                evidence: alarm_evidence(1),
            },
            PackInput {
                check: CheckId::UnusedCustomMetrics,
                subject: subject("metric/z"),
                observed_at_ms: 1_735_689_600_000,
                evidence: metric_evidence(1),
            },
        ];
        let out = evaluate_pack(&inputs, CloudWatchPolicy::default_policy());
        let findings = test_published(out);
        let ids: Vec<(&str, &str)> = findings
            .iter()
            .map(|f| (f.check_id, f.subject.resource_id.as_str()))
            .collect();
        assert_eq!(
            ids,
            vec![
                ("wcloudwatch03.orphaned_paid_alarms", "alarm/a"),
                ("wcloudwatch03.orphaned_paid_alarms", "alarm/b"),
                ("wcloudwatch03.unused_custom_metrics", "metric/z"),
            ]
        );
    }

    #[test]
    fn cleanup_blocked_reports_exclusions() {
        let f = Finding {
            check_id: "wcloudwatch03.unused_custom_metrics",
            subject: subject("metric/x"),
            monthly_savings: 80,
            remediation: "x",
        };
        assert!(f.cleanup_blocked(Classification::Excluded(ExclusionReason::Protection)));
        assert!(f.cleanup_blocked(Classification::Excluded(ExclusionReason::Retention)));
        assert!(!f.cleanup_blocked(Classification::Priced {
            monthly_savings: 80
        }));
    }

    #[test]
    fn empty_subject_components_are_rejected() {
        assert!(SubjectKey::new("", "us-east-1", "x").is_none());
        assert!(SubjectKey::new("111122223333", "", "x").is_none());
        assert!(SubjectKey::new("111122223333", "us-east-1", "").is_none());
    }
}
