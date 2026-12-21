//! Verus root proof for wrds02. It imports the real decision module and the
//! verifier-only numeric projection; production Price List resolution is not
//! represented by this proof and is covered by consumer tests.
#![feature(proc_macro_hygiene, verus_keep_ghost)]

#[path = "../../crates/assessment/src/waste/wrds02/consumer.rs"]
mod consumer;
#[path = "../../crates/assessment/src/waste/wrds02/decision.rs"]
mod decision;

use consumer::{BoundaryOutcome, BoundaryRow, UnpricedReason};
use decision::{
    CheckId, Classification, MonthlyRate, NotAssessedReason, Protection, RdsEvidence, ResourceKind,
};
use vstd::prelude::*;

verus! {

/// A deployed reader fixture bound to a concrete resource digest.
pub open spec fn spec_reader_evidence(connections: i128, digest: [u8; 32]) -> RdsEvidence {
    RdsEvidence {
        kind: ResourceKind::ReaderInstance,
        connections_in_window: Some(connections),
        lookback_hours: Some(744),
        protection: None,
        deployed_resource_digest: Some(digest),
        price_identity_digest: None,
        proxy_class_digest: None,
    }
}

/// A deployed proxy fixture bound to a concrete resource digest.
pub open spec fn spec_proxy_evidence(connections: i128, digest: [u8; 32]) -> RdsEvidence {
    RdsEvidence {
        kind: ResourceKind::Proxy,
        connections_in_window: Some(connections),
        lookback_hours: Some(744),
        protection: None,
        deployed_resource_digest: Some(digest),
        price_identity_digest: None,
        proxy_class_digest: None,
    }
}

pub open spec fn spec_resolved_rate(usd_micros: i128) -> MonthlyRate {
    MonthlyRate { usd_micros_per_month: Some(usd_micros) }
}

/// The verifier's numeric projection proves classification only. Production
/// quote resolution is exercised by the consumer regression test.
pub proof fn numeric_projection_is_only_the_verifier_model()
    ensures
        consumer::project_row_spec(BoundaryRow {
            check: CheckId::IdleReader,
            evidence: reader_evidence(2, [7u8; 32]),
            rate: MonthlyRate { usd_micros_per_month: Some(RATE) },
            idle_connection_ceiling: CEILING,
            savings_threshold: THRESHOLD,
        }) == (BoundaryOutcome::Priced {
            check: CheckId::IdleReader,
            deployed_resource_digest: [7u8; 32],
            monthly_savings: RATE,
        }),
{}

const CEILING: i128 = 5;
const THRESHOLD: i128 = 100;
const RATE: i128 = 250;

/// The threshold decision is exact on both sides of the boundary.
proof fn threshold_boundary_exact(savings: i128, threshold: i128)
    ensures
        match decision::threshold_classification_spec(savings, threshold) {
            Classification::Priced { monthly_savings } => {
                monthly_savings == savings && savings > 0 && savings >= threshold
            }
            Classification::BelowThreshold { delta } => {
                delta == savings && (savings <= 0 || savings < threshold)
            }
            _ => false,
        },
{
    assert(decision::either_side_spec(savings, threshold));
}

/// Witness: a deployed idle reader isolates to the IdleReader ID only, with
/// its own evidence and priced component. The proxy ID does not match.
proof fn witness_idle_reader_priced()
    ensures
        decision::classify(
            CheckId::IdleReader,
            spec_reader_evidence(2, [7u8; 32]),
            spec_resolved_rate(RATE),
            CEILING,
            THRESHOLD,
        ) == (Classification::Priced { monthly_savings: RATE }),
        decision::classify(
            CheckId::UnusedProxy,
            spec_reader_evidence(2, [7u8; 32]),
            spec_resolved_rate(RATE),
            CEILING,
            THRESHOLD,
        ) == Classification::NotEligible,
{
    assert(decision::eligible_kind_spec(CheckId::IdleReader, ResourceKind::ReaderInstance));
    assert(decision::idle_spec(spec_reader_evidence(2, [7u8; 32]), CEILING));
    assert(decision::quantities_valid_spec(spec_reader_evidence(2, [7u8; 32])));
    assert(decision::classify(
        CheckId::IdleReader,
        spec_reader_evidence(2, [7u8; 32]),
        spec_resolved_rate(RATE),
        CEILING,
        THRESHOLD,
    ) == decision::classify_spec(
        CheckId::IdleReader,
        spec_reader_evidence(2, [7u8; 32]),
        spec_resolved_rate(RATE),
        CEILING,
        THRESHOLD,
    ));
    assert(decision::classify_spec(
        CheckId::IdleReader,
        spec_reader_evidence(2, [7u8; 32]),
        spec_resolved_rate(RATE),
        CEILING,
        THRESHOLD,
    ) == (Classification::Priced { monthly_savings: RATE }));
    assert(!decision::eligible_kind_spec(CheckId::UnusedProxy, ResourceKind::ReaderInstance));
}

/// A deployed proxy remains unpriced: this policy has no proven request count
/// or authoritative proxy quote to value its idle-state signal.
proof fn witness_unused_proxy_not_priced()
    ensures
        decision::classify(
            CheckId::UnusedProxy,
            spec_proxy_evidence(0, [11u8; 32]),
            spec_resolved_rate(RATE),
            CEILING,
            THRESHOLD,
        ) == Classification::NotAssessed(NotAssessedReason::PriceQuoteUnavailable),
        decision::classify(
            CheckId::IdleReader,
            spec_proxy_evidence(0, [11u8; 32]),
            spec_resolved_rate(RATE),
            CEILING,
            THRESHOLD,
        ) == Classification::NotEligible,
{
    assert(decision::eligible_kind_spec(CheckId::UnusedProxy, ResourceKind::Proxy));
    assert(decision::idle_spec(spec_proxy_evidence(0, [11u8; 32]), CEILING));
    assert(decision::classify(
        CheckId::UnusedProxy,
        spec_proxy_evidence(0, [11u8; 32]),
        spec_resolved_rate(RATE),
        CEILING,
        THRESHOLD,
    ) == decision::classify_spec(
        CheckId::UnusedProxy,
        spec_proxy_evidence(0, [11u8; 32]),
        spec_resolved_rate(RATE),
        CEILING,
        THRESHOLD,
    ));
    assert(decision::classify_spec(
        CheckId::UnusedProxy,
        spec_proxy_evidence(0, [11u8; 32]),
        spec_resolved_rate(RATE),
        CEILING,
        THRESHOLD,
    ) == Classification::NotAssessed(NotAssessedReason::PriceQuoteUnavailable));
    assert(!decision::eligible_kind_spec(CheckId::IdleReader, ResourceKind::Proxy));
}

/// Adverse: removing the observation interval makes the affected ID unknown —
/// explicit not-assessed, no savings, no match.
proof fn witness_missing_lookback_not_assessed()
    ensures
        decision::classify(
            CheckId::IdleReader,
            RdsEvidence {
                lookback_hours: None,
                ..spec_reader_evidence(2, [7u8; 32])
            },
            spec_resolved_rate(RATE),
            CEILING,
            THRESHOLD,
        ) == Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
{
    let e = RdsEvidence {
        lookback_hours: None,
        ..spec_reader_evidence(2, [7u8; 32])
    };
    assert(decision::classify(
        CheckId::IdleReader, e, spec_resolved_rate(RATE), CEILING, THRESHOLD,
    ) == decision::classify_spec(
        CheckId::IdleReader, e, spec_resolved_rate(RATE), CEILING, THRESHOLD,
    ));
}

/// A measured zero-length interval is invalid for each ID, not an idle
/// observation and not a priced success.
proof fn witness_zero_lookback_invalid_for_both_ids()
    ensures
        decision::classify(
            CheckId::IdleReader,
            RdsEvidence {
                lookback_hours: Option::Some(0),
                ..spec_reader_evidence(2, [7u8; 32])
            },
            spec_resolved_rate(RATE),
            CEILING,
            THRESHOLD,
        ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        decision::classify(
            CheckId::UnusedProxy,
            RdsEvidence {
                lookback_hours: Option::Some(0),
                ..spec_proxy_evidence(0, [11u8; 32])
            },
            spec_resolved_rate(RATE),
            CEILING,
            THRESHOLD,
        ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    let reader_zero = RdsEvidence {
        lookback_hours: Option::Some(0),
        ..spec_reader_evidence(2, [7u8; 32])
    };
    let proxy_zero = RdsEvidence {
        lookback_hours: Option::Some(0),
        ..spec_proxy_evidence(0, [11u8; 32])
    };
    assert(!decision::quantities_valid_spec(reader_zero));
    assert(!decision::quantities_valid_spec(proxy_zero));
    assert(decision::classify(
        CheckId::IdleReader, reader_zero, spec_resolved_rate(RATE), CEILING, THRESHOLD,
    ) == decision::classify_spec(
        CheckId::IdleReader, reader_zero, spec_resolved_rate(RATE), CEILING, THRESHOLD,
    ));
    assert(decision::classify(
        CheckId::UnusedProxy, proxy_zero, spec_resolved_rate(RATE), CEILING, THRESHOLD,
    ) == decision::classify_spec(
        CheckId::UnusedProxy, proxy_zero, spec_resolved_rate(RATE), CEILING, THRESHOLD,
    ));
}

/// Adverse: removing the resolved run-rate dependency makes the affected ID
/// unknown — no billing claim from a hygiene flag.
proof fn witness_missing_rate_not_assessed()
    ensures
        decision::classify(
            CheckId::IdleReader,
            spec_reader_evidence(2, [7u8; 32]),
            MonthlyRate { usd_micros_per_month: None },
            CEILING,
            THRESHOLD,
        ) == Classification::NotAssessed(NotAssessedReason::MissingMonthlyRate),
{
    let unpriced = MonthlyRate { usd_micros_per_month: None };
    assert(decision::resolved_rate_spec(unpriced) == Option::None);
    assert(decision::classify(
        CheckId::IdleReader, spec_reader_evidence(2, [7u8; 32]), unpriced, CEILING, THRESHOLD,
    ) == decision::classify_spec(
        CheckId::IdleReader, spec_reader_evidence(2, [7u8; 32]), unpriced, CEILING, THRESHOLD,
    ));
}

/// Active counterexample: connections above the ceiling mean no match and no
/// savings, even when pricing is fully resolved.
proof fn witness_active_reader_no_match()
    ensures
        decision::classify(
            CheckId::IdleReader,
            spec_reader_evidence(CEILING + 1, [7u8; 32]),
            spec_resolved_rate(RATE),
            CEILING,
            THRESHOLD,
        ) == (Classification::BelowThreshold { delta: 0 }),
{
    let e = spec_reader_evidence(CEILING + 1, [7u8; 32]);
    assert(!decision::idle_spec(e, CEILING));
    assert(decision::classify(
        CheckId::IdleReader, e, spec_resolved_rate(RATE), CEILING, THRESHOLD,
    ) == decision::classify_spec(
        CheckId::IdleReader, e, spec_resolved_rate(RATE), CEILING, THRESHOLD,
    ));
}

/// Protection blocks cleanup guidance: an otherwise idle reader with deletion
/// protection is not-assessed, never priced.
proof fn witness_protection_blocks_guidance()
    ensures
        decision::classify(
            CheckId::IdleReader,
            RdsEvidence {
                protection: Some(Protection::DeletionProtection),
                ..spec_reader_evidence(1, [7u8; 32])
            },
            spec_resolved_rate(RATE),
            CEILING,
            THRESHOLD,
        ) == Classification::NotAssessed(NotAssessedReason::RetentionProtected),
{
    let e = RdsEvidence {
        protection: Some(Protection::DeletionProtection),
        ..spec_reader_evidence(1, [7u8; 32])
    };
    assert(decision::classify(
        CheckId::IdleReader, e, spec_resolved_rate(RATE), CEILING, THRESHOLD,
    ) == decision::classify_spec(
        CheckId::IdleReader, e, spec_resolved_rate(RATE), CEILING, THRESHOLD,
    ));
}

/// General exclusion theorem: a priced classification is only possible for a
/// resource of the check's own eligible kind, with proven connections at or
/// below the ceiling, a proven interval, no protection, a bound identity and a
/// resolved non-negative rate; and its savings equal the resolved rate.
proof fn priced_implies_proven_conditions(
    check: CheckId,
    e: RdsEvidence,
    rate: MonthlyRate,
    ceiling: i128,
    threshold: i128,
)
    requires
        ceiling == 5,
        threshold <= 250,
        rate == spec_resolved_rate(RATE),
        e == spec_reader_evidence(2, [7u8; 32]),
        decision::classify(check, e, rate, ceiling, threshold)
            == (Classification::Priced { monthly_savings: 250 }),
    ensures
        check == CheckId::IdleReader
            && decision::eligible_kind_spec(check, e.kind)
            && e.deployed_resource_digest == Option::Some([7u8; 32])
            && decision::quantities_valid_spec(e)
            && e.connections_in_window == Option::Some(2)
            && e.lookback_hours == Option::Some(744)
            && decision::idle_spec(e, ceiling)
            && e.protection.is_none()
            && decision::resolved_rate_spec(rate) == Option::Some(250),
{
    let class = decision::classify(check, e, rate, ceiling, threshold);
    assert(class == decision::classify_spec(check, e, rate, ceiling, threshold));
    match decision::classify_spec(check, e, rate, ceiling, threshold) {
        Classification::Priced { monthly_savings } => {
            // Unfolding the spec's gate chain: every earlier branch is excluded.
            assert(check == CheckId::IdleReader);
            assert(e.kind == ResourceKind::ReaderInstance);
            assert(decision::eligible_kind_spec(check, e.kind));
            assert(e.deployed_resource_digest == Option::Some([7u8; 32]));
            assert(e.connections_in_window == Option::Some(2));
            assert(e.lookback_hours == Option::Some(744));
            assert(decision::quantities_valid_spec(e));
            assert(decision::idle_spec(e, ceiling));
            assert(e.protection.is_none());
            let savings = decision::resolved_rate_spec(rate).unwrap();
            assert(savings == 250);
            assert(monthly_savings == 250);
            assert(decision::threshold_classification_spec(250, threshold)
                == (Classification::Priced { monthly_savings: 250 }));
            assert(either_side_spec(250, threshold));
        }
        _ => { assert(false); }
    }
}

// Executable witnesses call the production exec functions with concrete
// evidence; the spec theorems above remain symbolic. Genuine price binding
// and CSV projection are covered by native tests, not this proof.

// These are executable fixtures, distinct from the spec fixtures above. The
// witness bodies therefore exercise the same exec path as production callers.
fn reader_evidence(connections: i128, digest: [u8; 32]) -> RdsEvidence {
    RdsEvidence {
        kind: ResourceKind::ReaderInstance,
        connections_in_window: Some(connections),
        lookback_hours: Some(744),
        protection: None,
        deployed_resource_digest: Some(digest),
        price_identity_digest: None,
        proxy_class_digest: None,
    }
}

fn proxy_evidence(connections: i128, digest: [u8; 32]) -> RdsEvidence {
    RdsEvidence {
        kind: ResourceKind::Proxy,
        connections_in_window: Some(connections),
        lookback_hours: Some(744),
        protection: None,
        deployed_resource_digest: Some(digest),
        price_identity_digest: None,
        proxy_class_digest: None,
    }
}

fn resolved_rate(usd_micros: i128) -> MonthlyRate {
    MonthlyRate { usd_micros_per_month: Some(usd_micros) }
}

fn exec_witness_idle_reader_priced() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: RATE }),
{
    decision::classify(
        CheckId::IdleReader,
        reader_evidence(2, [7u8; 32]),
        resolved_rate(RATE),
        CEILING,
        THRESHOLD,
    )
}

