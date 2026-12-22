#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wcontainers08.rs"]
mod wcontainers08;

use vstd::prelude::*;
use wcontainers08::*;

verus! {

fn witness_consumer_expired_caller_quote_remains_unpriced() -> (out: Option<Outcome>)
    ensures
        out == Some(Outcome::Unpriced(UnpricedReason::NoResourceBoundMonthlyQuote)),
{
    let classification = wcontainers08::classify(
        PreviewEvidence {
            kind: PreviewKind::PreviewNamespace,
            state: Some(PreviewState::Expired),
            expired_at_ms: Some(1_000),
            evaluated_ms: 1_000i64 + 8i64 * 86_400_000i64,
            monthly_cost: Some(4_500),
            price_observed_at_ms: Some(1_000),
            protected: Some(false),
        },
        7 * 86_400_000,
    );
    assert(classification == (Classification::Priced { monthly_savings: 4_500 }));
    let result = wcontainers08::project_consumer(classification, false, None);
    assert(result == Some(Outcome::Unpriced(UnpricedReason::NoResourceBoundMonthlyQuote)));
    result
}

fn witness_expired_unpriced() -> (out: Option<Outcome>)
    ensures
        out == Some(Outcome::Unpriced(UnpricedReason::MissingProvenMonthlyCost)),
{
    let classification = wcontainers08::classify(
        PreviewEvidence {
            kind: PreviewKind::PreviewNamespace,
            state: Some(PreviewState::Expired),
            expired_at_ms: Some(1_000),
            evaluated_ms: 1_000i64 + 8i64 * 86_400_000i64,
            monthly_cost: None,
            price_observed_at_ms: None,
            protected: Some(false),
        },
        7 * 86_400_000,
    );
    assert(classification == Classification::ExpiredUnpriced);
    let result = wcontainers08::project_consumer(classification, false, None);
    assert(result == Some(Outcome::Unpriced(UnpricedReason::MissingProvenMonthlyCost)));
    result
}

fn witness_consumer_missing_scope_overrides_classification() -> (out: Option<Outcome>)
    ensures
        out == Some(Outcome::NotAssessed(UnknownReason::MissingDependencyScope)),
{
    let result = wcontainers08::project_consumer(
        Classification::Priced { monthly_savings: 4_500 },
        true,
        None,
    );
    assert(result == Some(Outcome::NotAssessed(UnknownReason::MissingDependencyScope)));
    result
}

fn witness_consumer_active_missing_scope_has_no_match() -> (out: Option<Outcome>)
    ensures
        out == None::<Outcome>,
{
    let classification = wcontainers08::classify(
        PreviewEvidence {
            kind: PreviewKind::PreviewNamespace,
            state: Some(PreviewState::Active),
            expired_at_ms: None,
            evaluated_ms: 1_000i64 + 8i64 * 86_400_000i64,
            monthly_cost: Some(4_500),
            price_observed_at_ms: Some(1_000),
            protected: Some(false),
        },
        7 * 86_400_000,
    );
    assert(classification == Classification::NotEligible);
    let result = wcontainers08::project_consumer(classification, true, None);
    assert(result == None::<Outcome>);
    result
}

fn witness_consumer_rejected_quote_has_no_savings() -> (out: Option<Outcome>)
    ensures
        out == Some(Outcome::NotAssessed(UnknownReason::WrongQuoteScope)),
{
    let result = wcontainers08::project_consumer(
        Classification::Priced { monthly_savings: 4_500 },
        false,
        Some(UnknownReason::WrongQuoteScope),
    );
    assert(result == Some(Outcome::NotAssessed(UnknownReason::WrongQuoteScope)));
    result
}

fn witness_missing_evidence_projects_unknown() -> (out: Option<Outcome>)
    ensures
        out == Some(
            Outcome::NotAssessed(UnknownReason::Evidence(NotAssessedReason::MissingExpiry)),
        ),
{
    let classification = wcontainers08::classify(
        PreviewEvidence {
            kind: PreviewKind::PreviewNamespace,
            state: Some(PreviewState::Expired),
            expired_at_ms: None,
            evaluated_ms: 1_000i64 + 8i64 * 86_400_000i64,
            monthly_cost: Some(4_500),
            price_observed_at_ms: Some(1_000),
            protected: Some(false),
        },
        7 * 86_400_000,
    );
    assert(classification == Classification::NotAssessed(NotAssessedReason::MissingExpiry));
    let result = wcontainers08::project_consumer(classification, false, None);
    assert(result == Some(
        Outcome::NotAssessed(UnknownReason::Evidence(NotAssessedReason::MissingExpiry)),
    ));
    result
}

fn witness_protected_excluded() -> (out: Option<Outcome>)
    ensures
        out == Some(Outcome::Excluded),
{
    let classification = wcontainers08::classify(
        PreviewEvidence {
            kind: PreviewKind::PreviewNamespace,
            state: Some(PreviewState::Expired),
            expired_at_ms: Some(1_000),
            evaluated_ms: 1_000i64 + 8i64 * 86_400_000i64,
            monthly_cost: Some(4_500),
            price_observed_at_ms: Some(1_000),
            protected: Some(true),
        },
        7 * 86_400_000,
    );
    assert(classification == Classification::Excluded);
    let result = wcontainers08::project_consumer(classification, false, None);
    assert(result == Some(Outcome::Excluded));
    result
}

fn witness_unknown_protection_not_assessed() -> (out: Option<Outcome>)
    ensures
        out == Some(
            Outcome::NotAssessed(UnknownReason::Evidence(NotAssessedReason::MissingProtection)),
        ),
{
    let classification = wcontainers08::classify(
        PreviewEvidence {
            kind: PreviewKind::PreviewNamespace,
            state: Some(PreviewState::Expired),
            expired_at_ms: Some(1_000),
            evaluated_ms: 1_000i64 + 8i64 * 86_400_000i64,
            monthly_cost: Some(4_500),
            price_observed_at_ms: Some(1_000),
            protected: None,
        },
        7 * 86_400_000,
    );
    assert(classification == Classification::NotAssessed(NotAssessedReason::MissingProtection));
    let result = wcontainers08::project_consumer(classification, false, None);
    assert(result == Some(
        Outcome::NotAssessed(UnknownReason::Evidence(NotAssessedReason::MissingProtection)),
    ));
    result
}

fn witness_unknown_protection_below_threshold_not_assessed() -> (out: Classification)
    ensures
        out == Classification::NotAssessed(NotAssessedReason::MissingProtection),
{
    let result = wcontainers08::classify(
        PreviewEvidence {
            kind: PreviewKind::PreviewNamespace,
            state: Some(PreviewState::Expired),
            expired_at_ms: Some(1_000),
            evaluated_ms: 1_000i64 + 7i64 * 86_400_000i64 - 1i64,
            monthly_cost: Some(4_500),
            price_observed_at_ms: Some(1_000),
            protected: None,
        },
        7 * 86_400_000,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingProtection));
    result
}

