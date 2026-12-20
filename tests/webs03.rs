//! Public API exercises for the deployed webs03 EBS gp3 excess-performance slice.
//! Deterministic fixtures only; no I/O. Consumer publication is covered by the
//! crate's webs03::deployment tests, not duplicated as another integration target.

use inventory_assessment::waste::webs03::{
    assess, published_micros, rule_for, Assessment, AwsSource, CheckId, DependencyScope,
    DeploymentEvidence, EvidenceUnit, ExcessPrice, Exclusion, NotAssessedReason,
    ProtectionStatus, Remediation, RetentionStatus, Unpriced, VolumeEvidence, VolumeKind,
};

fn evidence(
    check: CheckId,
    provisioned: i128,
    observed: Option<i128>,
    lookback_days: Option<u16>,
) -> DeploymentEvidence {
    let rule = rule_for(check);
    DeploymentEvidence {
        volume: VolumeEvidence {
            provisioned,
            max_observed: observed,
            lookback_days,
        },
        kind: Some(rule.eligible_kind),
        config_source: Some(rule.config_source),
        metric_source: Some(rule.metric_source),
        unit: Some(rule.unit),
        scope: DependencyScope::Known,
        protection: ProtectionStatus::Unprotected,
        retention: RetentionStatus::None,
    }
}

fn price(priced_quantity: i128, monthly_micros: i128) -> Option<ExcessPrice> {
    Some(ExcessPrice {
        priced_quantity,
        monthly_micros,
    })
}

#[test]
fn throughput_isolates_its_own_id_evidence_and_price() {
    let check = CheckId::ExcessThroughput;
    let input = evidence(check, 500, Some(120), Some(30));
    let result = assess(check, input, price(375, 2625));
    assert_eq!(result, Assessment::Priced { excess: 375, monthly_micros: 2625 });
    assert_eq!(published_micros(result), Some(2625));
    assert_eq!(rule_for(check).id(), "webs03.excess_gp3_throughput");
    assert_eq!(input.unit, Some(EvidenceUnit::ThroughputMibs));
    assert_eq!(
        assess(CheckId::ExcessIops, input, price(375, 2625)),
        Assessment::NotAssessed(NotAssessedReason::UnitMismatch),
    );
}

#[test]
fn iops_isolates_its_own_id_evidence_and_price() {
    let check = CheckId::ExcessIops;
    let input = evidence(check, 5000, Some(2900), Some(30));
    let result = assess(check, input, price(2000, 8000));
    assert_eq!(result, Assessment::Priced { excess: 2000, monthly_micros: 8000 });
    assert_eq!(published_micros(result), Some(8000));
    assert_eq!(rule_for(check).id(), "webs03.excess_gp3_iops");
    assert_eq!(input.unit, Some(EvidenceUnit::Iops));
    assert_eq!(
        assess(CheckId::ExcessThroughput, input, price(2000, 8000)),
        Assessment::NotAssessed(NotAssessedReason::UnitMismatch),
    );
}

#[test]
fn active_counterexamples_never_match_either_id() {
    for (check, provisioned, observed) in [
        (CheckId::ExcessThroughput, 500, 126),
        (CheckId::ExcessIops, 5000, 3001),
    ] {
        let result = assess(check, evidence(check, provisioned, Some(observed), Some(30)), None);
        assert_eq!(result, Assessment::BelowThreshold);
        assert_eq!(published_micros(result), None);
    }
}