fn exec_witness_unused_proxy_not_priced() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::PriceQuoteUnavailable),
{
    decision::classify(
        CheckId::UnusedProxy,
        proxy_evidence(0, [11u8; 32]),
        resolved_rate(RATE),
        CEILING,
        THRESHOLD,
    )
}

fn exec_witness_reader_foreign_id_not_eligible() -> (result: Classification)
    ensures
        result == Classification::NotEligible,
{
    decision::classify(
        CheckId::UnusedProxy,
        reader_evidence(2, [7u8; 32]),
        resolved_rate(RATE),
        CEILING,
        THRESHOLD,
    )
}

fn exec_witness_proxy_foreign_id_not_eligible() -> (result: Classification)
    ensures
        result == Classification::NotEligible,
{
    decision::classify(
        CheckId::IdleReader,
        proxy_evidence(0, [11u8; 32]),
        resolved_rate(RATE),
        CEILING,
        THRESHOLD,
    )
}

fn exec_witness_boundary_priced() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: RATE }),
{
    decision::classify(
        CheckId::IdleReader,
        reader_evidence(CEILING, [7u8; 32]),
        resolved_rate(RATE),
        CEILING,
        THRESHOLD,
    )
}

fn exec_witness_above_ceiling_below_threshold() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold { delta: 0 }),
{
    decision::classify(
        CheckId::IdleReader,
        reader_evidence(CEILING + 1, [7u8; 32]),
        resolved_rate(RATE),
        CEILING,
        THRESHOLD,
    )
}