fn witness_missing_expiry_not_assessed() -> (out: Classification)
    ensures
        out == Classification::NotAssessed(NotAssessedReason::MissingExpiry),
{
    let result = wcontainers08::classify(
        PreviewEvidence {
            kind: PreviewKind::PreviewNamespace,
            state: Some(PreviewState::Expired),
            expired_at_ms: None,
            evaluated_ms: 1_000i64 + 8i64 * 86_400_000i64,
            monthly_cost: Some(4_500),
            price_observed_at_ms: Some(1_000),
            protected: Some(false),
        },
        7 * 86_400_000,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingExpiry));
    result
}

fn witness_missing_state_not_assessed() -> (out: Classification)
    ensures
        out == Classification::NotAssessed(NotAssessedReason::MissingState),
{
    let result = wcontainers08::classify(
        PreviewEvidence {
            kind: PreviewKind::PreviewNamespace,
            state: None,
            expired_at_ms: Some(1_000),
            evaluated_ms: 1_000i64 + 8i64 * 86_400_000i64,
            monthly_cost: Some(4_500),
            price_observed_at_ms: Some(1_000),
            protected: Some(false),
        },
        7 * 86_400_000,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingState));
    result
}

fn witness_active_not_eligible() -> (out: Classification)
    ensures
        out == Classification::NotEligible,
{
    let result = wcontainers08::classify(
        PreviewEvidence {
            kind: PreviewKind::PreviewNamespace,
            state: Some(PreviewState::Active),
            expired_at_ms: None,
            evaluated_ms: 1_000i64 + 8i64 * 86_400_000i64,
            monthly_cost: Some(4_500),
            price_observed_at_ms: Some(1_000),
            protected: Some(false),
        },
        7 * 86_400_000,
    );
    assert(result == Classification::NotEligible);
    result
}

