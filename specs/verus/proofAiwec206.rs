#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wec206.rs"]
mod wec206;

use vstd::prelude::*;
use wec206::*;

verus! {

pub fn lt_evidence(total_versions: i128, age_days: Option<i128>) -> (result: Wec206Evidence)
    ensures
        result == (Wec206Evidence::LaunchTemplate {
            total_versions: total_versions,
            version_in_use_age_days: age_days,
            protected: false,
        }),
{
    Wec206Evidence::LaunchTemplate {
        total_versions,
        version_in_use_age_days: age_days,
        protected: false,
    }
}

pub fn is_evidence(peak_milli: i128, windows: Option<i128>) -> (result: Wec206Evidence)
    ensures
        result == (Wec206Evidence::InstanceStorage {
            peak_utilization_milli: peak_milli,
            proven_windows: windows,
            protected: false,
        }),
{
    Wec206Evidence::InstanceStorage {
        peak_utilization_milli: peak_milli,
        proven_windows: windows,
        protected: false,
    }
}

pub fn fixture_rates() -> (result: Wec206Rates)
    ensures
        result == (Wec206Rates {
            stale_version_monthly_micros: Some(500),
            underused_storage_monthly_micros: Some(1200),
        }),
{
    Wec206Rates {
        stale_version_monthly_micros: Some(500),
        underused_storage_monthly_micros: Some(1200),
    }
}

pub fn no_lt_rate() -> (result: Wec206Rates)
    ensures
        result == (Wec206Rates {
            stale_version_monthly_micros: None,
            underused_storage_monthly_micros: Some(1200),
        }),
{
    Wec206Rates { stale_version_monthly_micros: None, underused_storage_monthly_micros: Some(1200) }
}

pub fn no_rates() -> (result: Wec206Rates)
    ensures
        result == (Wec206Rates {
            stale_version_monthly_micros: None,
            underused_storage_monthly_micros: None,
        }),
{
    Wec206Rates { stale_version_monthly_micros: None, underused_storage_monthly_micros: None }
}

/// The arithmetic classifier accepts a synthetic rate for policy arithmetic;
/// the production intake strips it and retains explicit MissingRate.
fn witness_production_intake_never_claims_hygiene_savings() {
    let lt_result = classify_intake(Wec206Check::StaleLaunchTemplate, lt_evidence(2, Some(200)));
    assert(lt_result == Wec206Classification::Unpriced {
        reason: Wec206NotAssessedReason::MissingRate,
    });
    let storage_result = classify_intake(
        Wec206Check::UnderusedInstanceStorage,
        is_evidence(50, Some(6)),
    );
    assert(storage_result == Wec206Classification::Unpriced {
        reason: Wec206NotAssessedReason::MissingRate,
    });
}

/// The proven production entry point is independent of a quote: even if a
/// separately resolved exact EC2 offer exists, it cannot establish avoidable
/// quantity for either hygiene finding, so no priced amount can be published.
fn witness_quote_independent_production_unpriced() {
    let lt_result = classify_intake(Wec206Check::StaleLaunchTemplate, lt_evidence(2, Some(200)));
    assert(lt_result == Wec206Classification::Unpriced {
        reason: Wec206NotAssessedReason::MissingRate,
    });
    assert(!priced_amount_is_some(lt_result));
    let storage_result = classify_intake(
        Wec206Check::UnderusedInstanceStorage,
        is_evidence(50, Some(6)),
    );
    assert(storage_result == Wec206Classification::Unpriced {
        reason: Wec206NotAssessedReason::MissingRate,
    });
    assert(!priced_amount_is_some(storage_result));
}

/// Deployed arithmetic example used only as an isolated arithmetic witness,
/// not an avoided-spend estimate for this hygiene check.
/// The synthetic arithmetic path can calculate a nonzero amount, but the
/// public intake deliberately has no quote dependency and never consumes it.
/// Production intake remains MissingRate for every evidence shape. This
/// universal witness prevents a future scalar-rate argument from entering
/// the production function.
fn witness_public_intake_is_independent_of_synthetic_rates() {
    let lt_result = classify_intake(Wec206Check::StaleLaunchTemplate, lt_evidence(2, Some(200)));
    assert(lt_result == Wec206Classification::Unpriced {
        reason: Wec206NotAssessedReason::MissingRate,
    });
    assert(!priced_amount_is_some(lt_result));
    let storage_result = classify_intake(
        Wec206Check::UnderusedInstanceStorage,
        is_evidence(50, Some(6)),
    );
    assert(storage_result == Wec206Classification::Unpriced {
        reason: Wec206NotAssessedReason::MissingRate,
    });
    assert(!priced_amount_is_some(storage_result));
}

fn witness_arithmetic_example_is_not_production_quote() {
    let arithmetic = classify(
        Wec206Check::StaleLaunchTemplate,
        lt_evidence(2, Some(200)),
        fixture_rates(),
    );
    assert(arithmetic == Wec206Classification::Priced { monthly_micros: 500 });
    let intake = classify_intake(Wec206Check::StaleLaunchTemplate, lt_evidence(2, Some(200)));
    assert(intake == Wec206Classification::Unpriced {
        reason: Wec206NotAssessedReason::MissingRate,
    });
}

fn witness_stale_lt_priced() {
    let result = classify(
        Wec206Check::StaleLaunchTemplate,
        lt_evidence(2, Some(200)),
        fixture_rates(),
    );
    assert(result == Wec206Classification::Priced { monthly_micros: 500 });
}

/// Isolated classifier arithmetic example only; the production intake is
/// deliberately unpriced because the signal does not prove a billable saving.
fn witness_underused_is_priced() {
    let result = classify(
        Wec206Check::UnderusedInstanceStorage,
        is_evidence(50, Some(6)),
        fixture_rates(),
    );
    assert(result == Wec206Classification::Priced { monthly_micros: 1200 });
}

/// Removing a required rate keeps the flagged item Unpriced with
/// MissingRate — never a savings claim at a placeholder amount.
fn witness_missing_rate_unpriced() {
    let result = classify(
        Wec206Check::StaleLaunchTemplate,
        lt_evidence(2, Some(200)),
        no_lt_rate(),
    );
    assert(result == Wec206Classification::Unpriced {
        reason: Wec206NotAssessedReason::MissingRate,
    });
}

/// Missing the version-in-use age (a required field removed) is
/// NotAssessed with MissingSignal — no amount, and never recast as zero.
fn witness_missing_signal_not_assessed() {
    let result = classify(Wec206Check::StaleLaunchTemplate, lt_evidence(2, None), fixture_rates());
    assert(result == Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal));
}

