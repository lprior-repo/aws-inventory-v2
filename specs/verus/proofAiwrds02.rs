#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wrds02/decision.rs"]
pub mod decision;
#[path = "../../crates/assessment/src/prices/p01/decision.rs"]
mod p01_decision;
mod prices {
    pub(crate) use crate::p01_decision as decision;
}

use decision::{
    CheckId, Classification, MonthlyRate, NotAssessedReason, PricingGateError, Protection,
    RdsEvidence, ResourceKind, either_side_spec,
};
use vstd::prelude::*;
type ResourceDigest = [u8; 32usize];

verus! {

pub open spec fn reader_digest_spec() -> ResourceDigest {
    [7u8;32usize]
}

pub open spec fn proxy_digest_spec() -> ResourceDigest {
    [11u8;32usize]
}

pub open spec fn price_identity_spec() -> ResourceDigest {
    [13u8;32usize]
}

exec fn reader_digest() -> (result: ResourceDigest)
    ensures
        result == reader_digest_spec(),
{
    [7u8;32usize]
}

exec fn proxy_digest() -> (result: ResourceDigest)
    ensures
        result == proxy_digest_spec(),
{
    [11u8;32usize]
}

exec fn price_identity() -> (result: ResourceDigest)
    ensures
        result == price_identity_spec(),
{
    [13u8;32usize]
}

pub open spec fn spec_reader_evidence(connections: i128, digest: ResourceDigest) -> RdsEvidence {
    RdsEvidence {
        kind: ResourceKind::ReaderInstance,
        connections_in_window: Some(connections),
        connection_metrics_complete: Some(true),
        billed_reader_hours_scaled: Some(7_300_000_000_000),
        billed_resource_digest: Some(digest),
        backend_connections_in_window: None,
        is_reader: Some(true),
        no_failover_duty: Some(true),
        no_read_capacity_duty: Some(true),
        lookback_hours: Some(720),
        target_references_complete: None,
        consumer_scope_complete: None,
        has_registered_consumer: None,
        has_latent_consumer: None,
        has_dr_consumer: None,
        owner_confirmed_no_consumer: None,
        protection: None,
        deployed_resource_digest: Some(digest),
        price_identity_digest: Some(price_identity_spec()),
        proxy_class_digest: None,
    }
}

proof fn deployed_quote_request_gate_accepts_usd_reader(
    evidence: RdsEvidence,
    digest: ResourceDigest,
)
    requires
        evidence.deployed_resource_digest == Some(digest),
        evidence.kind == ResourceKind::ReaderInstance,
        evidence.is_reader == Some(true),
        evidence.price_identity_digest == Some(price_identity_spec()),
        decision::quote_request_details_match_spec(
            evidence.price_identity_digest,
            Some(price_identity_spec()),
            true,
            true,
        ),
    ensures
        decision::pricing_request_gate_spec(
            evidence,
            digest,
            true,
            evidence.price_identity_digest,
            Some(price_identity_spec()),
            true,
            true,
        ) == Ok(()),
{
    decision::pricing_request_gate_accepts_usd_reader(
        evidence,
        digest,
        evidence.price_identity_digest,
        Some(price_identity_spec()),
    );
    assert(decision::pricing_request_gate_spec(
        evidence,
        digest,
        true,
        evidence.price_identity_digest,
        Some(price_identity_spec()),
        true,
        true,
    ) == Ok(()));
}

proof fn deployed_quote_request_gate_rejects_eur(evidence: RdsEvidence, digest: ResourceDigest)
    requires
        evidence.deployed_resource_digest == Some(digest),
        evidence.kind == ResourceKind::ReaderInstance,
        evidence.is_reader == Some(true),
        evidence.price_identity_digest == Some(price_identity_spec()),
        decision::quote_request_details_match_spec(
            evidence.price_identity_digest,
            Some(price_identity_spec()),
            true,
            true,
        ),
    ensures
        decision::pricing_request_gate_spec(
            evidence,
            digest,
            false,
            evidence.price_identity_digest,
            Some(price_identity_spec()),
            true,
            true,
        ) == Err(PricingGateError::PriceQuoteUnavailable),
{
    decision::pricing_request_gate_rejects_quote(
        evidence,
        digest,
        false,
        evidence.price_identity_digest,
        Some(price_identity_spec()),
        true,
        true,
    );
    assert(decision::pricing_request_gate_spec(
        evidence,
        digest,
        false,
        evidence.price_identity_digest,
        Some(price_identity_spec()),
        true,
        true,
    ) == Err(PricingGateError::PriceQuoteUnavailable));
}

proof fn quote_request_gate_rejects_identity_mismatch(
    evidence: RdsEvidence,
    digest: ResourceDigest,
    request_identity: ResourceDigest,
)
    requires
        evidence.deployed_resource_digest == Some(digest),
        evidence.kind == ResourceKind::ReaderInstance,
        evidence.is_reader == Some(true),
        evidence.price_identity_digest == Some(price_identity_spec()),
        request_identity != price_identity_spec(),
    ensures
        decision::pricing_request_gate_spec(
            evidence,
            digest,
            true,
            evidence.price_identity_digest,
            Some(request_identity),
            true,
            true,
        ) == Err(PricingGateError::PriceQuoteUnavailable),
{
    reveal(decision::quote_request_details_match_spec);
    decision::pricing_request_gate_rejects_quote(
        evidence,
        digest,
        true,
        evidence.price_identity_digest,
        Some(request_identity),
        true,
        true,
    );
    assert(!decision::quote_request_details_match_spec(
        evidence.price_identity_digest,
        Some(request_identity),
        true,
        true,
    ));
    assert(decision::pricing_request_gate_spec(
        evidence,
        digest,
        true,
        evidence.price_identity_digest,
        Some(request_identity),
        true,
        true,
    ) == Err(PricingGateError::PriceQuoteUnavailable));
}

proof fn deployed_quote_request_gate_rejects_resource_mismatch(
    evidence: RdsEvidence,
    request_digest: ResourceDigest,
)
    requires
        evidence.deployed_resource_digest.is_some(),
        evidence.deployed_resource_digest != Some(request_digest),
    ensures
        decision::pricing_request_gate_spec(
            evidence,
            request_digest,
            true,
            evidence.price_identity_digest,
            Some(price_identity_spec()),
            true,
            true,
        ) == Err(PricingGateError::PriceResourceMismatch),
{
    decision::pricing_request_gate_rejects_resource_mismatch(
        evidence,
        request_digest,
        evidence.price_identity_digest,
        Some(price_identity_spec()),
        true,
        true,
    );
    assert(decision::pricing_request_gate_spec(
        evidence,
        request_digest,
        true,
        evidence.price_identity_digest,
        Some(price_identity_spec()),
        true,
        true,
    ) == Err(PricingGateError::PriceResourceMismatch));
}

proof fn finding_binding_requires_exact_resource_and_check(
    evidence: RdsEvidence,
    digest: ResourceDigest,
)
    requires
        evidence.deployed_resource_digest == Some(digest),
    ensures
        decision::finding_binding_matches_spec(
            CheckId::IdleReader,
            evidence,
            digest,
            ResourceKind::ReaderInstance,
        ) == (evidence.kind == ResourceKind::ReaderInstance),
{
    assert(decision::finding_binding_matches_spec(
        CheckId::IdleReader,
        evidence,
        digest,
        ResourceKind::ReaderInstance,
    ) == (evidence.kind == ResourceKind::ReaderInstance));
}

spec fn spec_proxy_evidence(connections: i128, digest: ResourceDigest) -> RdsEvidence {
    RdsEvidence {
        kind: ResourceKind::Proxy,
        connections_in_window: Some(connections),
        connection_metrics_complete: Some(true),
        billed_reader_hours_scaled: None,
        billed_resource_digest: None,
        backend_connections_in_window: Some(0),
        is_reader: None,
        no_failover_duty: None,
        no_read_capacity_duty: None,
        lookback_hours: Some(720),
        target_references_complete: Some(true),
        consumer_scope_complete: Some(true),
        has_registered_consumer: Some(false),
        has_latent_consumer: Some(false),
        has_dr_consumer: Some(false),
        owner_confirmed_no_consumer: Some(true),
        protection: None,
        deployed_resource_digest: Some(digest),
        price_identity_digest: None,
        proxy_class_digest: None,
    }
}

spec fn spec_supplied_monthly_rate(usd_micros: i128) -> MonthlyRate {
    MonthlyRate { usd_micros_per_month: Some(usd_micros) }
}


const THRESHOLD: i128 = 100;

const RATE: i128 = 250;

proof fn threshold_boundary_exact(savings: i128, threshold: i128)
    ensures
        match decision::threshold_classification_spec(savings, threshold) {
            Classification::Priced { monthly_savings } => {
                monthly_savings == savings && savings > 0 && savings >= threshold
            },
            Classification::BelowThreshold { delta } => {
                delta == savings && (savings <= 0 || savings < threshold)
            },
            _ => false,
        },
{
    assert(decision::either_side_spec(savings, threshold));
}

proof fn witness_nonzero_reader_not_priced()
    ensures
        decision::classify_spec(
            CheckId::IdleReader,
            spec_reader_evidence(1i128, reader_digest_spec()),
            spec_supplied_monthly_rate(RATE),
            THRESHOLD,
        ) == (Classification::BelowThreshold { delta: 0 }),
{
    reveal(decision::classify_spec);
    reveal(decision::eligible_kind_spec);
    reveal(decision::reader_role_valid_spec);
    reveal(decision::quantities_valid_spec);
    reveal(decision::opt_nonneg_spec);
    reveal(decision::idle_spec);
    assert(decision::classify_spec(
        CheckId::IdleReader,
        spec_reader_evidence(1i128, reader_digest_spec()),
        spec_supplied_monthly_rate(RATE),
        THRESHOLD,
    ) == Classification::BelowThreshold { delta: 0 });
}

proof fn witness_idle_reader_priced()
    ensures
        decision::classify_spec(
            CheckId::IdleReader,
            spec_reader_evidence(0i128, reader_digest_spec()),
            spec_supplied_monthly_rate(RATE),
            THRESHOLD,
        ) == (Classification::Priced { monthly_savings: RATE }),
        decision::classify_spec(
            CheckId::UnusedProxy,
            spec_reader_evidence(0i128, reader_digest_spec()),
            spec_supplied_monthly_rate(RATE),
            THRESHOLD,
        ) == Classification::NotEligible,
{
    assert(decision::eligible_kind_spec(CheckId::IdleReader, ResourceKind::ReaderInstance));
    reveal(decision::classify_spec);
    reveal(decision::eligible_kind_spec);
    assert(decision::classify_spec(
        CheckId::IdleReader,
        spec_reader_evidence(0i128, reader_digest_spec()),
        spec_supplied_monthly_rate(RATE),
        THRESHOLD,
    ) == (Classification::Priced { monthly_savings: RATE }));
    assert(!decision::eligible_kind_spec(CheckId::UnusedProxy, ResourceKind::ReaderInstance));
}

proof fn witness_missing_billed_quantity_not_assessed()
    ensures
        decision::classify_spec(
            CheckId::IdleReader,
            RdsEvidence { billed_reader_hours_scaled: None, ..spec_reader_evidence(0i128, reader_digest_spec()) },
            spec_supplied_monthly_rate(RATE), THRESHOLD,
        ) == Classification::NotAssessed(NotAssessedReason::MissingBilledQuantity),
{
    reveal(decision::classify_spec);
    assert(decision::classify_spec(
        CheckId::IdleReader,
        RdsEvidence { billed_reader_hours_scaled: None, ..spec_reader_evidence(0i128, reader_digest_spec()) },
        spec_supplied_monthly_rate(RATE), THRESHOLD,
    ) == Classification::NotAssessed(NotAssessedReason::MissingBilledQuantity));
}

proof fn witness_negative_billed_quantity_not_assessed()
    ensures
        decision::classify_spec(
            CheckId::IdleReader,
            RdsEvidence { billed_reader_hours_scaled: Some(-2i128), ..spec_reader_evidence(0i128, reader_digest_spec()) },
            spec_supplied_monthly_rate(RATE), THRESHOLD,
        ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    reveal(decision::classify_spec);
    reveal(decision::quantities_valid_spec);
    assert(decision::classify_spec(
        CheckId::IdleReader,
        RdsEvidence { billed_reader_hours_scaled: Some(-2i128), ..spec_reader_evidence(0i128, reader_digest_spec()) },
        spec_supplied_monthly_rate(RATE), THRESHOLD,
    ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
}

proof fn witness_billed_guard_uses_exact_quantity(evidence: RdsEvidence, digest: ResourceDigest)
    requires
        evidence.billed_resource_digest == Some(digest),
        evidence.billed_reader_hours_scaled == Some(3650i128),
    ensures
        decision::billed_hours_for_pricing_spec(evidence, digest, true, true, 3650i128) == Ok(3650i128),
{
    assert(decision::billed_hours_for_pricing_spec(evidence, digest, true, true, 3650i128) == Ok(3650i128));
}

proof fn witness_billed_guard_rejects_missing(evidence: RdsEvidence, digest: ResourceDigest)
    requires
        evidence.billed_resource_digest == Some(digest),
        evidence.billed_reader_hours_scaled == None,
    ensures
        decision::billed_hours_for_pricing_spec(evidence, digest, true, false, 0i128) == Err(NotAssessedReason::MissingBilledQuantity),
{
    assert(decision::billed_hours_for_pricing_spec(evidence, digest, true, false, 0i128) == Err(NotAssessedReason::MissingBilledQuantity));
}

proof fn witness_billed_guard_rejects_negative(evidence: RdsEvidence, digest: ResourceDigest)
    requires
        evidence.billed_resource_digest == Some(digest),
        evidence.billed_reader_hours_scaled == Some(-2i128),
    ensures
        decision::billed_hours_for_pricing_spec(evidence, digest, true, true, -2i128) == Err(NotAssessedReason::InvalidQuantity),
{
    assert(decision::billed_hours_for_pricing_spec(evidence, digest, true, true, -2i128) == Err(NotAssessedReason::InvalidQuantity));
}

proof fn witness_billed_guard_rejects_mismatched_digest(evidence: RdsEvidence, request: ResourceDigest)
    requires
        evidence.billed_resource_digest != Some(request),
    ensures
        decision::billed_hours_for_pricing_spec(evidence, request, false, true, 0i128) == Err(NotAssessedReason::MissingBilledQuantity),
{
    assert(decision::billed_hours_for_pricing_spec(evidence, request, false, true, 0i128) == Err(NotAssessedReason::MissingBilledQuantity));
}
proof fn witness_production_pricing_chain()
    ensures
        decision::priced_amount_from_hours_spec(3_650_000_000_000i128.checked_mul(10_000_000_000i128).unwrap()).unwrap()
            == 3_650_000_000_000i128,
        decision::monthly_rate_from_scaled_amount_spec(3_650_000_000_000i128) == Some(365_000_000i128),
        decision::priced_amount_from_hours_spec(1_825_000_000_000i128.checked_mul(10_000_000_000i128).unwrap()).unwrap()
            == 1_825_000_000_000i128,
        decision::monthly_rate_from_scaled_amount_spec(1_825_000_000_000i128) == Some(182_500_000i128),
        decision::monthly_rate_from_scaled_amount_spec(
            decision::priced_amount_from_hours_spec(3_650_000_000_000i128.checked_mul(10_000_000_000i128).unwrap()).unwrap(),
        ).unwrap() == 365_000_000i128,
        decision::monthly_rate_from_scaled_amount_spec(
            decision::priced_amount_from_hours_spec(1_825_000_000_000i128.checked_mul(10_000_000_000i128).unwrap()).unwrap(),
        ).unwrap() == 182_500_000i128,
        decision::classify_spec(
            CheckId::IdleReader,
            RdsEvidence { billed_reader_hours_scaled: Some(3_650_000_000_000), ..spec_reader_evidence(0, reader_digest_spec()) },
            spec_supplied_monthly_rate(decision::monthly_rate_from_scaled_amount_spec(decision::priced_amount_from_hours_spec(3_650_000_000_000i128.checked_mul(10_000_000_000i128).unwrap()).unwrap()).unwrap()),
            THRESHOLD,
        ) == (Classification::Priced { monthly_savings: 365_000_000 }),
        decision::classify_spec(
            CheckId::IdleReader,
            RdsEvidence { billed_reader_hours_scaled: Some(1_825_000_000_000), ..spec_reader_evidence(0, reader_digest_spec()) },
            spec_supplied_monthly_rate(decision::monthly_rate_from_scaled_amount_spec(decision::priced_amount_from_hours_spec(1_825_000_000_000i128.checked_mul(10_000_000_000i128).unwrap()).unwrap()).unwrap()),
            THRESHOLD,
        ) == (Classification::Priced { monthly_savings: 182_500_000 }),
        decision::classify_spec(
            CheckId::IdleReader,
            RdsEvidence { billed_reader_hours_scaled: Some(3_650_000_000_000), ..spec_reader_evidence(0, reader_digest_spec()) },
            spec_supplied_monthly_rate(decision::monthly_rate_from_scaled_amount_spec(decision::priced_amount_from_hours_spec(3_650_000_000_000i128.checked_mul(10_000_000_000i128).unwrap()).unwrap()).unwrap()),
            THRESHOLD,
        ) != decision::classify_spec(
            CheckId::IdleReader,
            RdsEvidence { billed_reader_hours_scaled: Some(1_825_000_000_000), ..spec_reader_evidence(0, reader_digest_spec()) },
            spec_supplied_monthly_rate(decision::monthly_rate_from_scaled_amount_spec(decision::priced_amount_from_hours_spec(1_825_000_000_000i128.checked_mul(10_000_000_000i128).unwrap()).unwrap()).unwrap()),
            THRESHOLD,
        ),
{
    reveal(decision::priced_amount_from_hours_spec);
    reveal(decision::monthly_rate_from_scaled_amount_spec);
    assert(decision::priced_amount_from_hours_spec(3_650_000_000_000i128.checked_mul(10_000_000_000i128).unwrap()).unwrap()
        == 3_650_000_000_000i128);
    assert(decision::monthly_rate_from_scaled_amount_spec(3_650_000_000_000i128) == Some(365_000_000i128));
    assert(decision::priced_amount_from_hours_spec(1_825_000_000_000i128.checked_mul(10_000_000_000i128).unwrap()).unwrap()
        == 1_825_000_000_000i128);
    assert(decision::monthly_rate_from_scaled_amount_spec(1_825_000_000_000i128) == Some(182_500_000i128));
    assert(decision::monthly_rate_from_scaled_amount_spec(decision::priced_amount_from_hours_spec(3_650_000_000_000i128.checked_mul(10_000_000_000i128).unwrap()).unwrap()).unwrap() == 365_000_000i128);
    assert(decision::monthly_rate_from_scaled_amount_spec(decision::priced_amount_from_hours_spec(1_825_000_000_000i128.checked_mul(10_000_000_000i128).unwrap()).unwrap()).unwrap() == 182_500_000i128);
    reveal(decision::classify_spec);
    assert(decision::classify_spec(
        CheckId::IdleReader,
        RdsEvidence { billed_reader_hours_scaled: Some(3_650_000_000_000), ..spec_reader_evidence(0, reader_digest_spec()) },
        spec_supplied_monthly_rate(decision::monthly_rate_from_scaled_amount_spec(decision::priced_amount_from_hours_spec(3_650_000_000_000i128.checked_mul(10_000_000_000i128).unwrap()).unwrap()).unwrap()),
        THRESHOLD,
    ) == (Classification::Priced { monthly_savings: 365_000_000 }));
    assert(decision::classify_spec(
        CheckId::IdleReader,
        RdsEvidence { billed_reader_hours_scaled: Some(1_825_000_000_000), ..spec_reader_evidence(0, reader_digest_spec()) },
        spec_supplied_monthly_rate(decision::monthly_rate_from_scaled_amount_spec(decision::priced_amount_from_hours_spec(1_825_000_000_000i128.checked_mul(10_000_000_000i128).unwrap()).unwrap()).unwrap()),
        THRESHOLD,
    ) == (Classification::Priced { monthly_savings: 182_500_000 }));
    assert(decision::classify_spec(
        CheckId::IdleReader,
        RdsEvidence { billed_reader_hours_scaled: Some(3_650_000_000_000), ..spec_reader_evidence(0, reader_digest_spec()) },
        spec_supplied_monthly_rate(decision::monthly_rate_from_scaled_amount_spec(decision::priced_amount_from_hours_spec(3_650_000_000_000i128.checked_mul(10_000_000_000i128).unwrap()).unwrap()).unwrap()),
        THRESHOLD,
    ) != decision::classify_spec(
        CheckId::IdleReader,
        RdsEvidence { billed_reader_hours_scaled: Some(1_825_000_000_000), ..spec_reader_evidence(0, reader_digest_spec()) },
        spec_supplied_monthly_rate(decision::monthly_rate_from_scaled_amount_spec(decision::priced_amount_from_hours_spec(1_825_000_000_000i128.checked_mul(10_000_000_000i128).unwrap()).unwrap()).unwrap()),
        THRESHOLD,
    ));
}

pub open spec fn consumer_pricing_chain_spec(
    billed_hours: i128,
    hourly_rate_scaled: i128,
    quote_scaled_amount: i128,
) -> Result<i128, NotAssessedReason> {
    match billed_hours.checked_mul(hourly_rate_scaled) {
        None => Err(NotAssessedReason::PriceQuoteUnavailable),
        Some(product) => match decision::priced_amount_from_hours_spec(product) {
            None => Err(NotAssessedReason::PriceQuoteUnavailable),
            Some(amount) => {
                if amount != quote_scaled_amount {
                    Err(NotAssessedReason::PriceQuoteUnavailable)
                } else {
                    match decision::monthly_rate_from_scaled_amount_spec(amount) {
                        Some(micros) => Ok(micros),
                        None => Err(NotAssessedReason::PriceQuoteUnavailable),
                    }
                }
            }
        }
    }
}

proof fn witness_consumer_pricing_mismatch_rejects_quote()
    ensures
        consumer_pricing_chain_spec(3_650_000_000_000i128, 10_000_000_000i128, 1_825_000_000_000i128)
            == Err(NotAssessedReason::PriceQuoteUnavailable),
        consumer_pricing_chain_spec(3_650_000_000_000i128, 10_000_000_000i128, 3_650_000_000_000i128)
            == Ok(365_000_000i128),
{
    reveal(decision::priced_amount_from_hours_spec);
    reveal(decision::monthly_rate_from_scaled_amount_spec);
    assert(consumer_pricing_chain_spec(3_650_000_000_000i128, 10_000_000_000i128, 1_825_000_000_000i128)
        == Err(NotAssessedReason::PriceQuoteUnavailable));
    assert(consumer_pricing_chain_spec(3_650_000_000_000i128, 10_000_000_000i128, 3_650_000_000_000i128)
        == Ok(365_000_000i128));
}

proof fn witness_quantity_rejection_precedes_pricing(digest: ResourceDigest)
    requires
        digest == reader_digest_spec(),
    ensures
        decision::billed_hours_for_pricing_spec(
            RdsEvidence { billed_resource_digest: None, ..spec_reader_evidence(0, digest) },
            digest,
            false,
            true,
            0,
        ) == Err(NotAssessedReason::MissingBilledQuantity),
        decision::classify_spec(
            CheckId::IdleReader,
            RdsEvidence { billed_reader_hours_scaled: None, ..spec_reader_evidence(0, digest) },
            spec_supplied_monthly_rate(365_000_000),
            THRESHOLD,
        ) == Classification::NotAssessed(NotAssessedReason::MissingBilledQuantity),
        decision::classify_spec(
            CheckId::IdleReader,
            RdsEvidence { billed_reader_hours_scaled: Some(-1i128), ..spec_reader_evidence(0, digest) },
            spec_supplied_monthly_rate(365_000_000),
            THRESHOLD,
        ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    assert(decision::billed_hours_for_pricing_spec(
        RdsEvidence { billed_resource_digest: None, ..spec_reader_evidence(0, digest) },
        digest,
        false,
        true,
        0,
    ) == Err(NotAssessedReason::MissingBilledQuantity));
    reveal(decision::classify_spec);
    assert(decision::classify_spec(
        CheckId::IdleReader,
        RdsEvidence { billed_reader_hours_scaled: None, ..spec_reader_evidence(0, digest) },
        spec_supplied_monthly_rate(365_000_000),
        THRESHOLD,
    ) == Classification::NotAssessed(NotAssessedReason::MissingBilledQuantity));
    reveal(decision::quantities_valid_spec);
    assert(decision::classify_spec(
        CheckId::IdleReader,
        RdsEvidence { billed_reader_hours_scaled: Some(-1i128), ..spec_reader_evidence(0, digest) },
        spec_supplied_monthly_rate(365_000_000),
        THRESHOLD,
    ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
}

exec fn half_billed_quantity_changes_production_price(
    evidence: RdsEvidence,
    digest: ResourceDigest,
) -> (amount: i128)
    requires
        decision::billed_hours_for_pricing_spec(
            evidence,
            digest,
            evidence.billed_resource_digest == Some(digest),
            evidence.billed_reader_hours_scaled.is_some(),
            evidence.billed_reader_hours_scaled.unwrap_or(0),
        ) == Ok(3650i128),
    ensures
        amount == 3650i128,
{
    let digest_matches = evidence.billed_resource_digest == Some(digest);
    let has_billed = evidence.billed_reader_hours_scaled.is_some();
    let billed_hours_scalar = evidence.billed_reader_hours_scaled.unwrap_or(0);
    assert(digest_matches == (evidence.billed_resource_digest == Some(digest)));
    assert(has_billed == evidence.billed_reader_hours_scaled.is_some());
    assert(billed_hours_scalar == evidence.billed_reader_hours_scaled.unwrap_or(0));
    reveal(decision::billed_hours_for_pricing_spec);
    assert(decision::billed_hours_for_pricing_spec(
        evidence, digest, digest_matches, has_billed, billed_hours_scalar,
    ) == Ok(3650i128));
    match decision::billed_hours_for_pricing(
        evidence, digest, digest_matches, has_billed, billed_hours_scalar,
    ) {
        Ok(hours) => match prices::decision::checked_price_amount(
            10_000_000_000i128, hours, true, (), (),
        ) {
            Ok((amount, (), ())) => amount,
            Err(_) => 0i128,
        },
        Err(_) => 0i128,
    }
}
proof fn witness_mismatched_billed_digest_not_assessed()
    ensures
        decision::finding_binding_matches_spec(
            CheckId::IdleReader,
            RdsEvidence { billed_resource_digest: Some([12u8; 32usize]), deployed_resource_digest: Some([7u8; 32usize]), ..spec_reader_evidence(0i128, [7u8; 32usize]) },
            [7u8; 32usize],
            ResourceKind::ReaderInstance,
        ),
        decision::classify_spec(
            CheckId::IdleReader,
            RdsEvidence { billed_resource_digest: Some([12u8; 32usize]), deployed_resource_digest: Some([7u8; 32usize]), ..spec_reader_evidence(0i128, [7u8; 32usize]) },
            spec_supplied_monthly_rate(RATE), THRESHOLD,
        ) == Classification::NotAssessed(NotAssessedReason::MissingBilledQuantity),
{
    reveal(decision::classify_spec);
    reveal(decision::reader_role_valid_spec);
    reveal(decision::quantities_valid_spec);
    reveal(decision::opt_nonneg_spec);
    reveal(decision::eligible_kind_spec);
    reveal(decision::billed_quantity_matches_deployed_spec);
    assert(reader_digest_spec() == [7u8; 32usize]);
    assert(([12u8; 32usize]@)[0] == 12u8);
    assert(([7u8; 32usize]@)[0] == 7u8);
    assert(([12u8; 32usize]@)[0] != ([7u8; 32usize]@)[0]);
    assert(!decision::billed_quantity_matches_deployed_spec(
        RdsEvidence { billed_resource_digest: Some([12u8; 32usize]), deployed_resource_digest: Some([7u8; 32usize]), ..spec_reader_evidence(0i128, [7u8; 32usize]) }
    ));
}

proof fn witness_unused_proxy_not_priced()
    ensures
        decision::classify_spec(
            CheckId::UnusedProxy,
            spec_proxy_evidence(0i128, proxy_digest_spec()),
            spec_supplied_monthly_rate(RATE),
            THRESHOLD,
        ) == Classification::NotAssessed(NotAssessedReason::PriceQuoteUnavailable),
        decision::classify_spec(
            CheckId::IdleReader,
            spec_proxy_evidence(0i128, proxy_digest_spec()),
            spec_supplied_monthly_rate(RATE),
            THRESHOLD,
        ) == Classification::NotEligible,
{
    assert(decision::eligible_kind_spec(CheckId::UnusedProxy, ResourceKind::Proxy));
    reveal(decision::classify_spec);
    reveal(decision::eligible_kind_spec);
    assert(decision::classify_spec(
        CheckId::UnusedProxy,
        spec_proxy_evidence(0i128, proxy_digest_spec()),
        spec_supplied_monthly_rate(RATE),
        THRESHOLD,
    ) == Classification::NotAssessed(NotAssessedReason::PriceQuoteUnavailable));
    assert(!decision::eligible_kind_spec(CheckId::IdleReader, ResourceKind::Proxy));
}

proof fn witness_missing_lookback_not_assessed()
    ensures
        decision::classify_spec(
            CheckId::IdleReader,
            RdsEvidence {
                lookback_hours: None,
                ..spec_reader_evidence(0i128, reader_digest_spec())
            },
            spec_supplied_monthly_rate(RATE),
            THRESHOLD,
        ) == Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
{
    let e = RdsEvidence {
        lookback_hours: None,
        ..spec_reader_evidence(0i128, reader_digest_spec())
    };
    reveal(decision::classify_spec);
    reveal(decision::eligible_kind_spec);
    reveal(decision::reader_role_valid_spec);
    reveal(decision::quantities_valid_spec);
    reveal(decision::opt_nonneg_spec);
    reveal(decision::idle_spec);
    assert(decision::classify_spec(
        CheckId::IdleReader,
        e,
        spec_supplied_monthly_rate(RATE),
        THRESHOLD,
    ) == Classification::NotAssessed(NotAssessedReason::MissingLookbackHours));
}

proof fn witness_zero_lookback_invalid_for_both_ids()
    ensures
        decision::classify_spec(
            CheckId::IdleReader,
            RdsEvidence {
                lookback_hours: Option::Some(0),
                ..spec_reader_evidence(0i128, reader_digest_spec())
            },
            spec_supplied_monthly_rate(RATE),
            THRESHOLD,
        ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        decision::classify_spec(
            CheckId::UnusedProxy,
            RdsEvidence {
                lookback_hours: Option::Some(0),
                ..spec_proxy_evidence(0i128, proxy_digest_spec())
            },
            spec_supplied_monthly_rate(RATE),
            THRESHOLD,
        ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    let reader_zero = RdsEvidence {
        lookback_hours: Option::Some(0),
        ..spec_reader_evidence(0i128, reader_digest_spec())
    };
    let proxy_zero = RdsEvidence {
        lookback_hours: Option::Some(0),
        ..spec_proxy_evidence(0i128, proxy_digest_spec())
    };
    assert(!decision::quantities_valid_spec(reader_zero));
    assert(!decision::quantities_valid_spec(proxy_zero));
    reveal(decision::classify_spec);
    reveal(decision::eligible_kind_spec);
    reveal(decision::reader_role_valid_spec);
    reveal(decision::quantities_valid_spec);
    reveal(decision::opt_nonneg_spec);
    reveal(decision::idle_spec);
    assert(decision::classify_spec(
        CheckId::IdleReader,
        reader_zero,
        spec_supplied_monthly_rate(RATE),
        THRESHOLD,
    ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    assert(decision::classify_spec(
        CheckId::UnusedProxy,
        proxy_zero,
        spec_supplied_monthly_rate(RATE),
        THRESHOLD,
    ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
}

proof fn witness_missing_rate_not_assessed()
    ensures
        decision::classify_spec(
            CheckId::IdleReader,
            spec_reader_evidence(0i128, reader_digest_spec()),
            MonthlyRate { usd_micros_per_month: None },
            THRESHOLD,
        ) == Classification::NotAssessed(NotAssessedReason::MissingMonthlyRate),
{
    let unpriced = MonthlyRate { usd_micros_per_month: None };
    assert(decision::resolved_rate_spec(unpriced) == Option::None);
    reveal(decision::classify_spec);
    reveal(decision::eligible_kind_spec);
    reveal(decision::reader_role_valid_spec);
    reveal(decision::quantities_valid_spec);
    reveal(decision::opt_nonneg_spec);
    reveal(decision::idle_spec);
    assert(decision::classify_spec(
            CheckId::IdleReader,
            spec_reader_evidence(0i128, reader_digest_spec()),
            unpriced,
            THRESHOLD,
    ) == Classification::NotAssessed(NotAssessedReason::MissingMonthlyRate));
}

proof fn witness_active_reader_no_match()
    ensures
        decision::classify_spec(
            CheckId::IdleReader,
            spec_reader_evidence(1i128, reader_digest_spec()),
            spec_supplied_monthly_rate(RATE),
            THRESHOLD,
        ) == (Classification::BelowThreshold { delta: 0 }),
{
    let e = spec_reader_evidence(1i128, reader_digest_spec());
    assert(!decision::idle_spec(e));
    reveal(decision::classify_spec);
    reveal(decision::eligible_kind_spec);
    reveal(decision::reader_role_valid_spec);
    reveal(decision::quantities_valid_spec);
    reveal(decision::opt_nonneg_spec);
    reveal(decision::idle_spec);
    reveal(decision::threshold_classification_spec);
    assert(decision::classify_spec(
        CheckId::IdleReader,
        e,
        spec_supplied_monthly_rate(RATE),
        THRESHOLD,
    ) == (Classification::BelowThreshold { delta: 0 }));
}

proof fn witness_protection_blocks_guidance()
    ensures
        decision::classify_spec(
            CheckId::IdleReader,
            RdsEvidence {
                protection: Some(Protection::DeletionProtection),
                ..spec_reader_evidence(0i128, reader_digest_spec())
            },
            spec_supplied_monthly_rate(RATE),
            THRESHOLD,
        ) == Classification::NotAssessed(NotAssessedReason::RetentionProtected),
{
    let e = RdsEvidence {
        protection: Some(Protection::DeletionProtection),
        ..spec_reader_evidence(0i128, reader_digest_spec())
    };
    reveal(decision::classify_spec);
    reveal(decision::eligible_kind_spec);
    reveal(decision::reader_role_valid_spec);
    reveal(decision::quantities_valid_spec);
    reveal(decision::opt_nonneg_spec);
    reveal(decision::idle_spec);
    assert(decision::classify_spec(
        CheckId::IdleReader,
        e,
        spec_supplied_monthly_rate(RATE),
        THRESHOLD,
    ) == Classification::NotAssessed(NotAssessedReason::RetentionProtected));
}

proof fn priced_implies_proven_conditions(
    check: CheckId,
    e: RdsEvidence,
    rate: MonthlyRate,
    threshold: i128,
)
    requires
        threshold <= 250,
        rate == spec_supplied_monthly_rate(RATE),
        e == spec_reader_evidence(0i128, reader_digest_spec()),
        decision::classify_spec(check, e, rate, threshold) == (Classification::Priced {
            monthly_savings: 250,
        }),
    ensures
        check == CheckId::IdleReader && decision::eligible_kind_spec(check, e.kind)
            && e.deployed_resource_digest == Option::Some(reader_digest_spec())
            && decision::quantities_valid_spec(e) && e.connections_in_window == Option::Some(0)
            && e.lookback_hours == Option::Some(720) && decision::idle_spec(e)
            && decision::reader_duties_clear_spec(e)
            && e.protection.is_none() && decision::resolved_rate_spec(rate) == Option::Some(250),
{
    let class = decision::classify_spec(check, e, rate, threshold);
    assert(class == decision::classify_spec(check, e, rate, threshold));
    match decision::classify_spec(check, e, rate, threshold) {
        Classification::Priced { monthly_savings } => {
            assert(check == CheckId::IdleReader);
            assert(e.kind == ResourceKind::ReaderInstance);
            assert(decision::eligible_kind_spec(check, e.kind));
            assert(e.deployed_resource_digest == Option::Some(reader_digest_spec()));
            assert(e.connections_in_window == Option::Some(0));
            assert(e.lookback_hours == Option::Some(720));
            assert(decision::quantities_valid_spec(e));
            assert(decision::idle_spec(e));
            assert(decision::reader_duties_clear_spec(e));
            assert(e.protection.is_none());
            let savings = decision::resolved_rate_spec(rate).unwrap();
            assert(savings == 250);
            assert(monthly_savings == 250);
            assert(decision::threshold_classification_spec(250, threshold) == (
            Classification::Priced { monthly_savings: 250 }));
            assert(either_side_spec(250, threshold));
        },
        _ => {
            assert(false);
        },
    }
}

fn reader_evidence(connections: i128, digest: ResourceDigest) -> (result: RdsEvidence)
    ensures
        result == spec_reader_evidence(connections, digest),
{
    RdsEvidence {
        kind: ResourceKind::ReaderInstance,
        connections_in_window: Some(connections),
        connection_metrics_complete: Some(true),
        billed_reader_hours_scaled: Some(7_300_000_000_000),
        billed_resource_digest: Some(digest),
        backend_connections_in_window: None,
        is_reader: Some(true),
        no_failover_duty: Some(true),
        no_read_capacity_duty: Some(true),
        lookback_hours: Some(720),
        target_references_complete: None,
        consumer_scope_complete: None,
        has_registered_consumer: None,
        has_latent_consumer: None,
        has_dr_consumer: None,
        owner_confirmed_no_consumer: None,
        protection: None,
        deployed_resource_digest: Some(digest),
        price_identity_digest: Some(price_identity()),
        proxy_class_digest: None,
    }
}

fn proxy_evidence(connections: i128, digest: ResourceDigest) -> (result: RdsEvidence)
    ensures
        result == spec_proxy_evidence(connections, digest),
{
    RdsEvidence {
        kind: ResourceKind::Proxy,
        connections_in_window: Some(connections),
        connection_metrics_complete: Some(true),
        billed_reader_hours_scaled: None,
        billed_resource_digest: None,
        backend_connections_in_window: Some(0),
        is_reader: None,
        no_failover_duty: None,
        no_read_capacity_duty: None,
        lookback_hours: Some(720),
        target_references_complete: Some(true),
        consumer_scope_complete: Some(true),
        has_registered_consumer: Some(false),
        has_latent_consumer: Some(false),
        has_dr_consumer: Some(false),
        owner_confirmed_no_consumer: Some(true),
        protection: None,
        deployed_resource_digest: Some(digest),
        price_identity_digest: None,
        proxy_class_digest: None,
    }
}

fn supplied_monthly_rate(usd_micros: i128) -> (result: MonthlyRate)
    ensures
        result == spec_supplied_monthly_rate(usd_micros),
{
    MonthlyRate::unbound(Option::Some(usd_micros))
}

fn exec_witness_quote_request_gate_accepts_usd_reader() -> (result: Result<(), PricingGateError>)
    ensures
        result == Ok(()),
{
    let digest = reader_digest();
    let identity = price_identity();
    let evidence = reader_evidence(0, digest);
    let result = decision::pricing_request_gate(
        evidence,
        digest,
        true,
        Some(identity),
        Some(identity),
        true,
        true,
    );
    assert(result == Ok(()));
    result
}

fn exec_witness_quote_request_gate_rejects_eur() -> (result: Result<(), PricingGateError>)
    ensures
        result == Err(PricingGateError::PriceQuoteUnavailable),
{
    let digest = reader_digest();
    let identity = price_identity();
    let evidence = reader_evidence(0, digest);
    let result = decision::pricing_request_gate(
        evidence,
        digest,
        false,
        Some(identity),
        Some(identity),
        true,
        true,
    );
    assert(result == Err(PricingGateError::PriceQuoteUnavailable));
    result
}

fn exec_witness_finding_binding_exact_reader() -> (result: bool)
    ensures
        result,
{
    let digest = reader_digest();
    let evidence = reader_evidence(0, digest);
    let result = decision::finding_binding_matches(
        CheckId::IdleReader,
        evidence,
        digest,
        ResourceKind::ReaderInstance,
    );
    assert(result);
    result
}

fn exec_witness_finding_binding_rejects_wrong_kind() -> (result: bool)
    ensures
        !result,
{
    let digest = reader_digest();
    let evidence = reader_evidence(0, digest);
    let result = decision::finding_binding_matches(
        CheckId::IdleReader,
        evidence,
        digest,
        ResourceKind::Proxy,
    );
    assert(!result);
    result
}

fn exec_witness_idle_reader_priced() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: RATE }),
{
    let digest = reader_digest();
    let evidence = reader_evidence(0, digest);
    let result = decision::classify(
        CheckId::IdleReader,
        evidence,
        supplied_monthly_rate(RATE),
        THRESHOLD,
    );
    assert(result == (Classification::Priced { monthly_savings: RATE }));
    result
}

fn exec_witness_scaled_amount_converts_to_monthly_rate() -> (result: Option<i128>)
    ensures
        result == Some(730_000i128),
{
    let scaled_amount = 7_300_000_000i128;
    let result = decision::monthly_rate_from_scaled_amount(scaled_amount);
    assert(result == Some(730_000i128));
    result
}

fn exec_witness_unused_proxy_not_priced() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::PriceQuoteUnavailable),
{
    let digest = proxy_digest();
    let result = decision::classify(
        CheckId::UnusedProxy,
        proxy_evidence(0, digest),
        supplied_monthly_rate(RATE),
        THRESHOLD,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::PriceQuoteUnavailable));
    result
}

fn exec_witness_reader_foreign_id_not_eligible() -> (result: Classification)
    ensures
        result == Classification::NotEligible,
{
    let digest = reader_digest();
    let result = decision::classify(
        CheckId::UnusedProxy,
        reader_evidence(0, digest),
        supplied_monthly_rate(RATE),
        THRESHOLD,
    );
    assert(result == Classification::NotEligible);
    result
}

fn exec_witness_proxy_foreign_id_not_eligible() -> (result: Classification)
    ensures
        result == Classification::NotEligible,
{
    let digest = proxy_digest();
    let result = decision::classify(
        CheckId::IdleReader,
        proxy_evidence(0, digest),
        supplied_monthly_rate(RATE),
        THRESHOLD,
    );
    assert(result == Classification::NotEligible);
    result
}

fn exec_witness_boundary_priced() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: RATE }),
{
    let digest = reader_digest();
    let result = decision::classify(
        CheckId::IdleReader,
        reader_evidence(0, digest),
        supplied_monthly_rate(RATE),
        THRESHOLD,
    );
    assert(result == (Classification::Priced { monthly_savings: RATE }));
    result
}

fn exec_witness_above_ceiling_below_threshold() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold { delta: 0 }),
{
    let digest = reader_digest();
    let result = decision::classify(
        CheckId::IdleReader,
        reader_evidence(1i128, digest),
        supplied_monthly_rate(RATE),
        THRESHOLD,
    );
    assert(result == (Classification::BelowThreshold { delta: 0 }));
    result
}

fn exec_witness_threshold_at_boundary() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: THRESHOLD }),
{
    let result = decision::threshold_classification(THRESHOLD, THRESHOLD);
    assert(result == (Classification::Priced { monthly_savings: THRESHOLD }));
    result
}

fn exec_witness_threshold_below_boundary() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold { delta: 99i128 }),
{
    let result = decision::threshold_classification(THRESHOLD - 1i128, THRESHOLD);
    assert(result == (Classification::BelowThreshold { delta: 99i128 }));
    result
}