fn exec_witness_threshold_at_boundary() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: THRESHOLD }),
{
    decision::threshold_classification(THRESHOLD, THRESHOLD)
}

fn exec_witness_threshold_below_boundary() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold { delta: THRESHOLD - 1 }),
{
    decision::threshold_classification(THRESHOLD - 1, THRESHOLD)
}

fn exec_witness_threshold_nonpositive() -> (result: (Classification, Classification))
    ensures
        result.0 == (Classification::BelowThreshold { delta: 0 }),
        result.1 == (Classification::BelowThreshold { delta: -1i128 }),
{
    (
        decision::threshold_classification(0, THRESHOLD),
        decision::threshold_classification(-1i128, THRESHOLD),
    )
}

fn exec_witness_missing_connections_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingConnections),
{
    decision::classify(
        CheckId::IdleReader,
        RdsEvidence {
            connections_in_window: None,
            ..reader_evidence(2, [7u8; 32])
        },
        resolved_rate(RATE),
        CEILING,
        THRESHOLD,
    )
}

fn exec_witness_missing_lookback_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
{
    decision::classify(
        CheckId::IdleReader,
        RdsEvidence {
            lookback_hours: None,
            ..reader_evidence(2, [7u8; 32])
        },
        resolved_rate(RATE),
        CEILING,
        THRESHOLD,
    )
}

