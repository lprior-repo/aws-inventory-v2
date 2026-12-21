#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wrds05/consumer/binding.rs"]
mod binding;
#[path = "../../crates/assessment/src/waste/wrds05.rs"]
mod wrds05;

use vstd::prelude::*;
use wrds05::*;

verus! {

fn throughput_db(
    provisioned: Option<i128>,
    observed: Option<i128>,
    hours: Option<i128>,
    scope: bool,
) -> (db: DbEvidence)
    ensures
        db.db_kind == DbKind::ProvisionedThroughput,
        db.allocated_gib == 1000,
        db.provisioned_throughput_mbps == provisioned,
        db.observed_peak_throughput_mbps == observed,
        db.lookback_hours == hours,
        db.dependency_scope_proven == scope,
{
    DbEvidence {
        db_kind: DbKind::ProvisionedThroughput,
        allocated_gib: 1000,
        provisioned_throughput_mbps: provisioned,
        observed_peak_throughput_mbps: observed,
        observed_peak_utilization_percent: None,
        dependency_scope_proven: scope,
        lookback_hours: hours,
    }
}

fn storage_db(allocated: i128, peak: Option<i128>, hours: Option<i128>, scope: bool) -> (db:
    DbEvidence)
    ensures
        db.db_kind == DbKind::GeneralPurpose,
        db.allocated_gib == allocated,
        db.observed_peak_utilization_percent == peak,
        db.lookback_hours == hours,
        db.dependency_scope_proven == scope,
{
    DbEvidence {
        db_kind: DbKind::GeneralPurpose,
        allocated_gib: allocated,
        provisioned_throughput_mbps: None,
        observed_peak_throughput_mbps: None,
        observed_peak_utilization_percent: peak,
        dependency_scope_proven: scope,
        lookback_hours: hours,
    }
}

fn rates() -> Rates {
    rates_all()
}

proof fn witness_consumer_rejects_foreign_resource_or_observation() {
    let expected_resource = [1u8;32];
    let expected_reference = [2u8;32];
    assert(binding::evidence_binding_matches(
        expected_resource,
        expected_resource,
        expected_reference,
        expected_reference,
    ));
    assert(!binding::evidence_binding_matches(
        expected_resource,
        [3u8;32],
        expected_reference,
        expected_reference,
    ));
    assert(!binding::evidence_binding_matches(
        expected_resource,
        expected_resource,
        expected_reference,
        [4u8;32],
    ));
}

/// Verus proof-side abstraction of the production price-authority gate in
/// `project_one`. The deployed-resource digest and selected evidence-reference
/// matcher below is the production helper imported by `consumer.rs` and proved
/// directly; this models the separately resolved PriceIndex rate conditions.
#[derive(Clone, Copy)]
struct PriceAuthorityWitness {
    region_matches: bool,
    source_digest_present: bool,
    offer_identity_present: bool,
    rate_date: i128,
    quoted_at: i128,
    source_date: i128,
    observed_date: i128,
    publication_date: i128,
    effective_start: i128,
    effective_end: Option<i128>,
    currency_is_usd: bool,
    unit_matches_check: bool,
}

open spec fn authority_matches_finding(authority: PriceAuthorityWitness) -> bool {
    authority.region_matches && authority.source_digest_present && authority.offer_identity_present
        && authority.rate_date <= authority.source_date && authority.quoted_at
        <= authority.source_date && authority.publication_date == authority.source_date
        && authority.source_date <= authority.observed_date && authority.publication_date
        <= authority.observed_date && authority.rate_date <= authority.observed_date
        && authority.quoted_at <= authority.observed_date && authority.effective_start
        <= authority.quoted_at && match authority.effective_end {
        Some(end) => authority.quoted_at < end,
        None => true,
    } && authority.currency_is_usd && authority.unit_matches_check
}

fn authority_matches_finding_exec(authority: PriceAuthorityWitness) -> (matches: bool)
    ensures
        matches == authority_matches_finding(authority),
{
    let interval_contains_rate = match authority.effective_end {
        Some(end) => authority.effective_start <= authority.quoted_at && authority.quoted_at < end,
        None => authority.effective_start <= authority.quoted_at,
    };
    authority.region_matches && authority.source_digest_present && authority.offer_identity_present
        && authority.rate_date <= authority.source_date && authority.quoted_at
        <= authority.source_date && authority.publication_date == authority.source_date
        && authority.source_date <= authority.observed_date && authority.publication_date
        <= authority.observed_date && authority.rate_date <= authority.observed_date
        && authority.quoted_at <= authority.observed_date && interval_contains_rate
        && authority.currency_is_usd && authority.unit_matches_check
}

fn classify_with_price_authority(
    check: CheckId,
    db: DbEvidence,
    rates: Rates,
    threshold: i128,
    authority: PriceAuthorityWitness,
) -> (result: Classification)
    ensures
        !authority_matches_finding(authority) ==> match check {
            CheckId::ExcessThroughput => result == Classification::NotAssessed(
                NotAssessedReason::MissingThroughputRate,
            ),
            CheckId::UnderusedStorage => result == Classification::NotAssessed(
                NotAssessedReason::MissingStorageRate,
            ),
        },
{
    if !authority_matches_finding_exec(authority) {
        match check {
            CheckId::ExcessThroughput => Classification::NotAssessed(
                NotAssessedReason::MissingThroughputRate,
            ),
            CheckId::UnderusedStorage => Classification::NotAssessed(
                NotAssessedReason::MissingStorageRate,
            ),
        }
    } else {
        classify(check, db, rates, threshold)
    }
}

fn production_authority() -> (authority: PriceAuthorityWitness)
    ensures
        authority_matches_finding(authority),
{
    PriceAuthorityWitness {
        region_matches: true,
        source_digest_present: true,
        offer_identity_present: true,
        rate_date: 20260101,
        quoted_at: 20260115,
        source_date: 20260201,
        observed_date: 20260220,
        publication_date: 20260201,
        effective_start: 20260101,
        effective_end: None,
        currency_is_usd: true,
        unit_matches_check: true,
    }
}

proof fn witness_production_pricing_requires_resolved_authority() {
    let evidence = throughput_db(Some(500), Some(0), Some(720), true);
    let authority = production_authority();
    assert(classify_with_price_authority(
        CheckId::ExcessThroughput,
        evidence,
        rates_all(),
        100,
        authority,
    ) == Classification::Priced { monthly_savings: 984 });
    let foreign_region = PriceAuthorityWitness { region_matches: false, ..authority };
    assert(classify_with_price_authority(
        CheckId::ExcessThroughput,
        evidence,
        rates_all(),
        100,
        foreign_region,
    ) == Classification::NotAssessed(NotAssessedReason::MissingThroughputRate));
    let future_source = PriceAuthorityWitness { source_date: 20260221, ..authority };
    assert(classify_with_price_authority(
        CheckId::ExcessThroughput,
        evidence,
        rates_all(),
        100,
        future_source,
    ) == Classification::NotAssessed(NotAssessedReason::MissingThroughputRate));
    let future_publication = PriceAuthorityWitness { publication_date: 20260221, ..authority };
    assert(classify_with_price_authority(
        CheckId::ExcessThroughput,
        evidence,
        rates_all(),
        100,
        future_publication,
    ) == Classification::NotAssessed(NotAssessedReason::MissingThroughputRate));
    let mismatched_publication = PriceAuthorityWitness { publication_date: 20260202, ..authority };
    assert(classify_with_price_authority(
        CheckId::ExcessThroughput,
        evidence,
        rates_all(),
        100,
        mismatched_publication,
    ) == Classification::NotAssessed(NotAssessedReason::MissingThroughputRate));
    let missing_offer_identity = PriceAuthorityWitness {
        offer_identity_present: false,
        ..authority
    };
    assert(classify_with_price_authority(
        CheckId::ExcessThroughput,
        evidence,
        rates_all(),
        100,
        missing_offer_identity,
    ) == Classification::NotAssessed(NotAssessedReason::MissingThroughputRate));

    let wrong_currency = PriceAuthorityWitness { currency_is_usd: false, ..authority };
    assert(classify_with_price_authority(
        CheckId::ExcessThroughput,
        evidence,
        rates_all(),
        100,
        wrong_currency,
    ) == Classification::NotAssessed(NotAssessedReason::MissingThroughputRate));
    let wrong_unit = PriceAuthorityWitness { unit_matches_check: false, ..authority };
    assert(classify_with_price_authority(
        CheckId::ExcessThroughput,
        evidence,
        rates_all(),
        100,
        wrong_unit,
    ) == Classification::NotAssessed(NotAssessedReason::MissingThroughputRate));
    let expired_interval = PriceAuthorityWitness { effective_end: Some(20260115), ..authority };
    assert(classify_with_price_authority(
        CheckId::ExcessThroughput,
        evidence,
        rates_all(),
        100,
        expired_interval,
    ) == Classification::NotAssessed(NotAssessedReason::MissingThroughputRate));
    let future_rate = PriceAuthorityWitness { rate_date: 20260221, ..authority };
    assert(classify_with_price_authority(
        CheckId::ExcessThroughput,
        evidence,
        rates_all(),
        100,
        future_rate,
    ) == Classification::NotAssessed(NotAssessedReason::MissingThroughputRate));
    let rate_after_publication = PriceAuthorityWitness { rate_date: 20260202, ..authority };
    assert(classify_with_price_authority(
        CheckId::ExcessThroughput,
        evidence,
        rates_all(),
        100,
        rate_after_publication,
    ) == Classification::NotAssessed(NotAssessedReason::MissingThroughputRate));
    let quote_after_publication = PriceAuthorityWitness { quoted_at: 20260202, ..authority };
    assert(classify_with_price_authority(
        CheckId::ExcessThroughput,
        evidence,
        rates_all(),
        100,
        quote_after_publication,
    ) == Classification::NotAssessed(NotAssessedReason::MissingThroughputRate));
    let storage_evidence = storage_db(400, Some(5), Some(720), true);
    assert(classify_with_price_authority(
        CheckId::UnderusedStorage,
        storage_evidence,
        rates_all(),
        100,
        authority,
    ) == Classification::Priced { monthly_savings: 300 });
}

proof fn witness_missing_proven_rate_cannot_be_priced() {
    let missing = classify_with_price_authority(
        CheckId::UnderusedStorage,
        storage_db(400, Some(5), Some(720), true),
        rates_all(),
        100,
        PriceAuthorityWitness { region_matches: false, ..production_authority() },
    );
    assert(missing == Classification::NotAssessed(NotAssessedReason::MissingStorageRate));
}

proof fn witness_missing_throughput_authority_cannot_be_priced() {
    let missing = classify_with_price_authority(
        CheckId::ExcessThroughput,
        throughput_db(Some(500), Some(0), Some(720), true),
        rates_all(),
        100,
        PriceAuthorityWitness { source_digest_present: false, ..production_authority() },
    );
    assert(missing == Classification::NotAssessed(NotAssessedReason::MissingThroughputRate));
}

/// io1/io2 deployed evidence: 500 provisioned MB/s, no more than 8 MB/s demand,
/// 720-hour scoped lookback; only the excess-throughput rule prices 984 monthly units.
fn witness_excess_throughput_deployed() {
    let db = throughput_db(Some(500), Some(0), Some(720), true);
    assert(classify(CheckId::ExcessThroughput, db, rates_all(), 100) == Classification::Priced {
        monthly_savings: 984,
    });
    assert(classify(CheckId::UnderusedStorage, db, rates_all(), 100)
        == Classification::NotEligible);
}

/// gp2 deployed evidence: 400 GiB with 5% peak demand and 20 GiB headroom;
/// only the underused-storage rule prices 300 monthly units.
fn witness_underused_storage_deployed() {
    let db = storage_db(400, Some(5), Some(720), true);
    assert(classify(CheckId::UnderusedStorage, db, rates_all(), 100) == Classification::Priced {
        monthly_savings: 300,
    });
    assert(classify(CheckId::ExcessThroughput, db, rates_all(), 100)
        == Classification::NotEligible);
}

fn witness_storage_at_ten_percent_not_eligible() {
    assert(classify(
        CheckId::UnderusedStorage,
        storage_db(400, Some(10), Some(720), true),
        rates_all(),
        0,
    ) == Classification::NotEligible);
}

fn witness_missing_throughput_observation_is_unknown() {
    assert(classify(
        CheckId::ExcessThroughput,
        throughput_db(Some(500), None, Some(720), true),
        rates_all(),
        1,
    ) == Classification::NotAssessed(NotAssessedReason::MissingThroughputObservation));
}

fn witness_missing_scope_and_short_interval_are_unknown() {
    assert(classify(
        CheckId::UnderusedStorage,
        storage_db(400, Some(5), Some(720), false),
        rates_all(),
        1,
    ) == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope));
    assert(classify(
        CheckId::ExcessThroughput,
        throughput_db(Some(500), Some(0), Some(719), true),
        rates_all(),
        1,
    ) == Classification::NotAssessed(NotAssessedReason::InsufficientLookback));
}