fn exec_witness_threshold_nonpositive() -> (result: (Classification, Classification))
    ensures
        result.0 == (Classification::BelowThreshold { delta: 0 }),
        result.1 == (Classification::BelowThreshold { delta: -1i128 }),
{
    let zero = decision::threshold_classification(0, THRESHOLD);
    let negative = decision::threshold_classification(-1i128, THRESHOLD);
    let result = (zero, negative);
    assert(result.0 == (Classification::BelowThreshold { delta: 0 }));
    assert(result.1 == (Classification::BelowThreshold { delta: -1i128 }));
    result
}

fn exec_witness_missing_connections_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingConnections),
{
    let digest = reader_digest();
    let evidence = RdsEvidence { connections_in_window: None, ..reader_evidence(0, digest) };
    let result = decision::classify(
        CheckId::IdleReader,
        evidence,
        supplied_monthly_rate(RATE),
        THRESHOLD,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingConnections));
    result
}

fn exec_witness_missing_lookback_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
{
    let digest = reader_digest();
    let evidence = RdsEvidence { lookback_hours: None, ..reader_evidence(0, digest) };
    let result = decision::classify(
        CheckId::IdleReader,
        evidence,
        supplied_monthly_rate(RATE),
        THRESHOLD,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingLookbackHours));
    result
}

