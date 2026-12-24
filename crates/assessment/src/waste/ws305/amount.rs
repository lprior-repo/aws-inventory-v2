//! Shared, deterministic amount classification for ws305.
//!
//! The native intake and the Verus witnesses use these exact functions.  The
//! core classifier supplies eligibility and evidence validation with a unit-rate
//! probe; lookback is evaluated separately so a zero probe quantity cannot
//! masquerade as a short observation window.  The componentized monthly charge
//! then goes through the same threshold and checked cents-to-micros transform
//! in both configurations.

use super::{
    BucketEvidence, CheckId, Classification, NotAssessedReason, RateTable, classify, policy_for,
    threshold_classification,
};
#[cfg(inventory_verus)]
use super::{classify_spec, policy_for_spec, threshold_classification_spec};
#[cfg(inventory_verus)]
use vstd::prelude::*;

/// A priced classification cannot be represented as a positive USD micros
/// amount.  Intake maps this to its existing fail-closed error.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PricedAmountError {
    InvalidPricedAmount,
}

#[cfg(inventory_verus)]
verus! {

/// Unit rates used only to obtain the core classifier's eligibility and
/// evidence-validation decision.  They never become a billing amount.
pub open spec fn probe_rates_spec(check: CheckId) -> RateTable {
    match check {
        CheckId::SmallObjectTransitionOverhead => RateTable {
            transition_overhead_per_gib_month: Some(1),
            destination_per_gib_month: None,
        },
        CheckId::UnusedReplicationDestination => RateTable {
            transition_overhead_per_gib_month: None,
            destination_per_gib_month: Some(1),
        },
    }
}

/// Whether the observation window has elapsed, independently of any charge.
pub open spec fn lookback_elapsed_spec(
    check: CheckId,
    ev: BucketEvidence,
    lookback_days: i128,
) -> bool {
    match check {
        CheckId::SmallObjectTransitionOverhead => match ev.oldest_small_object_age_days {
            Some(age) => age >= lookback_days,
            None => false,
        },
        CheckId::UnusedReplicationDestination => match ev.days_unused {
            Some(days) => days >= lookback_days,
            None => false,
        },
    }
}

/// Apply the single threshold rule to the exact monthly charge, preserving
/// every non-priced probe outcome and the independent lookback result.
pub open spec fn reclassify_probe_spec(
    probe: Classification,
    monthly_cents: int,
    threshold: int,
    lookback_elapsed: bool,
) -> Classification {
    match probe {
        Classification::NotEligible => probe,
        Classification::NotAssessed(reason) =>
            if reason == NotAssessedReason::ArithmeticOverflow {
                threshold_classification_spec(monthly_cents, threshold)
            } else {
                probe
            },
        Classification::BelowThreshold { .. } =>
            if lookback_elapsed {
                threshold_classification_spec(monthly_cents, threshold)
            } else {
                probe
            },
        Classification::Priced { .. } =>
            threshold_classification_spec(monthly_cents, threshold),
    }
}

/// Mathematical model of the deployed componentized-amount path.
pub open spec fn exact_classification_spec(
    check: CheckId,
    ev: BucketEvidence,
    monthly_cents: int,
) -> Classification {
    let rates = probe_rates_spec(check);
    let policy = policy_for_spec(check);
    let lookback_elapsed = lookback_elapsed_spec(check, ev, policy.lookback_days);
    reclassify_probe_spec(
        classify_spec(check, ev, rates, policy),
        monthly_cents,
        policy.threshold_cents as int,
        lookback_elapsed,
    )
}

/// Exact checked conversion from monthly cents to positive USD micros.
pub open spec fn priced_amount_micros_spec(
    classification: Classification,
) -> Result<Option<u64>, PricedAmountError> {
    match classification {
        Classification::Priced { monthly_cents } => {
            let amount = (monthly_cents as int) * 10000;
            if amount > 0 && amount <= u64::MAX as int {
                Ok(Some(amount as u64))
            } else {
                Err(PricedAmountError::InvalidPricedAmount)
            }
        }
        _ => Ok(None),
    }
}

} // verus!

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == probe_rates_spec(check)))]
fn probe_rates(check: CheckId) -> RateTable {
    let result = match check {
        CheckId::SmallObjectTransitionOverhead => RateTable {
            transition_overhead_per_gib_month: Some(1),
            destination_per_gib_month: None,
        },
        CheckId::UnusedReplicationDestination => RateTable {
            transition_overhead_per_gib_month: None,
            destination_per_gib_month: Some(1),
        },
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == probe_rates_spec(check)) by {
            reveal(probe_rates_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == lookback_elapsed_spec(check, ev, lookback_days)
))]
fn lookback_elapsed(check: CheckId, ev: BucketEvidence, lookback_days: i128) -> bool {
    let result = match check {
        CheckId::SmallObjectTransitionOverhead => match ev.oldest_small_object_age_days {
            Some(age) => age >= lookback_days,
            None => false,
        },
        CheckId::UnusedReplicationDestination => match ev.days_unused {
            Some(days) => days >= lookback_days,
            None => false,
        },
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == lookback_elapsed_spec(check, ev, lookback_days)) by {
            reveal(lookback_elapsed_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == reclassify_probe_spec(
        probe,
        monthly_cents as int,
        threshold as int,
        lookback_elapsed,
    )
))]
fn reclassify_probe(
    probe: Classification,
    monthly_cents: i128,
    threshold: i128,
    lookback_elapsed: bool,
) -> Classification {
    match probe {
        Classification::NotEligible => {
            #[cfg(inventory_verus)]
            proof! {
                assert(reclassify_probe_spec(
                    probe,
                    monthly_cents as int,
                    threshold as int,
                    lookback_elapsed,
                ) == probe) by {
                    reveal(reclassify_probe_spec);
                }
            }
            probe
        }
        Classification::NotAssessed(reason) => match reason {
            NotAssessedReason::ArithmeticOverflow => {
                let result = threshold_classification(monthly_cents, threshold);
                #[cfg(inventory_verus)]
                proof! {
                    assert(result == threshold_classification_spec(monthly_cents as int, threshold as int));
                    assert(result == reclassify_probe_spec(
                        probe,
                        monthly_cents as int,
                        threshold as int,
                        lookback_elapsed,
                    )) by {
                        reveal(reclassify_probe_spec);
                    }
                }
                result
            }
            _ => {
                #[cfg(inventory_verus)]
                proof! {
                    assert(reason != NotAssessedReason::ArithmeticOverflow);
                    reveal(reclassify_probe_spec);
                    assert(reclassify_probe_spec(
                        probe,
                        monthly_cents as int,
                        threshold as int,
                        lookback_elapsed,
                    ) == probe);
                }
                probe
            }
        },
        Classification::BelowThreshold { .. } => match lookback_elapsed {
            true => {
                let result = threshold_classification(monthly_cents, threshold);
                #[cfg(inventory_verus)]
                proof! {
                    reveal(reclassify_probe_spec);
                    reveal(threshold_classification_spec);
                    assert(result == reclassify_probe_spec(
                        probe,
                        monthly_cents as int,
                        threshold as int,
                        lookback_elapsed,
                    ));
                }
                result
            }
            false => {
                #[cfg(inventory_verus)]
                proof! {
                    assert(!lookback_elapsed);
                    reveal(reclassify_probe_spec);
                    assert(reclassify_probe_spec(
                        probe,
                        monthly_cents as int,
                        threshold as int,
                        lookback_elapsed,
                    ) == probe);
                }
                probe
            }
        },
        Classification::Priced { .. } => {
            let result = threshold_classification(monthly_cents, threshold);
            #[cfg(inventory_verus)]
            proof! {
                    assert(result == threshold_classification_spec(monthly_cents as int, threshold as int));
                    assert(result == reclassify_probe_spec(
                        probe,
                        monthly_cents as int,
                        threshold as int,
                        lookback_elapsed,
                    )) by {
                        reveal(reclassify_probe_spec);
                    }
            }
            result
        }
    }
}