fn witness_threshold_exact() -> (out: Classification)
    ensures
        out == (Classification::Priced { monthly_savings: 4_500 }),
{
    let result = wcontainers08::classify(
        PreviewEvidence {
            kind: PreviewKind::PreviewNamespace,
            state: Some(PreviewState::Expired),
            expired_at_ms: Some(1_000),
            evaluated_ms: 1_000i64 + 7i64 * 86_400_000i64,
            monthly_cost: Some(4_500),
            price_observed_at_ms: Some(1_000),
            protected: Some(false),
        },
        7 * 86_400_000,
    );
    assert(result == (Classification::Priced { monthly_savings: 4_500 }));
    result
}

fn witness_threshold_below() -> (out: Classification)
    ensures
        out == (Classification::BelowThreshold { expired_ms: 604_799_999i128 }),
{
    let result = wcontainers08::classify(
        PreviewEvidence {
            kind: PreviewKind::PreviewNamespace,
            state: Some(PreviewState::Expired),
            expired_at_ms: Some(1_000),
            evaluated_ms: 1_000i64 + 7i64 * 86_400_000i64 - 1i64,
            monthly_cost: Some(4_500),
            price_observed_at_ms: Some(1_000),
            protected: Some(false),
        },
        7 * 86_400_000,
    );
    assert(result == (Classification::BelowThreshold { expired_ms: 604_799_999i128 }));
    result
}

fn witness_future_expiry_below_threshold() -> (out: Classification)
    ensures
        out == (Classification::BelowThreshold { expired_ms: -1_000_000i128 }),
{
    let result = wcontainers08::classify(
        PreviewEvidence {
            kind: PreviewKind::PreviewNamespace,
            state: Some(PreviewState::Expired),
            expired_at_ms: Some(2_000_000),
            evaluated_ms: 1_000_000,
            monthly_cost: Some(4_500),
            price_observed_at_ms: Some(1_000),
            protected: Some(false),
        },
        7 * 86_400_000,
    );
    assert(result == (Classification::BelowThreshold { expired_ms: -1_000_000i128 }));
    result
}

fn witness_negative_cost_invalid() -> (out: Classification)
    ensures
        out == Classification::NotAssessed(NotAssessedReason::InvalidCost),
{
    let result = wcontainers08::classify(
        PreviewEvidence {
            kind: PreviewKind::PreviewNamespace,
            state: Some(PreviewState::Expired),
            expired_at_ms: Some(1_000),
            evaluated_ms: 1_000i64 + 8i64 * 86_400_000i64,
            monthly_cost: Some(-4_500),
            price_observed_at_ms: Some(1_000),
            protected: Some(false),
        },
        7 * 86_400_000,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidCost));
    result
}

fn witness_missing_price_date_not_assessed() -> (out: Classification)
    ensures
        out == Classification::NotAssessed(NotAssessedReason::MissingPriceDate),
{
    let result = wcontainers08::classify(
        PreviewEvidence {
            kind: PreviewKind::PreviewNamespace,
            state: Some(PreviewState::Expired),
            expired_at_ms: Some(1_000),
            evaluated_ms: 1_000i64 + 8i64 * 86_400_000i64,
            monthly_cost: Some(4_500),
            price_observed_at_ms: None,
            protected: Some(false),
        },
        7 * 86_400_000,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingPriceDate));
    result
}

fn witness_fresh_price_date_is_priced() -> (out: Classification)
    ensures
        out == (Classification::Priced { monthly_savings: 4_500 }),
{
    let result = wcontainers08::classify(
        PreviewEvidence {
            kind: PreviewKind::PreviewNamespace,
            state: Some(PreviewState::Expired),
            expired_at_ms: Some(1_000),
            evaluated_ms: 1_000i64 + 8i64 * 86_400_000i64,
            monthly_cost: Some(4_500),
            price_observed_at_ms: Some(1_000i64),
            protected: Some(false),
        },
        7 * 86_400_000,
    );
    assert(result == (Classification::Priced { monthly_savings: 4_500 }));
    result
}

fn witness_stale_price_interval_not_assessed() -> (out: Classification)
    ensures
        out == Classification::NotAssessed(NotAssessedReason::StalePriceDate),
{
    let result = wcontainers08::classify(
        PreviewEvidence {
            kind: PreviewKind::PreviewNamespace,
            state: Some(PreviewState::Expired),
            expired_at_ms: Some(20i64 * 86_400_000i64 + 1_000i64),
            evaluated_ms: 40i64 * 86_400_000i64 + 1_000i64,
            monthly_cost: Some(4_500),
            price_observed_at_ms: Some(1_000i64),
            protected: Some(false),
        },
        7 * 86_400_000,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::StalePriceDate));
    result
}