fn exec_witness_zero_lookback_reader_invalid() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    let digest = reader_digest();
    let evidence = RdsEvidence { lookback_hours: Some(0), ..reader_evidence(0, digest) };
    let result = decision::classify(
        CheckId::IdleReader,
        evidence,
        supplied_monthly_rate(RATE),
        THRESHOLD,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    result
}

fn exec_witness_zero_lookback_proxy_invalid() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    let digest = proxy_digest();
    let evidence = RdsEvidence { lookback_hours: Some(0), ..proxy_evidence(0, digest) };
    let result = decision::classify(
        CheckId::UnusedProxy,
        evidence,
        supplied_monthly_rate(RATE),
        THRESHOLD,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    result
}

fn exec_witness_missing_reader_role_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingReaderRole),
{
    let digest = reader_digest();
    let evidence = RdsEvidence { is_reader: Some(false), ..reader_evidence(0i128, digest) };
    let result = decision::classify(
        CheckId::IdleReader,
        evidence,
        supplied_monthly_rate(RATE),
        THRESHOLD,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingReaderRole));
    result
}

fn exec_witness_unknown_reader_role_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingReaderRole),
{
    let digest = reader_digest();
    let evidence = RdsEvidence { is_reader: None, ..reader_evidence(0i128, digest) };
    let result = decision::classify(
        CheckId::IdleReader,
        evidence,
        supplied_monthly_rate(RATE),
        THRESHOLD,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingReaderRole));
    result
}