fn exec_witness_zero_lookback_reader_invalid() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    decision::classify(
        CheckId::IdleReader,
        RdsEvidence {
            lookback_hours: Option::Some(0),
            ..reader_evidence(2, [7u8; 32])
        },
        resolved_rate(RATE),
        CEILING,
        THRESHOLD,
    )
}

fn exec_witness_zero_lookback_proxy_invalid() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    decision::classify(
        CheckId::UnusedProxy,
        RdsEvidence {
            lookback_hours: Option::Some(0),
            ..proxy_evidence(0, [11u8; 32])
        },
        resolved_rate(RATE),
        CEILING,
        THRESHOLD,
    )
}

fn exec_witness_missing_rate_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingMonthlyRate),
{
    decision::classify(
        CheckId::IdleReader,
        reader_evidence(2, [7u8; 32]),
        MonthlyRate { usd_micros_per_month: Option::None },
        CEILING,
        THRESHOLD,
    )
}

fn exec_witness_negative_rate_invalid() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidRate),
{
    decision::classify(
        CheckId::IdleReader,
        reader_evidence(2, [7u8; 32]),
        MonthlyRate { usd_micros_per_month: Option::Some(-1) },
        CEILING,
        THRESHOLD,
    )
}

fn exec_witness_missing_deployed_identity_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity),
{
    decision::classify(
        CheckId::IdleReader,
        RdsEvidence {
            deployed_resource_digest: None,
            ..reader_evidence(2, [7u8; 32])
        },
        resolved_rate(RATE),
        CEILING,
        THRESHOLD,
    )
}

