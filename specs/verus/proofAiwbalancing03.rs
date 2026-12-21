#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wbalancing03.rs"]
mod wbalancing03;

use vstd::prelude::*;
use wbalancing03::*;

verus! {

pub open spec fn m5_large_instance_type() -> InstanceType {
    M5_LARGE_INSTANCE_TYPE
}

pub open spec fn m7i_large_instance_type() -> InstanceType {
    M7I_LARGE_INSTANCE_TYPE
}

pub open spec fn scaled(value: u64) -> i128 {
    value as i128 * SCALE as i128
}

pub open spec fn scaled_hours(hours: i128) -> i128 {
    hours * SCALE as i128
}

pub open spec fn lookback_end() -> u64 {
    1_000_000u64 + LOOKBACK_MS as u64
}

pub open spec fn witness_evidence_reference() -> [u8; 32] {
    [91u8;32]
}

pub open spec fn witness_interval() -> Interval {
    Interval { start_ms: 1_000_000, end_ms: lookback_end(), complete: true }
}

pub open spec fn target_subject() -> Subject {
    Subject {
        kind: ResourceKind::TargetGroup,
        id: 11,
        scope: 77,
        account: 1,
        resource: 11,
        region: 1,
    }
}

pub open spec fn capacity_subject() -> Subject {
    Subject {
        kind: ResourceKind::CapacityReservation,
        id: 21,
        scope: 77,
        account: 1,
        resource: 21,
        region: 1,
    }
}

pub open spec fn target_request(hours: i128, attachments: u64) -> Request {
    Request {
        check: CheckId::UnattachedTargetGroup,
        evidence: Evidence {
            subject: Some(target_subject()),
            interval: Some(witness_interval()),
            source: Some(AwsSource::Elbv2DescribeTargetGroups),
            unit: Some(Unit::TargetGroupHours),
            provenance: Some(Provenance::AwsApi(41)),
            evidence_reference: witness_evidence_reference(),
            dependency_scope: Some(DependencyScope { scope: 77, complete: true }),
            signal: Some(
                Signal::TargetGroup {
                    max_attachments: Some(attachments),
                    unattached_hours: Some(hours),
                },
            ),
            protection: Protection::None,
        },
    }
}

pub open spec fn capacity_request_with_total(hours: i128, total: u16, available: u16) -> Request {
    Request {
        check: CheckId::UnusedCapacityReservation,
        evidence: Evidence {
            subject: Some(capacity_subject()),
            interval: Some(witness_interval()),
            source: Some(AwsSource::Ec2DescribeCapacityReservations),
            unit: Some(Unit::InstanceHours),
            provenance: Some(Provenance::AwsApi(42)),
            evidence_reference: witness_evidence_reference(),
            dependency_scope: Some(DependencyScope { scope: 77, complete: true }),
            signal: Some(
                Signal::CapacityReservation {
                    total_instances: Some(total),
                    max_available_instances: Some(available),
                    unused_instance_hours: Some(hours),
                    instance_type: Some(M5_LARGE_INSTANCE_TYPE),
                    platform: Some(InstancePlatform::Linux),
                    tenancy: Some(InstanceTenancy::Shared),
                },
            ),
            protection: Protection::None,
        },
    }
}

pub open spec fn capacity_request(hours: i128, available: u16) -> Request {
    capacity_request_with_total(hours, 4, available)
}

pub open spec fn witness_date() -> PriceDate {
    PriceDate { year: 2026, month: 12, day: 19 }
}

pub open spec fn target_quote(hours: i128, amount: i128) -> Quote {
    Quote {
        subject: target_subject(),
        interval: witness_interval(),
        source: AwsSource::Elbv2DescribeTargetGroups,
        unit: Unit::TargetGroupHours,
        provenance: Provenance::AwsApi(41),
        evidence_reference: witness_evidence_reference(),
        instance_type: None,
        platform: None,
        tenancy: None,
        price_provenance: Provenance::AwsPrice(91),
        quantity: hours,
        amount_minor: amount,
        currency: [85, 83, 68],
        rate_date: witness_date(),
    }
}

pub open spec fn capacity_quote(hours: i128, amount: i128) -> Quote {
    Quote {
        subject: capacity_subject(),
        interval: witness_interval(),
        source: AwsSource::Ec2DescribeCapacityReservations,
        unit: Unit::InstanceHours,
        provenance: Provenance::AwsApi(42),
        evidence_reference: witness_evidence_reference(),
        instance_type: Some(M5_LARGE_INSTANCE_TYPE),
        platform: Some(InstancePlatform::Linux),
        tenancy: Some(InstanceTenancy::Shared),
        price_provenance: Provenance::AwsPrice(91),
        quantity: hours,
        amount_minor: amount,
        currency: [85, 83, 68],
        rate_date: witness_date(),
    }
}

pub open spec fn component(hours: i128, amount: i128) -> Decision {
    Decision::Priced(
        PricedComponent {
            quantity: hours,
            amount_minor: amount,
            currency: [85, 83, 68],
            rate_date: witness_date(),
            price_provenance: Provenance::AwsPrice(91),
        },
    )
}

/// Named witness 1: a deployed, continuously unattached target group prices
/// only aiwbalancing03.unattached_target_group with its own complete evidence.
fn witness_target_group() {
    let request = target_request(LOOKBACK_SCALED_HOURS, 0);
    let quote = target_quote(LOOKBACK_SCALED_HOURS, scaled_hours(168));
    let result = evaluate(request, Some(quote));
    assert(result == evaluate_spec(request, Some(quote)));
    assert(result.id == CheckId::UnattachedTargetGroup);
    assert(result.subject == Some(target_subject()));
    assert(result.interval == Some(witness_interval()));
    assert(result.source == Some(AwsSource::Elbv2DescribeTargetGroups));
    assert(result.unit == Some(Unit::TargetGroupHours));
    assert(result.provenance == Some(Provenance::AwsApi(41)));
    assert(result.evidence_reference == witness_evidence_reference());
    assert(result.decision == component(LOOKBACK_SCALED_HOURS, scaled_hours(168)));
    assert(result.remediation == Remediation::ReviewDeleteUnattachedTargetGroup);

    let wrong = Request { check: CheckId::UnusedCapacityReservation, evidence: request.evidence };
    let isolated = evaluate(wrong, None);
    assert(isolated == evaluate_spec(wrong, None));
    assert(isolated.decision == Decision::NoMatch(NoMatchReason::NotEligible));
}

/// Named witness 2: a deployed reservation with proven unused instance-hours
/// prices only aiwbalancing03.unused_capacity_reservation.
fn witness_capacity_reservation() {
    let request = capacity_request(scaled(24), 1);
    let quote = capacity_quote(scaled(24), scaled(12));
    let result = evaluate(request, Some(quote));
    assert(result == evaluate_spec(request, Some(quote)));
    assert(result.id == CheckId::UnusedCapacityReservation);
    assert(result.subject == Some(capacity_subject()));
    assert(result.interval == Some(witness_interval()));
    assert(result.source == Some(AwsSource::Ec2DescribeCapacityReservations));
    assert(result.unit == Some(Unit::InstanceHours));
    assert(result.provenance == Some(Provenance::AwsApi(42)));
    assert(result.evidence_reference == witness_evidence_reference());
    assert(result.decision == component(scaled(24), scaled(12)));

    let other_class = Quote { instance_type: Some(M7I_LARGE_INSTANCE_TYPE), ..quote };
    let rejected = evaluate(request, Some(other_class));
    assert(rejected == evaluate_spec(request, Some(other_class)));
    assert(rejected.decision == Decision::Unpriced(UnpricedReason::PriceEvidenceMismatch));
    let other_platform = Quote { platform: Some(InstancePlatform::Windows), ..quote };
    let rejected_platform = evaluate(request, Some(other_platform));
    assert(rejected_platform == evaluate_spec(request, Some(other_platform)));
    assert(rejected_platform.decision == Decision::Unpriced(UnpricedReason::PriceEvidenceMismatch));
    let other_tenancy = Quote { tenancy: Some(InstanceTenancy::Dedicated), ..quote };
    let rejected_tenancy = evaluate(request, Some(other_tenancy));
    assert(rejected_tenancy == evaluate_spec(request, Some(other_tenancy)));
    assert(rejected_tenancy.decision == Decision::Unpriced(UnpricedReason::PriceEvidenceMismatch));
    let other_interval = Quote {
        interval: Interval {
            start_ms: witness_interval().start_ms + 1,
            end_ms: witness_interval().end_ms + 1,
            complete: true,
        },
        ..quote
    };
    let rejected_interval = evaluate(request, Some(other_interval));
    assert(rejected_interval == evaluate_spec(request, Some(other_interval)));
    assert(rejected_interval.decision == Decision::Unpriced(UnpricedReason::PriceEvidenceMismatch));
    let other_reference = Quote { evidence_reference: [92u8;32], ..quote };
    let rejected_reference = evaluate(request, Some(other_reference));
    assert(rejected_reference == evaluate_spec(request, Some(other_reference)));
    assert(rejected_reference.decision == Decision::Unpriced(
        UnpricedReason::PriceEvidenceMismatch,
    ));
    let other_provenance = Quote { provenance: Provenance::AwsApi(43), ..quote };
    let rejected_provenance = evaluate(request, Some(other_provenance));
    assert(rejected_provenance == evaluate_spec(request, Some(other_provenance)));
    assert(rejected_provenance.decision == Decision::Unpriced(
        UnpricedReason::PriceEvidenceMismatch,
    ));
    assert(result.remediation == Remediation::ReviewReleaseUnusedCapacity);

    let wrong = Request { check: CheckId::UnattachedTargetGroup, evidence: request.evidence };
    let isolated = evaluate(wrong, None);
    assert(isolated == evaluate_spec(wrong, None));
    assert(isolated.decision == Decision::NoMatch(NoMatchReason::NotEligible));
}

/// Named witness 3: success followed immediately by removed evidence and an
/// active counterexample cannot leak a stale amount; exact recovery is pure.
fn witness_failure_and_recovery() {
    let valid = target_request(LOOKBACK_SCALED_HOURS, 0);
    let valid_quote = target_quote(LOOKBACK_SCALED_HOURS, scaled_hours(168));
    let accepted = evaluate(valid, Some(valid_quote));
    assert(accepted.decision == component(LOOKBACK_SCALED_HOURS, scaled_hours(168)));

    let missing = Request {
        check: valid.check,
        evidence: Evidence { interval: None, ..valid.evidence },
    };
    let rejected = evaluate(missing, Some(valid_quote));
    assert(rejected == evaluate_spec(missing, Some(valid_quote)));
    assert(rejected.decision == Decision::Unknown(UnknownReason::MissingInterval));
    assert(rejected.remediation == Remediation::None);

    let no_scope = Request {
        check: valid.check,
        evidence: Evidence { dependency_scope: None, ..valid.evidence },
    };
    assert(evaluate(no_scope, None).decision == Decision::Unknown(
        UnknownReason::MissingDependencyScope,
    ));
    let no_subject = Request {
        check: valid.check,
        evidence: Evidence { subject: None, ..valid.evidence },
    };
    assert(evaluate(no_subject, None).decision == Decision::Unknown(UnknownReason::MissingSubject));

    let active = target_request(0, 1);
    let counterexample = evaluate(active, Some(target_quote(0, scaled_hours(168))));
    assert(counterexample == evaluate_spec(active, Some(target_quote(0, scaled_hours(168)))));
    assert(counterexample.decision == Decision::NoMatch(NoMatchReason::ActiveCounterexample));
    let active_capacity = capacity_request(0, 0);
    assert(evaluate(active_capacity, None).decision == Decision::NoMatch(
        NoMatchReason::ActiveCounterexample,
    ));
    assert(evaluate(valid, Some(valid_quote)) == accepted);
}

fn witness_threshold_and_price_boundaries() {
    let target_below = target_request(scaled(24) - 1, 0);
    assert(evaluate(target_below, None).decision == Decision::NoMatch(
        NoMatchReason::BelowThreshold,
    ));
    let target_at = target_request(scaled(24), 0);
    assert(evaluate(target_at, Some(target_quote(scaled(24), 1))).decision == component(
        scaled(24),
        1,
    ));
    let target_above = target_request(scaled(24) + 1, 0);
    assert(evaluate(target_above, Some(target_quote(scaled(24) + 1, 1))).decision == component(
        scaled(24) + 1,
        1,
    ));

    let capacity_below = capacity_request(SCALE as i128 - 1, 1);
    assert(evaluate(capacity_below, None).decision == Decision::NoMatch(
        NoMatchReason::BelowThreshold,
    ));
    let capacity_at = capacity_request(SCALE as i128, 1);
    assert(evaluate(capacity_at, Some(capacity_quote(SCALE as i128, 1))).decision == component(
        SCALE as i128,
        1,
    ));
    let capacity_above = capacity_request(SCALE as i128 + 1, 1);
    assert(evaluate(capacity_above, Some(capacity_quote(SCALE as i128 + 1, 1))).decision
        == component(SCALE as i128 + 1, 1));
    let capacity_maximum = capacity_request(LOOKBACK_SCALED_HOURS, 1);
    let maximum_quote = capacity_quote(LOOKBACK_SCALED_HOURS, 1);
    assert(evaluate(capacity_maximum, Some(maximum_quote)) == evaluate_spec(
        capacity_maximum,
        Some(maximum_quote),
    ));
    assert(evaluate(capacity_maximum, Some(maximum_quote)).decision == component(
        LOOKBACK_SCALED_HOURS,
        1,
    ));

    let zero_available_positive = capacity_request_with_total(SCALE as i128, 1, 0);
    let zero_available_positive_result = evaluate(zero_available_positive, None);
    assert(zero_available_positive_result == evaluate_spec(zero_available_positive, None));
    assert(zero_available_positive_result.decision == Decision::Unknown(
        UnknownReason::ConflictingEvidence,
    ));

    let excessive_available_hours = capacity_request(4 * LOOKBACK_SCALED_HOURS, 1);
    assert(evaluate(excessive_available_hours, None) == evaluate_spec(
        excessive_available_hours,
        None,
    ));
    assert(evaluate(excessive_available_hours, None).decision == Decision::Unknown(
        UnknownReason::InvalidQuantity,
    ));

    let request = target_request(scaled(24), 0);
    let mut wrong_quote = target_quote(scaled(24), 1);
    wrong_quote.quantity = scaled(24) + 1;
    assert(evaluate(request, Some(wrong_quote)).decision == Decision::Unpriced(
        UnpricedReason::PriceEvidenceMismatch,
    ));
    let protected = Request {
        check: request.check,
        evidence: Evidence { protection: Protection::RetentionLock, ..request.evidence },
    };
    let blocked = evaluate(protected, Some(target_quote(scaled(24), 1)));
    assert(blocked.decision == Decision::Unpriced(UnpricedReason::ProtectionActive));
    assert(blocked.remediation == Remediation::Blocked(Protection::RetentionLock));
}

fn main() {
}

} // verus!