fn exec_witness_missing_rate_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingMonthlyRate),
{
    let digest = reader_digest();
    let result = decision::classify(
        CheckId::IdleReader,
        reader_evidence(0, digest),
        MonthlyRate::unbound(None),
        THRESHOLD,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingMonthlyRate));
    result
}

fn exec_witness_negative_rate_invalid() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidRate),
{
    let digest = reader_digest();
    let result = decision::classify(
        CheckId::IdleReader,
        reader_evidence(0, digest),
        MonthlyRate::unbound(Some(-1i128)),
        THRESHOLD,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidRate));
    result
}

fn exec_witness_missing_deployed_identity_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity),
{
    let digest = reader_digest();
    let evidence = RdsEvidence { deployed_resource_digest: None, ..reader_evidence(0, digest) };
    let result = decision::classify(
        CheckId::IdleReader,
        evidence,
        supplied_monthly_rate(RATE),
        THRESHOLD,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity));
    result
}

fn exec_witness_negative_connections_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    let digest = reader_digest();
    let result = decision::classify(
        CheckId::IdleReader,
        reader_evidence(-1, digest),
        supplied_monthly_rate(RATE),
        THRESHOLD,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    result
}

fn exec_witness_protection_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::RetentionProtected),
{
    let digest = reader_digest();
    let evidence = RdsEvidence {
        protection: Option::Some(Protection::DeletionProtection),
        ..reader_evidence(0, digest)
    };
    let result = decision::classify(
        CheckId::IdleReader,
        evidence,
        supplied_monthly_rate(RATE),
        THRESHOLD,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::RetentionProtected));
    result
}

}