fn witness_expiry_32_days_old_with_fresh_price_is_outside_lookback() -> (out: Classification)
    ensures
        out == Classification::NotAssessed(NotAssessedReason::OutsideLookback),
{
    let result = wcontainers08::classify(
        PreviewEvidence {
            kind: PreviewKind::PreviewNamespace,
            state: Some(PreviewState::Expired),
            expired_at_ms: Some(8i64 * 86_400_000i64 + 1_000i64),
            evaluated_ms: 40i64 * 86_400_000i64 + 1_000i64,
            monthly_cost: Some(4_500),
            price_observed_at_ms: Some(32i64 * 86_400_000i64 + 1_000i64),
            protected: Some(false),
        },
        7 * 86_400_000,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::OutsideLookback));
    result
}

fn witness_invalid_price_date_not_assessed() -> (out: Classification)
    ensures
        out == Classification::NotAssessed(NotAssessedReason::InvalidPriceDate),
{
    let result = wcontainers08::classify(
        PreviewEvidence {
            kind: PreviewKind::PreviewNamespace,
            state: Some(PreviewState::Expired),
            expired_at_ms: Some(1_000),
            evaluated_ms: 1_000i64 + 8i64 * 86_400_000i64,
            monthly_cost: Some(4_500),
            price_observed_at_ms: Some(-1),
            protected: Some(false),
        },
        7 * 86_400_000,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidPriceDate));
    result
}

fn witness_negative_timestamp_invalid() -> (out: Classification)
    ensures
        out == Classification::NotAssessed(NotAssessedReason::InvalidTimestamp),
{
    let result = wcontainers08::classify(
        PreviewEvidence {
            kind: PreviewKind::PreviewNamespace,
            state: Some(PreviewState::Expired),
            expired_at_ms: Some(-1),
            evaluated_ms: 1_000i64 + 8i64 * 86_400_000i64,
            monthly_cost: Some(4_500),
            price_observed_at_ms: Some(1_000),
            protected: Some(false),
        },
        7 * 86_400_000,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidTimestamp));
    result
}

fn witness_expiry_at_lookback_boundary_is_priced() -> (out: Classification)
    ensures
        out == (Classification::Priced { monthly_savings: 4_500 }),
{
    let result = wcontainers08::classify(
        PreviewEvidence {
            kind: PreviewKind::PreviewNamespace,
            state: Some(PreviewState::Expired),
            expired_at_ms: Some(1_000),
            evaluated_ms: 1_000i64 + 30i64 * 86_400_000i64,
            monthly_cost: Some(4_500),
            price_observed_at_ms: Some(1_000),
            protected: Some(false),
        },
        7 * 86_400_000,
    );
    assert(result == (Classification::Priced { monthly_savings: 4_500 }));
    result
}

fn witness_expiry_outside_lookback_not_assessed() -> (out: Classification)
    ensures
        out == Classification::NotAssessed(NotAssessedReason::OutsideLookback),
{
    let result = wcontainers08::classify(
        PreviewEvidence {
            kind: PreviewKind::PreviewNamespace,
            state: Some(PreviewState::Expired),
            expired_at_ms: Some(1_000),
            evaluated_ms: 1_000i64 + 30i64 * 86_400_000i64 + 1i64,
            monthly_cost: Some(4_500),
            price_observed_at_ms: Some(1_000),
            protected: Some(false),
        },
        7 * 86_400_000,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::OutsideLookback));
    result
}

fn witness_negative_threshold_future_expiry_not_assessed() -> (out: Classification)
    ensures
        out == Classification::NotAssessed(NotAssessedReason::InvalidThreshold),
{
    let result = wcontainers08::classify(
        PreviewEvidence {
            kind: PreviewKind::PreviewNamespace,
            state: Some(PreviewState::Expired),
            expired_at_ms: Some(2),
            evaluated_ms: 1,
            monthly_cost: Some(4_500),
            price_observed_at_ms: Some(1_000),
            protected: Some(false),
        },
        -1,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidThreshold));
    result
}

fn witness_negative_threshold_expired_not_assessed() -> (out: Classification)
    ensures
        out == Classification::NotAssessed(NotAssessedReason::InvalidThreshold),
{
    let result = wcontainers08::classify(
        PreviewEvidence {
            kind: PreviewKind::PreviewNamespace,
            state: Some(PreviewState::Expired),
            expired_at_ms: Some(1_000),
            evaluated_ms: 1_000i64 + 8i64 * 86_400_000i64,
            monthly_cost: Some(4_500),
            price_observed_at_ms: Some(1_000),
            protected: Some(false),
        },
        -1,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidThreshold));
    result
}

fn main() {
}

}