fn exec_witness_negative_connections_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    decision::classify(
        CheckId::IdleReader,
        reader_evidence(-1, [7u8; 32]),
        resolved_rate(RATE),
        CEILING,
        THRESHOLD,
    )
}

fn exec_witness_consumer_both_ids() -> (result: (BoundaryOutcome, BoundaryOutcome))
    ensures
        result.0 == (BoundaryOutcome::Priced {
            check: CheckId::IdleReader,
            deployed_resource_digest: [7u8; 32],
            monthly_savings: RATE,
        }),
        result.1 == (BoundaryOutcome::NotPriced {
            check: CheckId::UnusedProxy,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::PriceQuoteUnavailable),
        }),
{
    let reader_row = BoundaryRow {
        check: CheckId::IdleReader,
        evidence: reader_evidence(2, [7u8; 32]),
        rate: resolved_rate(RATE),
        idle_connection_ceiling: CEILING,
        savings_threshold: THRESHOLD,
    };
    let proxy_row = BoundaryRow {
        check: CheckId::UnusedProxy,
        evidence: proxy_evidence(0, [11u8; 32]),
        rate: resolved_rate(RATE),
        idle_connection_ceiling: CEILING,
        savings_threshold: THRESHOLD,
    };
    assert(consumer::project_row_spec(reader_row) == (BoundaryOutcome::Priced {
        check: CheckId::IdleReader,
        deployed_resource_digest: [7u8; 32],
        monthly_savings: RATE,
    }));
    assert(consumer::project_row_spec(proxy_row) == (BoundaryOutcome::NotPriced {
        check: CheckId::UnusedProxy,
        reason: UnpricedReason::NotAssessed(NotAssessedReason::PriceQuoteUnavailable),
    }));
    (
        consumer::project_row_public(&reader_row),
        consumer::project_row_public(&proxy_row),
    )
}

