#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/waste/wnetwork08/core.rs"]
mod production_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

use production_core::{
    assess,
    assess_spec,
    finding_spec,
    interval_valid_spec,
    meets_threshold_spec,
    price_valid_spec,
    resource_kind_matches,
    Assessment,
    DependencyScope,
    EvidenceSource,
    Finding,
    NotAssessedReason,
    ObservationInterval,
    PolicyId,
    Remediation,
    ResourceKind,
    SubjectEvidence,
    Unit,
    UnpricedReason,
    POLICY,
};

#[cfg(inventory_verus)]
pub open spec fn evidence_spec(subject: u64, bytes: Option<i128>) -> SubjectEvidence {
    SubjectEvidence {
        subject,
        assessment_at_unix_ms: 1_748_736_000_000,
        kind: Some(ResourceKind::NatGateway),
        interval: Some(
            ObservationInterval {
                start_unix_ms: 1_748_735_940_000,
                end_unix_ms: 1_748_736_000_000,
            },
        ),
        source: Some(EvidenceSource::AwsVpcFlowLogs),
        scope: Some(DependencyScope::CrossZoneNat),
        cross_zone_nat_bytes: bytes,
        active_counterexample: false,
        cleanup_protected: false,
    }
}

fn evidence(subject: u64, bytes: Option<i128>) -> (result: SubjectEvidence)
    ensures
        result == evidence_spec(subject, bytes),
{
    SubjectEvidence {
        subject,
        assessment_at_unix_ms: 1_748_736_000_000,
        kind: Some(ResourceKind::NatGateway),
        interval: Some(
            ObservationInterval {
                start_unix_ms: 1_748_735_940_000,
                end_unix_ms: 1_748_736_000_000,
            },
        ),
        source: Some(EvidenceSource::AwsVpcFlowLogs),
        scope: Some(DependencyScope::CrossZoneNat),
        cross_zone_nat_bytes: bytes,
        active_counterexample: false,
        cleanup_protected: false,
    }
}

#[cfg(inventory_verus)]
pub open spec fn expected_finding_spec(subject: u64, bytes: i128) -> Finding {
    Finding {
        id: PolicyId::UnnecessaryCrossZoneNatBytes,
        subject,
        interval: ObservationInterval {
            start_unix_ms: 1_748_735_940_000,
            end_unix_ms: 1_748_736_000_000,
        },
        source: EvidenceSource::AwsVpcFlowLogs,
        scope: DependencyScope::CrossZoneNat,
        unit: Unit::Bytes,
        bytes,
        remediation: Some(Remediation::ReviewCrossZoneRouting),
    }
}

fn expected_finding(subject: u64, bytes: i128) -> (result: Finding)
    ensures
        result == expected_finding_spec(subject, bytes),
{
    Finding {
        id: PolicyId::UnnecessaryCrossZoneNatBytes,
        subject,
        interval: ObservationInterval {
            start_unix_ms: 1_748_735_940_000,
            end_unix_ms: 1_748_736_000_000,
        },
        source: EvidenceSource::AwsVpcFlowLogs,
        scope: DependencyScope::CrossZoneNat,
        unit: Unit::Bytes,
        bytes,
        remediation: Some(Remediation::ReviewCrossZoneRouting),
    }
}

fn deployed_example_isolated_and_unpriced() {
    let input = evidence(7, Some(2_000_000_000));
    let result = assess(POLICY, input, None);
    let expected = Assessment::Unpriced {
        finding: expected_finding(7, 2_000_000_000),
        reason: UnpricedReason::PriceUnavailable,
    };
    assert(result == expected);
}

fn required_evidence_removal_is_not_assessed() {
    let missing_kind = SubjectEvidence {
        kind: None,
        active_counterexample: true,
        ..evidence(1, Some(2_000_000_000))
    };
    let missing_interval = SubjectEvidence {
        interval: None,
        active_counterexample: true,
        ..evidence(2, Some(2_000_000_000))
    };
    let missing_source = SubjectEvidence {
        source: None,
        active_counterexample: true,
        ..evidence(3, Some(2_000_000_000))
    };
    let missing_scope = SubjectEvidence {
        scope: None,
        active_counterexample: true,
        ..evidence(4, Some(2_000_000_000))
    };
    let missing_bytes = SubjectEvidence { active_counterexample: true, ..evidence(5, None) };
    let stale_interval = SubjectEvidence {
        interval: Some(ObservationInterval { start_unix_ms: 1_000, end_unix_ms: 61_000 }),
        active_counterexample: true,
        ..evidence(8, Some(2_000_000_000))
    };
    let future_interval = SubjectEvidence {
        interval: Some(
            ObservationInterval {
                start_unix_ms: 1_748_736_000_001,
                end_unix_ms: 1_748_736_060_001,
            },
        ),
        active_counterexample: true,
        ..evidence(9, Some(2_000_000_000))
    };
    let missing_bytes_wrong_source = SubjectEvidence {
        source: Some(EvidenceSource::Other),
        active_counterexample: true,
        ..evidence(6, None)
    };
    let missing_kind_result = assess(POLICY, missing_kind, None);
    let missing_interval_result = assess(POLICY, missing_interval, None);
    let missing_source_result = assess(POLICY, missing_source, None);
    let missing_scope_result = assess(POLICY, missing_scope, None);
    let missing_bytes_result = assess(POLICY, missing_bytes, None);
    let missing_bytes_wrong_source_result = assess(POLICY, missing_bytes_wrong_source, None);
    let stale_interval_result = assess(POLICY, stale_interval, None);
    let future_interval_result = assess(POLICY, future_interval, None);
    assert(missing_kind_result == Assessment::NotAssessed {
        subject: 1,
        reason: NotAssessedReason::MissingEligibleKind,
    });
    assert(missing_interval_result == Assessment::NotAssessed {
        subject: 2,
        reason: NotAssessedReason::MissingInterval,
    });
    assert(missing_source_result == Assessment::NotAssessed {
        subject: 3,
        reason: NotAssessedReason::MissingSource,
    });
    assert(missing_scope_result == Assessment::NotAssessed {
        subject: 4,
        reason: NotAssessedReason::MissingDependencyScope,
    });
    assert(missing_bytes_result == Assessment::NotAssessed {
        subject: 5,
        reason: NotAssessedReason::MissingBytes,
    });
    assert(missing_bytes_wrong_source_result == Assessment::NotAssessed {
        subject: 6,
        reason: NotAssessedReason::MissingBytes,
    });
    assert(stale_interval_result == Assessment::NotAssessed {
        subject: 8,
        reason: NotAssessedReason::InvalidInterval,
    });
    assert(future_interval_result == Assessment::NotAssessed {
        subject: 9,
        reason: NotAssessedReason::InvalidInterval,
    });
}