fn witness_excess_equals_floor_is_not_savings() {
    assert(classify(
        CheckId::ExcessThroughput,
        throughput_db(Some(8), Some(0), Some(720), true),
        rates_all(),
        0,
    ) == Classification::NotEligible);
}

fn witness_observed_use_counterexample_is_ineligible() {
    assert(classify(
        CheckId::ExcessThroughput,
        throughput_db(Some(500), Some(9), Some(720), true),
        rates_all(),
        0,
    ) == Classification::NotEligible);
}

fn witness_zero_excess_not_eligible() {
    assert(classify(
        CheckId::ExcessThroughput,
        throughput_db(Some(8), Some(8), Some(720), true),
        rates_all(),
        0,
    ) == Classification::NotEligible);
    assert(classify(
        CheckId::ExcessThroughput,
        throughput_db(Some(5), Some(6), Some(720), true),
        rates_all(),
        0,
    ) == Classification::NotEligible);
}

fn witness_active_counterexample_and_threshold_boundary() {
    assert(classify(
        CheckId::ExcessThroughput,
        throughput_db(Some(500), Some(600), Some(720), true),
        rates_all(),
        0,
    ) == Classification::NotEligible);
    assert(classify(
        CheckId::ExcessThroughput,
        throughput_db(Some(7), Some(0), Some(720), true),
        rates_all(),
        0,
    ) == Classification::NotEligible);
    assert(classify(
        CheckId::UnderusedStorage,
        storage_db(400, Some(10), Some(720), true),
        rates_all(),
        0,
    ) == Classification::NotEligible);
    assert(threshold_classification(100, 100) == Classification::Priced { monthly_savings: 100 });
    assert(threshold_classification(99, 100) == Classification::BelowThreshold { delta: 99 });
}

fn main() {
}

} // verus!