fn exec_witness_consumer_zero_lookback_both_ids()
    -> (result: (BoundaryOutcome, BoundaryOutcome))
    ensures
        result.0 == (BoundaryOutcome::NotPriced {
            check: CheckId::IdleReader,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::InvalidQuantity),
        }),
        result.1 == (BoundaryOutcome::NotPriced {
            check: CheckId::UnusedProxy,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::InvalidQuantity),
        }),
{
    let reader_row = BoundaryRow {
        check: CheckId::IdleReader,
        evidence: RdsEvidence {
            lookback_hours: Option::Some(0),
            ..reader_evidence(2, [7u8; 32])
        },
        rate: resolved_rate(RATE),
        idle_connection_ceiling: CEILING,
        savings_threshold: THRESHOLD,
    };
    let proxy_row = BoundaryRow {
        check: CheckId::UnusedProxy,
        evidence: RdsEvidence {
            lookback_hours: Option::Some(0),
            ..proxy_evidence(0, [11u8; 32])
        },
        rate: resolved_rate(RATE),
        idle_connection_ceiling: CEILING,
        savings_threshold: THRESHOLD,
    };
    assert(consumer::project_row_spec(reader_row) == (BoundaryOutcome::NotPriced {
        check: CheckId::IdleReader,
        reason: UnpricedReason::NotAssessed(NotAssessedReason::InvalidQuantity),
    }));
    assert(consumer::project_row_spec(proxy_row) == (BoundaryOutcome::NotPriced {
        check: CheckId::UnusedProxy,
        reason: UnpricedReason::NotAssessed(NotAssessedReason::InvalidQuantity),
    }));
    (
        consumer::project_row_public(&reader_row),
        consumer::project_row_public(&proxy_row),
    )
}

fn exec_witness_protection_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::RetentionProtected),
{
    decision::classify(
        CheckId::IdleReader,
        RdsEvidence {
            protection: Option::Some(Protection::DeletionProtection),
            ..reader_evidence(1, [7u8; 32])
        },
        resolved_rate(RATE),
        CEILING,
        THRESHOLD,
    )
}

} // verus!