/// Classify offline-ingested S3 measurements using the exact componentized
/// monthly charge.  This is the shared executable used by native intake and
/// the ID-specific Verus witnesses.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == exact_classification_spec(check, evidence, monthly_cents as int)
))]
pub fn exact_classification(
    check: CheckId,
    evidence: BucketEvidence,
    monthly_cents: i128,
) -> Classification {
    let rates = probe_rates(check);
    let probe = classify(check, evidence, rates);
    let policy = *policy_for(check);
    let window_elapsed = lookback_elapsed(check, evidence, policy.lookback_days);
    let result = reclassify_probe(probe, monthly_cents, policy.threshold_cents, window_elapsed);
    #[cfg(inventory_verus)]
    proof! {
        assert(rates == probe_rates_spec(check));
        assert(policy == policy_for_spec(check));
        assert(probe == classify_spec(check, evidence, rates, policy_for_spec(check)));
        assert(window_elapsed == lookback_elapsed_spec(check, evidence, policy.lookback_days));
        assert(result == reclassify_probe_spec(
            probe,
            monthly_cents as int,
            policy.threshold_cents as int,
            window_elapsed,
        ));
        assert(result == exact_classification_spec(check, evidence, monthly_cents as int)) by {
            reveal(exact_classification_spec);
            reveal(lookback_elapsed_spec);
        }
    }
    result
}