/// Active counterexample: launch-template evidence run through the storage
/// check (and vice versa) is NotEligible, so no savings is fabricated for
/// the wrong check.
fn witness_wrong_evidence_not_eligible() {
    let lt_as_storage = classify(
        Wec206Check::UnderusedInstanceStorage,
        lt_evidence(2, Some(200)),
        fixture_rates(),
    );
    assert(lt_as_storage == Wec206Classification::NotEligible);
    let storage_as_lt = classify(
        Wec206Check::StaleLaunchTemplate,
        is_evidence(50, Some(6)),
        fixture_rates(),
    );
    assert(storage_as_lt == Wec206Classification::NotEligible);
}

/// Boundary exactness on concrete values: the age exactly at the threshold
/// does not flag; one day past does. Same either-side behavior for the
/// peak and window count.
fn witness_threshold_boundary() {
    let lt_at_result = classify(
        Wec206Check::StaleLaunchTemplate,
        lt_evidence(2, Some(180)),
        fixture_rates(),
    );
    assert(lt_at_result == Wec206Classification::NotAssessed(
        Wec206NotAssessedReason::MissingSignal,
    ));
    let lt_past_result = classify(
        Wec206Check::StaleLaunchTemplate,
        lt_evidence(2, Some(181)),
        fixture_rates(),
    );
    assert(lt_past_result == Wec206Classification::Priced { monthly_micros: 500 });
    let storage_at_result = classify(
        Wec206Check::UnderusedInstanceStorage,
        is_evidence(200, Some(6)),
        fixture_rates(),
    );
    assert(storage_at_result == Wec206Classification::NotAssessed(
        Wec206NotAssessedReason::MissingSignal,
    ));
    let storage_past_result = classify(
        Wec206Check::UnderusedInstanceStorage,
        is_evidence(199, Some(6)),
        fixture_rates(),
    );
    assert(storage_past_result == Wec206Classification::Priced { monthly_micros: 1200 });
}

/// Protection blocks recommendations despite qualifying quantities.
fn witness_protected_subject_not_flagged() {
    let lt = classify(
        Wec206Check::StaleLaunchTemplate,
        Wec206Evidence::LaunchTemplate {
            total_versions: 2,
            version_in_use_age_days: Some(200),
            protected: true,
        },
        fixture_rates(),
    );
    assert(lt == Wec206Classification::NotAssessed(Wec206NotAssessedReason::Protected));
    let storage = classify(
        Wec206Check::UnderusedInstanceStorage,
        Wec206Evidence::InstanceStorage {
            peak_utilization_milli: 50,
            proven_windows: Some(6),
            protected: true,
        },
        fixture_rates(),
    );
    assert(storage == Wec206Classification::NotAssessed(Wec206NotAssessedReason::Protected));
}

/// Negative proven quantities are InvalidQuantity, never priced.
fn witness_negative_quantity_invalid() {
    let lt = classify(
        Wec206Check::StaleLaunchTemplate,
        lt_evidence(-2i128, Some(200)),
        fixture_rates(),
    );
    assert(lt == Wec206Classification::NotAssessed(Wec206NotAssessedReason::InvalidQuantity));
    let storage = classify(
        Wec206Check::UnderusedInstanceStorage,
        is_evidence(-1i128, Some(6)),
        fixture_rates(),
    );
    assert(storage == Wec206Classification::NotAssessed(Wec206NotAssessedReason::InvalidQuantity));
}

/// Core either-side invariant, proven symbolically for every
/// classification: a Priced result is strictly positive, an Unpriced
/// result carries only an explicit reason (no amount), and NotEligible
/// never prices.
fn witness_boundary_holds_symbolic() {
    assert(forall|check: Wec206Check, evidence: Wec206Evidence, rates: Wec206Rates|
        boundary_holds(check, evidence, rates));
}

/// A priced amount exists only for a strictly positive Priced classification;
/// zero, negative and every other outcome leave the amount unset so the
/// shared CSV projection emits the explicit unknown coverage.
fn witness_priced_amount_only_for_priced() {
    assert(priced_amount_is_some(Wec206Classification::Priced { monthly_micros: 500i128 }));
    assert(!priced_amount_is_some(Wec206Classification::Priced { monthly_micros: 0i128 }));
    assert(!priced_amount_is_some(Wec206Classification::Priced { monthly_micros: -1i128 }));
    assert(!priced_amount_is_some(
        Wec206Classification::Unpriced { reason: Wec206NotAssessedReason::MissingRate },
    ));
    assert(!priced_amount_is_some(
        Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal),
    ));
    assert(!priced_amount_is_some(Wec206Classification::NotEligible));
}

fn main() {
}

} // verus!