#[test]
fn adverse_after_accepted_leaves_no_stale_claim() {
    let check = CheckId::ExcessThroughput;
    let accepted = assess(check, evidence(check, 500, Some(120), Some(30)), price(375, 2625));
    assert_eq!(published_micros(accepted), Some(2625));

    let missing_observation = evidence(check, 500, None, Some(30));
    let short_interval = evidence(check, 500, Some(120), Some(29));
    let missing_interval = evidence(check, 500, Some(120), None);
    let missing_kind = DeploymentEvidence { kind: None, ..evidence(check, 500, Some(120), Some(30)) };
    let missing_source = DeploymentEvidence {
        config_source: None,
        ..evidence(check, 500, Some(120), Some(30))
    };
    let unknown_scope = DeploymentEvidence {
        scope: DependencyScope::Unknown,
        ..evidence(check, 500, Some(120), Some(30))
    };
    for (input, reason) in [
        (missing_observation, NotAssessedReason::MissingObservation),
        (short_interval, NotAssessedReason::InsufficientLookback),
        (missing_interval, NotAssessedReason::InsufficientLookback),
        (missing_kind, NotAssessedReason::MissingRequiredField),
        (missing_source, NotAssessedReason::MissingRequiredField),
        (unknown_scope, NotAssessedReason::UnknownDependencyScope),
    ] {
        let rejected = assess(check, input, price(375, 2625));
        assert_eq!(rejected, Assessment::NotAssessed(reason));
        assert_eq!(published_micros(rejected), None);
    }

    let active = assess(check, evidence(check, 500, Some(126), Some(30)), price(375, 2625));
    assert_eq!(active, Assessment::BelowThreshold);
    assert_eq!(published_micros(active), None);
}

#[test]
fn rule_table_is_complete_and_stable() {
    let throughput = rule_for(CheckId::ExcessThroughput);
    let iops = rule_for(CheckId::ExcessIops);
    assert_eq!(throughput.id(), "webs03.excess_gp3_throughput");
    assert_eq!(iops.id(), "webs03.excess_gp3_iops");
    assert_eq!((throughput.threshold, iops.threshold), (125, 3000));
    assert_eq!((throughput.lookback_days, iops.lookback_days), (30, 30));
    for rule in [throughput, iops] {
        assert_eq!(rule.eligible_kind, VolumeKind::Gp3);
        assert_eq!(rule.config_source, AwsSource::Config);
        assert_eq!(rule.metric_source, AwsSource::CloudWatch);
        assert!(rule.honor_protection);
        assert!(rule.honor_retention);
        assert!(!rule.remediation_guidance().is_empty());
    }
    assert_eq!(throughput.remediation, Remediation::ReduceThroughput);
    assert_eq!(iops.remediation, Remediation::ReduceIops);
}

#[test]
fn unpriced_reason_is_explicit_not_zero() {
    let check = CheckId::ExcessThroughput;
    let input = evidence(check, 500, Some(120), Some(30));
    let no_rate = assess(check, input, None);
    assert_eq!(
        no_rate,
        Assessment::Unpriced { excess: 375, reason: Unpriced::NoProvenRate },
    );
    assert_eq!(published_micros(no_rate), None);
    let mismatch = assess(check, input, price(374, 2625));
    assert_eq!(
        mismatch,
        Assessment::Unpriced { excess: 375, reason: Unpriced::QuantityMismatch },
    );
    assert_eq!(published_micros(mismatch), None);
}

#[test]
fn exact_thresholds_and_exclusions_are_fail_closed() {
    for (check, threshold, below) in [
        (CheckId::ExcessThroughput, 125, 120),
        (CheckId::ExcessIops, 3000, 2900),
    ] {
        assert_eq!(
            assess(check, evidence(check, threshold, Some(below), Some(30)), None),
            Assessment::BelowThreshold,
        );
        assert_eq!(
            assess(check, evidence(check, threshold + 1, Some(threshold), Some(30)), price(1, 7)),
            Assessment::Priced { excess: 1, monthly_micros: 7 },
        );
        assert_eq!(
            assess(check, evidence(check, threshold + 1, Some(threshold + 1), Some(30)), None),
            Assessment::BelowThreshold,
        );

        let protected = DeploymentEvidence {
            protection: ProtectionStatus::Protected,
            ..evidence(check, threshold + 1, Some(below), Some(30))
        };
        let retained = DeploymentEvidence {
            retention: RetentionStatus::Retained,
            ..evidence(check, threshold + 1, Some(below), Some(30))
        };
        assert_eq!(assess(check, protected, price(1, 7)), Assessment::Excluded(Exclusion::Protection));
        assert_eq!(assess(check, retained, price(1, 7)), Assessment::Excluded(Exclusion::Retention));
        assert_eq!(published_micros(assess(check, protected, price(1, 7))), None);
        assert_eq!(published_micros(assess(check, retained, price(1, 7))), None);
    }
}
