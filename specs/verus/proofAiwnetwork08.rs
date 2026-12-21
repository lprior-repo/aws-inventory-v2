#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

// Production-linked proof harness for the pure policy core. The public
// resolver, resource-kind binding, and report projection are exercised by the
// deterministic integration boundary rather than duplicated in this proof.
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

fn evidence(subject: u64, bytes: Option<i128>) -> SubjectEvidence {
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

fn expected_finding(subject: u64, bytes: i128) -> Finding {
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

/// Accepted deployed witness: only the stable ID and complete evidence are
/// returned; no NAT byte rate is supported by the scoped price contract.
fn deployed_example_isolated_and_unpriced() {
    reveal(assess_spec);
    reveal(meets_threshold_spec);
    reveal(interval_valid_spec);
    reveal(finding_spec);
    let input = evidence(7, Some(2_000_000_000));
    let result = assess(POLICY, input, None);
    let expected = Assessment::Unpriced {
        finding: expected_finding(7, 2_000_000_000),
        reason: UnpricedReason::PriceUnavailable,
    };
    assert(result == assess_spec(POLICY, input, None));
    assert(result == expected);
}

/// Every required-field adverse case is unknown and has no priced component.
fn required_evidence_removal_is_not_assessed() {
    reveal(assess_spec);
    reveal(meets_threshold_spec);
    reveal(interval_valid_spec);
    reveal(finding_spec);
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
    assert(assess(POLICY, missing_kind, None) == Assessment::NotAssessed {
        subject: 1,
        reason: NotAssessedReason::MissingEligibleKind,
    });
    assert(assess(POLICY, missing_interval, None) == Assessment::NotAssessed {
        subject: 2,
        reason: NotAssessedReason::MissingInterval,
    });
    assert(assess(POLICY, missing_source, None) == Assessment::NotAssessed {
        subject: 3,
        reason: NotAssessedReason::MissingSource,
    });
    assert(assess(POLICY, missing_scope, None) == Assessment::NotAssessed {
        subject: 4,
        reason: NotAssessedReason::MissingDependencyScope,
    });
    assert(assess(POLICY, missing_bytes, None) == Assessment::NotAssessed {
        subject: 5,
        reason: NotAssessedReason::MissingBytes,
    });
    assert(assess(POLICY, missing_bytes_wrong_source, None) == Assessment::NotAssessed {
        subject: 6,
        reason: NotAssessedReason::MissingBytes,
    });
    assert(assess(POLICY, stale_interval, None) == Assessment::NotAssessed {
        subject: 8,
        reason: NotAssessedReason::InvalidInterval,
    });
    assert(assess(POLICY, future_interval, None) == Assessment::NotAssessed {
        subject: 9,
        reason: NotAssessedReason::InvalidInterval,
    });
}

/// An active counterexample is no-match even immediately after a valid input.
fn active_counterexample_and_recovery_are_state_independent() {
    reveal(assess_spec);
    reveal(meets_threshold_spec);
    reveal(interval_valid_spec);
    reveal(finding_spec);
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
    assert(assess(POLICY, active_source, None) == Assessment::NoMatch);
    assert(assess(POLICY, active_scope, None) == Assessment::NoMatch);
    assert(recovered == valid);
    assert(valid != rejected);
}

/// Symbolic either-side threshold obligation on the production exec path.
fn threshold_either_side(bytes: i128)
    requires
        0 <= bytes,
        bytes < POLICY.threshold_bytes,
{
    reveal(assess_spec);
    reveal(meets_threshold_spec);
    reveal(interval_valid_spec);
    reveal(finding_spec);
    let input = evidence(10, Some(bytes));
    let result = assess(POLICY, input, None);
    assert(result == Assessment::BelowThreshold { subject: 10, observed_bytes: bytes });
}

fn exact_threshold_is_evidenced_but_unpriced() {
    reveal(assess_spec);
    reveal(meets_threshold_spec);
    reveal(interval_valid_spec);
    reveal(finding_spec);
    let input = evidence(11, Some(POLICY.threshold_bytes));
    let result = assess(POLICY, input, None);
    let expected = Assessment::Unpriced {
        finding: expected_finding(11, POLICY.threshold_bytes),
        reason: UnpricedReason::PriceUnavailable,
    };
    assert(result == expected);
}

/// Protection suppresses cleanup guidance and billing, while missing or
/// invalid pricing remains explicitly unpriced rather than becoming zero.
fn protection_and_unpriced_adverse_cases() {
    reveal(assess_spec);
    reveal(meets_threshold_spec);
    reveal(interval_valid_spec);
    reveal(finding_spec);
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
    assert(assess(POLICY, evidence(13, Some(2_000_000_000)), None) == Assessment::Unpriced {
        finding: expected_finding(13, 2_000_000_000),
        reason: UnpricedReason::PriceUnavailable,
    });
}

fn active_rejects_after_valid_input() {
    reveal(assess_spec);
    reveal(meets_threshold_spec);
    reveal(interval_valid_spec);
    reveal(finding_spec);
    let valid = evidence(15, Some(2_000_000_000));
    let first = assess(POLICY, valid, None);
    let mut active = valid;
    active.active_counterexample = true;
    let rejected = assess(POLICY, active, None);
    assert(first == Assessment::Unpriced {
        finding: expected_finding(15, 2_000_000_000),
        reason: UnpricedReason::PriceUnavailable,
    });
    assert(rejected == Assessment::NoMatch);
}

fn protected_finding_has_no_remediation_and_no_amount() {
    reveal(assess_spec);
    reveal(meets_threshold_spec);
    reveal(interval_valid_spec);
    reveal(finding_spec);
    let mut input = evidence(16, Some(2_000_000_000));
    input.cleanup_protected = true;
    let result = assess(POLICY, input, None);
    assert(result == Assessment::Unpriced {
        finding: Finding { remediation: None, ..expected_finding(16, 2_000_000_000) },
        reason: UnpricedReason::ProtectionBlocksCleanup,
    });
}

fn kind_mismatch_never_produces_a_finding() {
    reveal(assess_spec);
    reveal(meets_threshold_spec);
    reveal(interval_valid_spec);
    let input = SubjectEvidence {
        kind: Some(ResourceKind::Other),
        ..evidence(17, Some(2_000_000_000))
    };
    assert(assess(POLICY, input, None) == Assessment::NoMatch);
}

fn main() {
}

} // verus!