fn active_counterexample_and_recovery_are_state_independent() {
    let valid_input = evidence(9, Some(2_000_000_000));
    let valid = assess(POLICY, valid_input, None);
    let active_input = SubjectEvidence { active_counterexample: true, ..valid_input };
    let rejected = assess(POLICY, active_input, None);
    let recovered = assess(POLICY, valid_input, None);
    let active_source = SubjectEvidence {
        source: Some(EvidenceSource::Other),
        active_counterexample: true,
        ..valid_input
    };
    let active_scope = SubjectEvidence {
        scope: Some(DependencyScope::Other),
        active_counterexample: true,
        ..valid_input
    };
    assert(valid == assess_spec(POLICY, valid_input, None));
    assert(rejected == Assessment::NoMatch);
    let active_source_result = assess(POLICY, active_source, None);
    let active_scope_result = assess(POLICY, active_scope, None);
    assert(active_source_result == Assessment::NoMatch);
    assert(active_scope_result == Assessment::NoMatch);
    assert(recovered == valid);
    assert(valid != rejected);
}

fn threshold_either_side(bytes: i128)
    requires
        0 <= bytes,
        bytes < POLICY.threshold_bytes,
{
    let input = evidence(10, Some(bytes));
    let result = assess(POLICY, input, None);
    assert(result == Assessment::BelowThreshold { subject: 10, observed_bytes: bytes });
}

fn exact_threshold_is_evidenced_but_unpriced() {
    let input = evidence(11, Some(POLICY.threshold_bytes));
    let result = assess(POLICY, input, None);
    let expected = Assessment::Unpriced {
        finding: expected_finding(11, POLICY.threshold_bytes),
        reason: UnpricedReason::PriceUnavailable,
    };
    assert(result == expected);
}

fn protection_and_unpriced_adverse_cases() {
    let protected_input = SubjectEvidence {
        cleanup_protected: true,
        ..evidence(12, Some(2_000_000_000))
    };
    let protected = assess(POLICY, protected_input, None);
    let protected_finding = Finding { remediation: None, ..expected_finding(12, 2_000_000_000) };
    assert(protected == Assessment::Unpriced {
        finding: protected_finding,
        reason: UnpricedReason::ProtectionBlocksCleanup,
    });
    let missing_price_input = evidence(13, Some(2_000_000_000));
    let missing_price = assess(POLICY, missing_price_input, None);
    let missing_price_expected = Assessment::Unpriced {
        finding: expected_finding(13, 2_000_000_000),
        reason: UnpricedReason::PriceUnavailable,
    };
    assert(missing_price == missing_price_expected);
}

fn active_rejects_after_valid_input() {
    let valid = evidence(15, Some(2_000_000_000));
    let first = assess(POLICY, valid, None);
    let mut active = valid;
    active.active_counterexample = true;
    let rejected = assess(POLICY, active, None);
    let first_expected = Assessment::Unpriced {
        finding: expected_finding(15, 2_000_000_000),
        reason: UnpricedReason::PriceUnavailable,
    };
    assert(first == first_expected);
    assert(rejected == Assessment::NoMatch);
}

fn protected_finding_has_no_remediation_and_no_amount() {
    let mut input = evidence(16, Some(2_000_000_000));
    input.cleanup_protected = true;
    let result = assess(POLICY, input, None);
    let expected = Assessment::Unpriced {
        finding: Finding { remediation: None, ..expected_finding(16, 2_000_000_000) },
        reason: UnpricedReason::ProtectionBlocksCleanup,
    };
    assert(result == expected);
}

fn inventory_and_evidence_kind_channels_must_both_be_nat() {
    let both_nat = resource_kind_matches(true, Some(ResourceKind::NatGateway));
    let wrong_inventory_kind = resource_kind_matches(false, Some(ResourceKind::NatGateway));
    let wrong_evidence_kind = resource_kind_matches(true, Some(ResourceKind::Other));
    let missing_evidence_kind = resource_kind_matches(true, None);
    assert(both_nat);
    assert(!wrong_inventory_kind);
    assert(!wrong_evidence_kind);
    assert(!missing_evidence_kind);
}

fn kind_mismatch_never_produces_a_finding() {
    let input = SubjectEvidence {
        kind: Some(ResourceKind::Other),
        ..evidence(17, Some(2_000_000_000))
    };
    let result = assess(POLICY, input, None);
    assert(result == Assessment::NoMatch);
}

fn main() {
}

}
