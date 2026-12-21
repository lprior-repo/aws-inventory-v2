#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wcontainers08.rs"]
mod wcontainers08;

use vstd::prelude::*;
use wcontainers08::*;

verus! {

/// A deployed expired preview with a proven cost is priced by the shared
/// executable, with exactly that cost and no inferred billing amount.
// The policy classifier is private to the shared module; public pricing is
// established only at the consumer boundary, which requires a resolved quote.
fn witness_expired_priced() -> (out: Classification)
    ensures
        out == (Classification::Priced { monthly_savings: 4_500 }),
{
    classify(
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
    )
}

/// Removing the proven cost produces the explicit unpriced outcome.
fn witness_expired_unpriced() -> (out: Classification)
    ensures
        out == Classification::ExpiredUnpriced,
{
    classify(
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
    )
}

/// Proven protection blocks cleanup guidance even with a proven cost.
fn witness_protected_excluded() -> (out: Classification)
    ensures
        out == Classification::Excluded,
{
    classify(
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
    )
}

/// Unknown protection is not assessed and cannot become a savings claim.
fn witness_unknown_protection_not_assessed() -> (out: Classification)
    ensures
        out == Classification::NotAssessed(NotAssessedReason::MissingProtection),
{
    classify(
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
    )
}

/// Missing protection also gates an input inside the grace period.
fn witness_unknown_protection_below_threshold_not_assessed() -> (out: Classification)
    ensures
        out == Classification::NotAssessed(NotAssessedReason::MissingProtection),
{
    classify(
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
    )
}

/// Removing the expiry observation interval makes the ID unknown.
fn witness_missing_expiry_not_assessed() -> (out: Classification)
    ensures
        out == Classification::NotAssessed(NotAssessedReason::MissingExpiry),
{
    classify(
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
    )
}

/// Removing the required lifecycle field makes the ID unknown.
fn witness_missing_state_not_assessed() -> (out: Classification)
    ensures
        out == Classification::NotAssessed(NotAssessedReason::MissingState),
{
    classify(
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
    )
}

/// An active environment is an adverse counterexample, not a match.
fn witness_active_not_eligible() -> (out: Classification)
    ensures
        out == Classification::NotEligible,
{
    classify(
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
    )
}

/// Exact threshold equality is inclusive in the deployed executable.
fn witness_threshold_exact() -> (out: Classification)
    ensures
        out == (Classification::Priced { monthly_savings: 4_500 }),
{
    classify(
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
    )
}

/// One millisecond below the threshold remains below it.
fn witness_threshold_below() -> (out: Classification)
    ensures
        out == (Classification::BelowThreshold { expired_ms: 7i128 * 86_400_000i128 - 1 }),
{
    classify(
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
    )
}

/// A negative proven cost is invalid, never negative savings.
fn witness_negative_cost_invalid() -> (out: Classification)
    ensures
        out == Classification::NotAssessed(NotAssessedReason::InvalidCost),
{
    classify(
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
    )
}

fn witness_missing_price_date_not_assessed() -> (out: Classification)
    ensures
        out == Classification::NotAssessed(NotAssessedReason::MissingPriceDate),
{
    classify(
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
    )
}

/// A dated price observed eight days ago is fresh within the 30-day window.
fn witness_fresh_price_date_is_priced() -> (out: Classification)
    ensures
        out == (Classification::Priced { monthly_savings: 4_500 }),
{
    classify(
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
    )
}

/// A stale price is distinguished when expiry itself remains within lookback.
fn witness_stale_price_interval_not_assessed() -> (out: Classification)
    ensures
        out == Classification::NotAssessed(NotAssessedReason::StalePriceDate),
{
    classify(
        PreviewEvidence {
            kind: PreviewKind::PreviewNamespace,
            state: Some(PreviewState::Expired),
            expired_at_ms: Some(20i64 * 86_400_000i64 + 1_000i64),
            evaluated_ms: 40i64 * 86_400_000i64 + 1_000i64,
            monthly_cost: Some(4_500),
            price_observed_at_ms: Some(1_000),
            protected: Some(false),
        },
        7 * 86_400_000,
    )
}

fn witness_invalid_price_date_not_assessed() -> (out: Classification)
    ensures
        out == Classification::NotAssessed(NotAssessedReason::InvalidPriceDate),
{
    classify(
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
    )
}

/// A negative expiry timestamp is invalid and cannot be priced.
fn witness_negative_timestamp_invalid() -> (out: Classification)
    ensures
        out == Classification::NotAssessed(NotAssessedReason::InvalidTimestamp),
{
    classify(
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
    )
}

fn witness_expiry_at_lookback_boundary_is_priced() -> (out: Classification)
    ensures
        out == (Classification::Priced { monthly_savings: 4_500 }),
{
    classify(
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
    )
}

fn witness_expiry_outside_lookback_not_assessed() -> (out: Classification)
    ensures
        out == Classification::NotAssessed(NotAssessedReason::OutsideLookback),
{
    classify(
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
    )
}

/// A negative threshold cannot make a future expiry appear priced.
fn witness_negative_threshold_future_expiry_not_assessed() -> (out: Classification)
    ensures
        out == Classification::NotAssessed(NotAssessedReason::InvalidThreshold),
{
    classify(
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
    )
}

/// A negative threshold is rejected even for an otherwise priced input.
fn witness_negative_threshold_expired_not_assessed() -> (out: Classification)
    ensures
        out == Classification::NotAssessed(NotAssessedReason::InvalidThreshold),
{
    classify(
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
    )
}

fn main() {
}

} // verus!
