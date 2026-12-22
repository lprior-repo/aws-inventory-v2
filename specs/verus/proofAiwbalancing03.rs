#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wbalancing03.rs"]
mod wbalancing03;

use vstd::prelude::*;
use wbalancing03::*;

verus! {

pub const WITNESS_EVIDENCE_REFERENCE: [u8; 32] = [
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
    91u8,
];

pub fn m5_large() -> InstanceType {
    wbalancing03::m5_large_instance_type()
}

fn m7i_large() -> InstanceType {
    wbalancing03::m7i_large_instance_type()
}

const TARGET_EVALUATOR_QUOTE_AMOUNT_WITNESS: i128 = 1_680_000_000_000i128;

const CAPACITY_QUANTITY_WITNESS: i128 = 240_000_000_000i128;

const CAPACITY_EVALUATOR_QUOTE_AMOUNT_WITNESS: i128 = 120_000_000_000i128;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires (value as int) <= i128::MAX as int / SCALE as int, ensures result as int == (value as int) * SCALE as int))]
pub fn scaled(value: u64) -> i128 {
    proof! {
        assert((value as i128) as int == value as int);
        assert((value as int) * SCALE as int <= i128::MAX as int);
        assert((value as int) * SCALE as int >= i128::MIN as int);
    }
    (value as i128) * SCALE
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (Interval { start_ms: 1_797_249_600_000u64, end_ms: WITNESS_NOW_MS, complete: true })))]
pub fn witness_interval() -> Interval {
    Interval { start_ms: 1_797_249_600_000u64, end_ms: WITNESS_NOW_MS, complete: true }
}

pub const WITNESS_NOW_MS: u64 = 1_797_854_400_000;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (Interval { start_ms: 1_000_000u64, end_ms: 605_800_000u64, complete: true })))]
pub fn stale_witness_interval() -> Interval {
    Interval { start_ms: 1_000_000u64, end_ms: 605_800_000u64, complete: true }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (Subject { kind: ResourceKind::TargetGroup, id: 11, scope: 77, account: 1, resource: 11, region: 1 })))]
pub fn target_subject() -> Subject {
    Subject {
        kind: ResourceKind::TargetGroup,
        id: 11,
        scope: 77,
        account: 1,
        resource: 11,
        region: 1,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (Subject { kind: ResourceKind::CapacityReservation, id: 21, scope: 77, account: 1, resource: 21, region: 1 })))]