/// Convert only a positive, representable priced classification to USD micros.
/// All other classifications produce `Ok(None)`, never a savings claim.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == priced_amount_micros_spec(classification)
))]
pub fn priced_amount_micros_from_classification(
    classification: Classification,
) -> Result<Option<u64>, PricedAmountError> {
    match classification {
        Classification::Priced { monthly_cents } => {
            let amount = match monthly_cents.checked_mul(10_000) {
                Some(amount) => amount,
                None => {
                    #[cfg(inventory_verus)]
                    proof! {
                        assert((monthly_cents as int) * 10000 < i128::MIN as int
                            || (monthly_cents as int) * 10000 > i128::MAX as int);
                        assert((monthly_cents as int) * 10000 <= 0
                            || (monthly_cents as int) * 10000 > u64::MAX as int);
                        assert(Err(PricedAmountError::InvalidPricedAmount)
                            == priced_amount_micros_spec(Classification::Priced { monthly_cents })) by {
                            reveal(priced_amount_micros_spec);
                        }
                    }
                    return Err(PricedAmountError::InvalidPricedAmount);
                }
            };
            #[cfg(inventory_verus)]
            proof! {
                assert((monthly_cents as int) * 10000 == amount as int);
                assert((monthly_cents as int) * 10000 >= i128::MIN as int);
                assert((monthly_cents as int) * 10000 <= i128::MAX as int);
            }
            if amount <= 0 || u64::try_from(amount).is_err() {
                #[cfg(inventory_verus)]
                proof! {
                    assert((monthly_cents as int) * 10000 == amount as int);
                    if amount <= 0 {
                        assert((monthly_cents as int) * 10000 <= 0);
                    } else {
                        assert((monthly_cents as int) * 10000 > u64::MAX as int);
                    }
                    assert(Err(PricedAmountError::InvalidPricedAmount)
                        == priced_amount_micros_spec(Classification::Priced { monthly_cents })) by {
                        reveal(priced_amount_micros_spec);
                    }
                }
                return Err(PricedAmountError::InvalidPricedAmount);
            }
            let micros =
                u64::try_from(amount).map_err(|_| PricedAmountError::InvalidPricedAmount)?;
            #[cfg(inventory_verus)]
            proof! {
                assert(micros as int == amount as int);
                assert((monthly_cents as int) * 10000 == micros as int);
                assert(micros as int > 0);
                assert(micros as int <= u64::MAX as int);
                assert(Ok(Some(micros)) == priced_amount_micros_spec(Classification::Priced { monthly_cents })) by {
                    reveal(priced_amount_micros_spec);
                }
            }
            Ok(Some(micros))
        }
        Classification::BelowThreshold { .. }
        | Classification::NotAssessed(_)
        | Classification::NotEligible => {
            #[cfg(inventory_verus)]
            proof! {
                assert(Ok(None) == priced_amount_micros_spec(classification)) by {
                    reveal(priced_amount_micros_spec);
                }
            }
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        PricedAmountError, exact_classification, priced_amount_micros_from_classification,
    };
    use crate::waste::ws305::{
        AccessLogCoverage, BucketEvidence, CheckId, Classification, NotAssessedReason,
        ObjectBillingEvidence, ObservedGib, ReplicationConfig, ReplicationScope, TransitionRule,
    };

    fn transition_evidence() -> BucketEvidence {
        BucketEvidence {
            transition_rule: TransitionRule::Observed,
            small_object_gib: ObservedGib::Present(100),
            oldest_small_object_age_days: Some(45),
            replication: ReplicationConfig::NotConfigured,
            replication_scope: None,
            cleanup_protected: false,
            retention_active: false,
            destination_gib: ObservedGib::Missing,
            days_unused: None,
            object_billing: ObjectBillingEvidence {
                minimum_billable_size_bytes: Some(131_072),
                access_log_coverage: AccessLogCoverage::Complete,
                small_object_count: Some(1_000),
                small_object_bytes: Some(1_000 * 32_768),
                consumer_count: Some(0),
                reads_90d: Some(0),
            },
        }
    }

    fn replication_evidence() -> BucketEvidence {
        BucketEvidence {
            transition_rule: TransitionRule::NotObserved,
            small_object_gib: ObservedGib::Missing,
            oldest_small_object_age_days: None,
            replication: ReplicationConfig::Configured,
            replication_scope: Some(ReplicationScope::ReplicationOnly),
            cleanup_protected: false,
            retention_active: false,
            destination_gib: ObservedGib::Present(50),
            days_unused: Some(120),
            object_billing: ObjectBillingEvidence {
                minimum_billable_size_bytes: Some(131_072),
                access_log_coverage: AccessLogCoverage::Complete,
                small_object_count: Some(1_000),
                small_object_bytes: Some(1_000 * 32_768),
                consumer_count: Some(0),
                reads_90d: Some(0),
            },
        }
    }

    #[test]
    fn each_id_prices_its_own_componentized_amount() {
        let transition = exact_classification(
            CheckId::SmallObjectTransitionOverhead,
            transition_evidence(),
            300,
        );
        assert_eq!(transition, Classification::Priced { monthly_cents: 300 });
        assert_eq!(
            priced_amount_micros_from_classification(transition),
            Ok(Some(3_000_000))
        );

        let replication = exact_classification(
            CheckId::UnusedReplicationDestination,
            replication_evidence(),
            250,
        );
        assert_eq!(replication, Classification::Priced { monthly_cents: 250 });
        assert_eq!(
            priced_amount_micros_from_classification(replication),
            Ok(Some(2_500_000))
        );
    }

    #[test]
    fn zero_quantity_is_not_a_lookback_result() {
        let mut elapsed = transition_evidence();
        elapsed.small_object_gib = ObservedGib::Present(0);
        let priced = exact_classification(CheckId::SmallObjectTransitionOverhead, elapsed, 300);
        assert_eq!(priced, Classification::Priced { monthly_cents: 300 });
        assert_eq!(
            priced_amount_micros_from_classification(priced),
            Ok(Some(3_000_000))
        );

        let mut recent = transition_evidence();
        recent.small_object_gib = ObservedGib::Present(0);
        recent.oldest_small_object_age_days = Some(10);
        let below = exact_classification(CheckId::SmallObjectTransitionOverhead, recent, 300);
        assert_eq!(below, Classification::BelowThreshold { delta_cents: 0 });
        assert_eq!(priced_amount_micros_from_classification(below), Ok(None));
    }

    #[test]
    fn missing_evidence_and_scope_are_unpriced() {
        let mut missing_quantity = transition_evidence();
        missing_quantity.small_object_gib = ObservedGib::Missing;
        let unknown = exact_classification(
            CheckId::SmallObjectTransitionOverhead,
            missing_quantity,
            300,
        );
        assert_eq!(
            unknown,
            Classification::NotAssessed(NotAssessedReason::MissingSmallObjectGib)
        );
        assert_eq!(priced_amount_micros_from_classification(unknown), Ok(None));

        let mut missing_scope = replication_evidence();
        missing_scope.replication_scope = None;
        let unknown =
            exact_classification(CheckId::UnusedReplicationDestination, missing_scope, 250);
        assert_eq!(
            unknown,
            Classification::NotAssessed(NotAssessedReason::MissingReplicationScope)
        );
        assert_eq!(priced_amount_micros_from_classification(unknown), Ok(None));
    }

    #[test]
    fn invalid_priced_amounts_are_rejected() {
        for monthly_cents in [0, -1, i128::MAX] {
            assert_eq!(
                priced_amount_micros_from_classification(Classification::Priced { monthly_cents }),
                Err(PricedAmountError::InvalidPricedAmount)
            );
        }
    }

    #[test]
    fn one_cent_converts_to_ten_thousand_micros() {
        assert_eq!(
            priced_amount_micros_from_classification(Classification::Priced { monthly_cents: 1 }),
            Ok(Some(10_000))
        );
    }

    #[test]
    fn checked_amount_above_u64_range_is_rejected() {
        let monthly_cents = 1_844_674_407_370_956_i128;
        let amount = monthly_cents.checked_mul(10_000);
        assert_eq!(amount, Some(18_446_744_073_709_560_000));
        assert!(amount.is_some_and(|amount| amount > i128::from(u64::MAX)));
        assert_eq!(
            priced_amount_micros_from_classification(Classification::Priced { monthly_cents }),
            Err(PricedAmountError::InvalidPricedAmount)
        );
    }

    #[test]
    fn lookback_and_missing_intervals_do_not_publish_savings() {
        let mut recent = transition_evidence();
        recent.oldest_small_object_age_days = Some(10);
        let below = exact_classification(CheckId::SmallObjectTransitionOverhead, recent, 300);
        assert_eq!(below, Classification::BelowThreshold { delta_cents: 0 });
        assert_eq!(priced_amount_micros_from_classification(below), Ok(None));

        let mut recent_replication = replication_evidence();
        recent_replication.days_unused = Some(10);
        let below = exact_classification(
            CheckId::UnusedReplicationDestination,
            recent_replication,
            250,
        );
        assert_eq!(below, Classification::BelowThreshold { delta_cents: 0 });
        assert_eq!(priced_amount_micros_from_classification(below), Ok(None));

        let mut missing_age = transition_evidence();
        missing_age.oldest_small_object_age_days = None;
        let unknown =
            exact_classification(CheckId::SmallObjectTransitionOverhead, missing_age, 300);
        assert_eq!(
            unknown,
            Classification::NotAssessed(NotAssessedReason::MissingSmallObjectAge)
        );
        assert_eq!(priced_amount_micros_from_classification(unknown), Ok(None));

        let mut missing_days = replication_evidence();
        missing_days.days_unused = None;
        let unknown =
            exact_classification(CheckId::UnusedReplicationDestination, missing_days, 250);
        assert_eq!(
            unknown,
            Classification::NotAssessed(NotAssessedReason::MissingUnusedDays)
        );
        assert_eq!(priced_amount_micros_from_classification(unknown), Ok(None));
    }
}