pub fn capacity_subject() -> Subject {
    Subject {
        kind: ResourceKind::CapacityReservation,
        id: 21,
        scope: 77,
        account: 1,
        resource: 21,
        region: 1,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.check == CheckId::UnattachedTargetGroup,
    result.evidence.subject == Some((Subject { kind: ResourceKind::TargetGroup, id: 11, scope: 77, account: 1, resource: 11, region: 1 })),
    result.evidence.interval == Some((Interval { start_ms: 1_797_249_600_000u64, end_ms: WITNESS_NOW_MS, complete: true })),
    result.evidence.source == Some(AwsSource::Elbv2DescribeTargetGroups),
    result.evidence.unit == Some(Unit::TargetGroupHours),
    result.evidence.provenance == Some(Provenance::AwsApi(41)),
    result.evidence.evidence_reference == WITNESS_EVIDENCE_REFERENCE,
    result.evidence.dependency_scope == Some((DependencyScope { scope: 77, complete: true })),
    result.evidence.signal == Some((Signal::TargetGroup { max_attachments: Some(attachments), unattached_hours: Some(hours) })),
))]
pub fn target_request(hours: i128, attachments: u64) -> Request {
    Request {
        check: CheckId::UnattachedTargetGroup,
        evidence: Evidence {
            subject: Some(target_subject()),
            interval: Some(witness_interval()),
            source: Some(AwsSource::Elbv2DescribeTargetGroups),
            unit: Some(Unit::TargetGroupHours),
            provenance: Some(Provenance::AwsApi(41)),
            evidence_reference: WITNESS_EVIDENCE_REFERENCE,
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.check == CheckId::UnusedCapacityReservation,
    result.evidence.subject == Some((Subject { kind: ResourceKind::CapacityReservation, id: 21, scope: 77, account: 1, resource: 21, region: 1 })),
    result.evidence.interval == Some((Interval { start_ms: 1_797_249_600_000u64, end_ms: WITNESS_NOW_MS, complete: true })),
    result.evidence.source == Some(AwsSource::Ec2DescribeCapacityReservations),
    result.evidence.unit == Some(Unit::InstanceHours),
    result.evidence.provenance == Some(Provenance::AwsApi(42)),
    result.evidence.evidence_reference == WITNESS_EVIDENCE_REFERENCE,
    result.evidence.protection == Protection::None,
    result.evidence.dependency_scope == Some((DependencyScope { scope: 77, complete: true })),
    match result.evidence.signal {
        Some(Signal::CapacityReservation {
            total_instances: Some(result_total),
            max_available_instances: Some(result_available),
            unused_instance_hours: Some(result_hours),
            instance_type: Some(_),
            platform: Some(InstancePlatform::Linux),
            tenancy: Some(InstanceTenancy::Shared),
        }) => result_total == total && result_available == available && result_hours == hours,
        _ => false,
    },
))]
pub fn capacity_request_with_total(hours: i128, total: u16, available: u16) -> Request {
    Request {
        check: CheckId::UnusedCapacityReservation,
        evidence: Evidence {
            subject: Some(capacity_subject()),
            interval: Some(witness_interval()),
            source: Some(AwsSource::Ec2DescribeCapacityReservations),
            unit: Some(Unit::InstanceHours),
            provenance: Some(Provenance::AwsApi(42)),
            evidence_reference: WITNESS_EVIDENCE_REFERENCE,
            dependency_scope: Some(DependencyScope { scope: 77, complete: true }),
            signal: Some(
                Signal::CapacityReservation {
                    total_instances: Some(total),
                    max_available_instances: Some(available),
                    unused_instance_hours: Some(hours),
                    instance_type: Some(m5_large()),
                    platform: Some(InstancePlatform::Linux),
                    tenancy: Some(InstanceTenancy::Shared),
                },
            ),
            protection: Protection::None,
        },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
pub fn capacity_request(hours: i128, available: u16) -> Request {
    capacity_request_with_total(hours, 4, available)
}

#[cfg_attr(inventory_verus, verus_verify)]
pub fn witness_date() -> PriceDate {
    PriceDate { year: 2026, month: 12, day: 21 }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.subject == (Subject { kind: ResourceKind::TargetGroup, id: 11, scope: 77, account: 1, resource: 11, region: 1 }),
    result.interval == (Interval { start_ms: 1_797_249_600_000u64, end_ms: WITNESS_NOW_MS, complete: true }),
    result.source == AwsSource::Elbv2DescribeTargetGroups,
    result.unit == Unit::TargetGroupHours,
    result.provenance == Provenance::AwsApi(41),
    result.evidence_reference == WITNESS_EVIDENCE_REFERENCE,
    result.quantity == hours,
    result.amount_minor == amount,
))]
pub fn target_evaluator_quote(hours: i128, amount: i128) -> Quote {
    Quote {
        subject: target_subject(),
        interval: witness_interval(),
        source: AwsSource::Elbv2DescribeTargetGroups,
        unit: Unit::TargetGroupHours,
        provenance: Provenance::AwsApi(41),
        evidence_reference: WITNESS_EVIDENCE_REFERENCE,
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.subject == (Subject { kind: ResourceKind::CapacityReservation, id: 21, scope: 77, account: 1, resource: 21, region: 1 }),
    result.interval == (Interval { start_ms: 1_797_249_600_000u64, end_ms: WITNESS_NOW_MS, complete: true }),
    result.source == AwsSource::Ec2DescribeCapacityReservations,
    result.unit == Unit::InstanceHours,
    result.provenance == Provenance::AwsApi(42),
    result.evidence_reference == WITNESS_EVIDENCE_REFERENCE,
    result.quantity == hours,
    result.amount_minor == amount,
))]
pub fn capacity_evaluator_quote(hours: i128, amount: i128) -> Quote {
    Quote {
        subject: capacity_subject(),
        interval: witness_interval(),
        source: AwsSource::Ec2DescribeCapacityReservations,
        unit: Unit::InstanceHours,
        provenance: Provenance::AwsApi(42),
        evidence_reference: WITNESS_EVIDENCE_REFERENCE,
        instance_type: Some(m5_large()),
        platform: Some(InstancePlatform::Linux),
        tenancy: Some(InstanceTenancy::Shared),
        price_provenance: Provenance::AwsPrice(91),
        quantity: hours,
        amount_minor: amount,
        currency: [85, 83, 68],
        rate_date: witness_date(),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
fn pure_evaluator_target_group_accepts_supplied_matching_quote() -> (result: Assessment)
    ensures
        result.id == CheckId::UnattachedTargetGroup,
        result.subject == Some(
            Subject {
                kind: ResourceKind::TargetGroup,
                id: 11,
                scope: 77,
                account: 1,
                resource: 11,
                region: 1,
            },
        ),
        result.interval == Some(
            Interval { start_ms: 1_797_249_600_000u64, end_ms: WITNESS_NOW_MS, complete: true },
        ),
        result.source == Some(AwsSource::Elbv2DescribeTargetGroups),
        result.unit == Some(Unit::TargetGroupHours),
        result.provenance == Some(Provenance::AwsApi(41)),
        result.evidence_reference == WITNESS_EVIDENCE_REFERENCE,
        result.decision == Decision::Priced(
            PricedComponent {
                quantity: 1_680_000_000_000i128,
                amount_minor: 1_680_000_000_000i128,
                currency: [85, 83, 68],
                rate_date: PriceDate { year: 2026, month: 12, day: 21 },
                price_provenance: Provenance::AwsPrice(91),
            },
        ),
        result.remediation == Remediation::ReviewDeleteUnattachedTargetGroup,
{
    let request = Request {
        evidence: Evidence {
            interval: Some(witness_interval()),
            ..target_request(LOOKBACK_SCALED_HOURS, 0).evidence
        },
        ..target_request(LOOKBACK_SCALED_HOURS, 0)
    };
    let quantity = LOOKBACK_SCALED_HOURS;
    let amount = TARGET_EVALUATOR_QUOTE_AMOUNT_WITNESS;
    let quote = target_evaluator_quote(quantity, amount);
    assert(quote.quantity == quantity);
    assert(quote.amount_minor == amount);
    let result = wbalancing03::evaluate_at(request, Some(quote), WITNESS_NOW_MS);
    proof! {
        reveal(wbalancing03::evaluate_at_spec);
        reveal(wbalancing03::decide_at_spec);
        reveal(wbalancing03::evaluate_spec);
        reveal(wbalancing03::decide_spec);
        reveal(wbalancing03::validate_spec);
        reveal(wbalancing03::validate_complete_spec);
    }
    assert(result == wbalancing03::evaluate_at_spec(request, Some(quote), WITNESS_NOW_MS));
    assert(result.id == CheckId::UnattachedTargetGroup);
    assert(result.subject == Some(
        Subject {
            kind: ResourceKind::TargetGroup,
            id: 11,
            scope: 77,
            account: 1,
            resource: 11,
            region: 1,
        },
    ));
    assert(result.interval == Some(
        Interval { start_ms: 1_797_249_600_000u64, end_ms: WITNESS_NOW_MS, complete: true },
    ));
    assert(result.source == Some(AwsSource::Elbv2DescribeTargetGroups));
    assert(result.unit == Some(Unit::TargetGroupHours));
    assert(result.provenance == Some(Provenance::AwsApi(41)));
    assert(result.evidence_reference == WITNESS_EVIDENCE_REFERENCE);
    assert(result.decision == Decision::Priced(
        PricedComponent {
            quantity: 1_680_000_000_000i128,
            amount_minor: 1_680_000_000_000i128,
            currency: [85, 83, 68],
            rate_date: PriceDate { year: 2026, month: 12, day: 21 },
            price_provenance: Provenance::AwsPrice(91),
        },
    ));
    assert(result.remediation == Remediation::ReviewDeleteUnattachedTargetGroup);

    let wrong = Request { check: CheckId::UnusedCapacityReservation, evidence: request.evidence };
    let isolated = wbalancing03::evaluate_at(wrong, None, WITNESS_NOW_MS);
    assert(isolated.decision == Decision::NoMatch(NoMatchReason::NotEligible));
    result
}

fn pure_evaluator_capacity_reservation_accepts_supplied_quote() -> (result: Assessment)
    ensures
        result == wbalancing03::evaluate_at_spec(
            Request {
                check: CheckId::UnusedCapacityReservation,
                evidence: Evidence {
                    subject: Some(
                        Subject {
                            kind: ResourceKind::CapacityReservation,
                            id: 21,
                            scope: 77,
                            account: 1,
                            resource: 21,
                            region: 1,
                        },
                    ),
                    interval: Some(
                        Interval {
                            start_ms: 1_797_249_600_000u64,
                            end_ms: WITNESS_NOW_MS,
                            complete: true,
                        },
                    ),
                    source: Some(AwsSource::Ec2DescribeCapacityReservations),
                    unit: Some(Unit::InstanceHours),
                    provenance: Some(Provenance::AwsApi(42)),
                    evidence_reference: WITNESS_EVIDENCE_REFERENCE,
                    dependency_scope: Some(DependencyScope { scope: 77, complete: true }),
                    signal: Some(
                        Signal::CapacityReservation {
                            total_instances: Some(4),
                            max_available_instances: Some(1),
                            unused_instance_hours: Some(CAPACITY_QUANTITY_WITNESS),
                            instance_type: Some(
                                InstanceType {
                                    bytes: [
                                        b'm',
                                        b'5',
                                        b'.',
                                        b'l',
                                        b'a',
                                        b'r',
                                        b'g',
                                        b'e',
                                        0,
                                        0,
                                        0,
                                        0,
                                        0,
                                        0,
                                        0,
                                        0,
                                        0,
                                        0,
                                        0,
                                        0,
                                        0,
                                        0,
                                        0,
                                        0,
                                        0,
                                        0,
                                        0,
                                        0,
                                        0,
                                        0,
                                        0,
                                        0,
                                    ],
                                    length: 8,
                                },
                            ),
                            platform: Some(InstancePlatform::Linux),
                            tenancy: Some(InstanceTenancy::Shared),
                        },
                    ),
                    protection: Protection::None,
                },
            },
            Some(
                Quote {
                    subject: Subject {
                        kind: ResourceKind::CapacityReservation,
                        id: 21,
                        scope: 77,
                        account: 1,
                        resource: 21,
                        region: 1,
                    },
                    interval: Interval {
                        start_ms: 1_797_249_600_000u64,
                        end_ms: WITNESS_NOW_MS,
                        complete: true,
                    },
                    source: AwsSource::Ec2DescribeCapacityReservations,
                    unit: Unit::InstanceHours,
                    provenance: Provenance::AwsApi(42),
                    evidence_reference: WITNESS_EVIDENCE_REFERENCE,
                    instance_type: Some(
                        InstanceType {
                            bytes: [
                                b'm',
                                b'5',
                                b'.',
                                b'l',
                                b'a',
                                b'r',
                                b'g',
                                b'e',
                                0,
                                0,
                                0,
                                0,
                                0,
                                0,
                                0,
                                0,
                                0,
                                0,
                                0,
                                0,
                                0,
                                0,
                                0,
                                0,
                                0,
                                0,
                                0,
                                0,
                                0,
                                0,
                                0,
                                0,
                            ],
                            length: 8,
                        },
                    ),
                    platform: Some(InstancePlatform::Linux),
                    tenancy: Some(InstanceTenancy::Shared),
                    price_provenance: Provenance::AwsPrice(91),
                    quantity: CAPACITY_QUANTITY_WITNESS,
                    amount_minor: CAPACITY_EVALUATOR_QUOTE_AMOUNT_WITNESS,
                    currency: [85, 83, 68],
                    rate_date: PriceDate { year: 2026, month: 12, day: 21 },
                },
            ),
            WITNESS_NOW_MS,
        ),
        result.id == CheckId::UnusedCapacityReservation,
        result.subject == Some(
            Subject {
                kind: ResourceKind::CapacityReservation,
                id: 21,
                scope: 77,
                account: 1,
                resource: 21,
                region: 1,
            },
        ),
        result.interval == Some(
            Interval { start_ms: 1_797_249_600_000u64, end_ms: WITNESS_NOW_MS, complete: true },
        ),
        result.source == Some(AwsSource::Ec2DescribeCapacityReservations),
        result.unit == Some(Unit::InstanceHours),
        result.provenance == Some(Provenance::AwsApi(42)),
        result.evidence_reference == WITNESS_EVIDENCE_REFERENCE,
        result.decision == Decision::Priced(
            PricedComponent {
                quantity: 240_000_000_000i128,
                amount_minor: CAPACITY_EVALUATOR_QUOTE_AMOUNT_WITNESS,
                currency: [85, 83, 68],
                rate_date: PriceDate { year: 2026, month: 12, day: 21 },
                price_provenance: Provenance::AwsPrice(91),
            },
        ),
        result.remediation == Remediation::ReviewReleaseUnusedCapacity,
{
    let quantity = CAPACITY_QUANTITY_WITNESS;
    let amount = CAPACITY_EVALUATOR_QUOTE_AMOUNT_WITNESS;
    let request = Request {
        evidence: Evidence {
            interval: Some(witness_interval()),
            ..capacity_request(quantity, 1).evidence
        },
        ..capacity_request(quantity, 1)
    };
    let quote = capacity_evaluator_quote(quantity, amount);
    assert(quote.quantity == quantity);
    assert(quote.amount_minor == amount);
    let result = wbalancing03::evaluate_at(request, Some(quote), WITNESS_NOW_MS);
    proof! {
        reveal(wbalancing03::evaluate_at_spec);
        reveal(wbalancing03::decide_at_spec);
        reveal(wbalancing03::evaluate_spec);
        reveal(wbalancing03::decide_spec);
        reveal(wbalancing03::validate_spec);
        reveal(wbalancing03::validate_complete_spec);
    }
    assert(result == wbalancing03::evaluate_at_spec(request, Some(quote), WITNESS_NOW_MS));
    assert(result.id == CheckId::UnusedCapacityReservation);
    assert(result.subject == Some(
        Subject {
            kind: ResourceKind::CapacityReservation,
            id: 21,
            scope: 77,
            account: 1,
            resource: 21,
            region: 1,
        },
    ));
    assert(result.interval == Some(
        Interval { start_ms: 1_797_249_600_000u64, end_ms: WITNESS_NOW_MS, complete: true },
    ));
    assert(result.source == Some(AwsSource::Ec2DescribeCapacityReservations));
    assert(result.unit == Some(Unit::InstanceHours));
    assert(result.provenance == Some(Provenance::AwsApi(42)));
    assert(result.evidence_reference == WITNESS_EVIDENCE_REFERENCE);
    assert(result.decision == Decision::Priced(
        PricedComponent {
            quantity: quantity,
            amount_minor: amount,
            currency: quote.currency,
            rate_date: quote.rate_date,
            price_provenance: quote.price_provenance,
        },
    ));
    assert(result.remediation == Remediation::ReviewReleaseUnusedCapacity);

    let other_class = Quote { instance_type: Some(m7i_large()), ..quote };
    let rejected = wbalancing03::evaluate_at(request, Some(other_class), WITNESS_NOW_MS);
    assert(rejected.decision == Decision::Unpriced(UnpricedReason::PriceEvidenceMismatch));
    let other_platform = Quote { platform: Some(InstancePlatform::Windows), ..quote };
    let rejected_platform = wbalancing03::evaluate_at(
        request,
        Some(other_platform),
        WITNESS_NOW_MS,
    );
    assert(rejected_platform.decision == Decision::Unpriced(UnpricedReason::PriceEvidenceMismatch));
    let other_tenancy = Quote { tenancy: Some(InstanceTenancy::Dedicated), ..quote };
    let rejected_tenancy = wbalancing03::evaluate_at(request, Some(other_tenancy), WITNESS_NOW_MS);
    assert(rejected_tenancy.decision == Decision::Unpriced(UnpricedReason::PriceEvidenceMismatch));
    let other_interval = Quote {
        interval: Interval {
            start_ms: WITNESS_NOW_MS - LOOKBACK_MS as u64 + 1,
            end_ms: WITNESS_NOW_MS + 1,
            complete: true,
        },
        ..quote
    };
    let rejected_interval = wbalancing03::evaluate_at(
        request,
        Some(other_interval),
        WITNESS_NOW_MS,
    );
    assert(rejected_interval.decision == Decision::Unpriced(UnpricedReason::PriceEvidenceMismatch));
    let other_reference = Quote { evidence_reference: [92u8;32], ..quote };
    let rejected_reference = wbalancing03::evaluate_at(
        request,
        Some(other_reference),
        WITNESS_NOW_MS,
    );
    assert(rejected_reference.decision == Decision::Unpriced(
        UnpricedReason::PriceEvidenceMismatch,
    ));
    let other_provenance = Quote { provenance: Provenance::AwsApi(43), ..quote };
    let rejected_provenance = wbalancing03::evaluate_at(
        request,
        Some(other_provenance),
        WITNESS_NOW_MS,
    );
    assert(rejected_provenance.decision == Decision::Unpriced(
        UnpricedReason::PriceEvidenceMismatch,
    ));
    assert(result.remediation == Remediation::ReviewReleaseUnusedCapacity);

    let wrong = Request { check: CheckId::UnattachedTargetGroup, evidence: request.evidence };
    let isolated = wbalancing03::evaluate_at(wrong, None, WITNESS_NOW_MS);
    assert(isolated.decision == Decision::NoMatch(NoMatchReason::NotEligible));
    result
}

fn witness_pure_evaluator_accepts_supplied_target_quote() {
    let quantity = LOOKBACK_SCALED_HOURS;
    let amount = 1_680_000_000_000i128;
    let request = target_request(quantity, 0);
    let quote = target_evaluator_quote(quantity, amount);
    let result = wbalancing03::evaluate_at(request, Some(quote), WITNESS_NOW_MS);
    proof! {
        reveal(wbalancing03::evaluate_at_spec);
        reveal(wbalancing03::decide_at_spec);
        reveal(wbalancing03::evaluate_spec);
        reveal(wbalancing03::decide_spec);
        reveal(wbalancing03::validate_spec);
        reveal(wbalancing03::validate_complete_spec);
    }
    assert(result == wbalancing03::evaluate_at_spec(request, Some(quote), WITNESS_NOW_MS));
    assert(result.id == CheckId::UnattachedTargetGroup);
    assert(result.decision == Decision::Priced(
        PricedComponent {
            quantity: 1_680_000_000_000i128,
            amount_minor: 1_680_000_000_000i128,
            currency: [85, 83, 68],
            rate_date: PriceDate { year: 2026, month: 12, day: 21 },
            price_provenance: Provenance::AwsPrice(91),
        },
    ));
}

fn witness_failure_and_recovery() {
    let quantity = LOOKBACK_SCALED_HOURS;
    let amount = TARGET_EVALUATOR_QUOTE_AMOUNT_WITNESS;
    let valid = target_request(quantity, 0);
    let valid_quote = target_evaluator_quote(quantity, amount);
    let accepted = wbalancing03::evaluate_at(valid, Some(valid_quote), WITNESS_NOW_MS);
    assert(accepted.decision == Decision::Priced(
        PricedComponent {
            quantity: 1_680_000_000_000i128,
            amount_minor: 1_680_000_000_000i128,
            currency: [85, 83, 68],
            rate_date: PriceDate { year: 2026, month: 12, day: 21 },
            price_provenance: Provenance::AwsPrice(91),
        },
    ));

    let stale = Request {
        check: valid.check,
        evidence: Evidence { interval: Some(stale_witness_interval()), ..valid.evidence },
    };
    let stale_result = wbalancing03::evaluate_at(stale, Some(valid_quote), WITNESS_NOW_MS);
    assert(stale_result.decision == Decision::Unknown(UnknownReason::StaleInterval));
    assert(stale_result.remediation == Remediation::None);
    let missing = Request {
        check: valid.check,
        evidence: Evidence { interval: None, ..valid.evidence },
    };
    let rejected = wbalancing03::evaluate_at(missing, Some(valid_quote), WITNESS_NOW_MS);
    assert(rejected.decision == Decision::Unknown(UnknownReason::MissingInterval));
    assert(rejected.remediation == Remediation::None);

    let no_scope = Request {
        check: valid.check,
        evidence: Evidence { dependency_scope: None, ..valid.evidence },
    };
    let no_scope_result = wbalancing03::evaluate_at(no_scope, None, WITNESS_NOW_MS);
    assert(no_scope_result.decision == Decision::Unknown(UnknownReason::MissingDependencyScope));
    let no_subject = Request {
        check: valid.check,
        evidence: Evidence { subject: None, ..valid.evidence },
    };
    let no_subject_result = wbalancing03::evaluate_at(no_subject, None, WITNESS_NOW_MS);
    assert(no_subject_result.decision == Decision::Unknown(UnknownReason::MissingSubject));

    let active = target_request(0, 1);
    let active_quote = target_evaluator_quote(0, 1680_000_000_000i128);
    let counterexample = wbalancing03::evaluate_at(active, Some(active_quote), WITNESS_NOW_MS);
    assert(counterexample.decision == Decision::NoMatch(NoMatchReason::ActiveCounterexample));
    let active_capacity = capacity_request(0, 0);
    let active_capacity_result = wbalancing03::evaluate_at(active_capacity, None, WITNESS_NOW_MS);
    assert(active_capacity_result.decision == Decision::NoMatch(
        NoMatchReason::ActiveCounterexample,
    ));
    let recovered = wbalancing03::evaluate_at(valid, Some(valid_quote), WITNESS_NOW_MS);
    assert(recovered == accepted);
}

fn witness_threshold_and_price_boundaries() {
    let target_threshold = TARGET_GROUP_THRESHOLD;
    let target_below_quantity = target_threshold - 1;
    let target_below = target_request(target_below_quantity, 0);
    let target_below_result = wbalancing03::evaluate_at(target_below, None, WITNESS_NOW_MS);
    assert(target_below_result.decision == Decision::NoMatch(NoMatchReason::BelowThreshold));
    let target_at = target_request(target_threshold, 0);
    let target_at_quote = target_evaluator_quote(target_threshold, 1);
    let target_at_result = wbalancing03::evaluate_at(
        target_at,
        Some(target_at_quote),
        WITNESS_NOW_MS,
    );
    assert(target_at_result.decision == Decision::Priced(
        PricedComponent {
            quantity: target_threshold,
            amount_minor: 1,
            currency: [85, 83, 68],
            rate_date: PriceDate { year: 2026, month: 12, day: 21 },
            price_provenance: Provenance::AwsPrice(91),
        },
    ));
    let target_above_quantity = target_threshold + 1;
    let target_above = target_request(target_above_quantity, 0);
    let target_above_quote = target_evaluator_quote(target_above_quantity, 1);
    let target_above_result = wbalancing03::evaluate_at(
        target_above,
        Some(target_above_quote),
        WITNESS_NOW_MS,
    );
    assert(target_above_result.decision == Decision::Priced(
        PricedComponent {
            quantity: target_above_quantity,
            amount_minor: 1,
            currency: [85, 83, 68],
            rate_date: PriceDate { year: 2026, month: 12, day: 21 },
            price_provenance: Provenance::AwsPrice(91),
        },
    ));

    let capacity_below = capacity_request(CAPACITY_RESERVATION_THRESHOLD - 1, 1);
    let capacity_below_result = wbalancing03::evaluate_at(capacity_below, None, WITNESS_NOW_MS);
    assert(capacity_below_result.decision == Decision::NoMatch(NoMatchReason::BelowThreshold));
    let capacity_at = capacity_request(CAPACITY_RESERVATION_THRESHOLD, 1);
    let capacity_at_quote = capacity_evaluator_quote(CAPACITY_RESERVATION_THRESHOLD, 1);
    let capacity_at_result = wbalancing03::evaluate_at(
        capacity_at,
        Some(capacity_at_quote),
        WITNESS_NOW_MS,
    );
    assert(capacity_at_result.decision == Decision::Priced(
        PricedComponent {
            quantity: SCALE as i128,
            amount_minor: 1,
            currency: [85, 83, 68],
            rate_date: PriceDate { year: 2026, month: 12, day: 21 },
            price_provenance: Provenance::AwsPrice(91),
        },
    ));
    let capacity_threshold_plus_one = CAPACITY_RESERVATION_THRESHOLD + 1;
    let capacity_above = capacity_request(capacity_threshold_plus_one, 1);
    let capacity_above_quote = capacity_evaluator_quote(capacity_threshold_plus_one, 1);
    let capacity_above_result = wbalancing03::evaluate_at(
        capacity_above,
        Some(capacity_above_quote),
        WITNESS_NOW_MS,
    );
    assert(capacity_above_result.decision == Decision::Priced(
        PricedComponent {
            quantity: capacity_threshold_plus_one,
            amount_minor: 1,
            currency: [85, 83, 68],
            rate_date: PriceDate { year: 2026, month: 12, day: 21 },
            price_provenance: Provenance::AwsPrice(91),
        },
    ));
    let maximum = wbalancing03::capacity_maximum(1);
    let capacity_maximum = capacity_request(maximum, 1);
    let maximum_quote = capacity_evaluator_quote(maximum, 1);
    let capacity_maximum_result = wbalancing03::evaluate_at(
        capacity_maximum,
        Some(maximum_quote),
        WITNESS_NOW_MS,
    );
    assert(capacity_maximum_result.decision == Decision::Priced(
        PricedComponent {
            quantity: LOOKBACK_SCALED_HOURS,
            amount_minor: 1,
            currency: [85, 83, 68],
            rate_date: PriceDate { year: 2026, month: 12, day: 21 },
            price_provenance: Provenance::AwsPrice(91),
        },
    ));

    let zero_available_positive = capacity_request_with_total(CAPACITY_RESERVATION_THRESHOLD, 1, 0);
    let zero_available_positive_result = wbalancing03::evaluate_at(
        zero_available_positive,
        None,
        WITNESS_NOW_MS,
    );
    assert(zero_available_positive_result.decision == Decision::Unknown(
        UnknownReason::ConflictingEvidence,
    ));

    let excessive_available_hours = capacity_request(maximum + 1, 1);
    let excessive_available_hours_result = wbalancing03::evaluate_at(
        excessive_available_hours,
        None,
        WITNESS_NOW_MS,
    );
    assert(excessive_available_hours_result.decision == Decision::Unknown(
        UnknownReason::InvalidQuantity,
    ));

    let request = target_request(scaled(24) as i128, 0);
    let mut wrong_quote = target_evaluator_quote(scaled(24) as i128, 1);
    wrong_quote.quantity = (scaled(24) + 1) as i128;
    let wrong_quote_result = wbalancing03::evaluate_at(request, Some(wrong_quote), WITNESS_NOW_MS);
    assert(wrong_quote_result.decision == Decision::Unpriced(
        UnpricedReason::PriceEvidenceMismatch,
    ));
    let protected = Request {
        check: request.check,
        evidence: Evidence { protection: Protection::RetentionLock, ..request.evidence },
    };
    let protected_quote = target_evaluator_quote(scaled(24) as i128, 1);
    let blocked = wbalancing03::evaluate_at(protected, Some(protected_quote), WITNESS_NOW_MS);
    assert(blocked.decision == Decision::Unpriced(UnpricedReason::ProtectionActive));
    assert(blocked.remediation == Remediation::Blocked(Protection::RetentionLock));
}

fn main() {
}

}
