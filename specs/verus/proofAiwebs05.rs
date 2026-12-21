#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/webs05.rs"]
mod webs05;

use vstd::prelude::*;
use webs05::*;

verus! {

/// Fully priced stopped-instance evidence at the exact 30-day threshold:
/// 100 GiB at 5,000 micros/GiB-month => 500,000 micros, no rate invention.
pub open spec fn stopped_priced_evidence() -> Evidence {
    Evidence {
        resource_kind: ResourceKind::EbsVolume,
        instance_state: Some(InstanceState::Stopped),
        claim_state: None,
        observation_window_days: Some(90),
        observed_days: Some(30),
        dependency_scope_complete: Some(true),
        protected: false,
        retained: false,
        provisioned_gib: Some(100),
        priced_gib: Some(100),
        volume_api_name: Some(VolumeApiName::Gp3),
        monthly_rate: Some(MonthlyRateEvidence { volume_api_name: VolumeApiName::Gp3, rate_micros: Some(5_000), is_usd: true, is_gib_month: true }),
        price_scope_complete: true,
    }
}

/// Fully priced released-claim evidence at the exact 14-day threshold:
/// 100 GiB at 5,000 micros/GiB-month => 500,000 micros, only for the
/// unclaimed-disk ID.
pub open spec fn unclaimed_priced_evidence() -> Evidence {
    Evidence {
        resource_kind: ResourceKind::EbsVolume,
        instance_state: None,
        claim_state: Some(ClaimState::Released),
        observation_window_days: Some(30),
        observed_days: Some(14),
        dependency_scope_complete: Some(true),
        protected: false,
        retained: false,
        provisioned_gib: Some(100),
        priced_gib: Some(100),
        volume_api_name: Some(VolumeApiName::Gp3),
        monthly_rate: Some(MonthlyRateEvidence { volume_api_name: VolumeApiName::Gp3, rate_micros: Some(5_000), is_usd: true, is_gib_month: true }),
        price_scope_complete: true,
    }
}

/// Fully priced stopped-volume evidence for any supported EBS API name.
pub open spec fn stopped_priced_evidence_for(volume_api_name: VolumeApiName) -> Evidence {
    Evidence {
        volume_api_name: Some(volume_api_name),
        monthly_rate: Some(MonthlyRateEvidence {
            volume_api_name,
            rate_micros: Some(5_000),
            is_usd: true,
            is_gib_month: true,
        }),
        ..stopped_priced_evidence()
    }
}

/// Deployed stopped-instance witness: the stopped ID prices exactly
/// quantity * rate and never another ID.
fn witness_stopped_priced() {
    assert(classify(CheckId::StoppedInstanceRetention, stopped_priced_evidence())
        == Outcome::Match {
        check: CheckId::StoppedInstanceRetention,
        observed_days: 30,
        component: Component::Priced { monthly_micros: 500_000 },
    });
    assert(classify(CheckId::StoppedInstanceRetention, stopped_priced_evidence())
        != Outcome::Match {
        check: CheckId::UnclaimedKubernetesDisk,
        observed_days: 30,
        component: Component::Priced { monthly_micros: 500_000 },
    });
}

/// Deployed unclaimed-disk witness: the released-claim ID prices exactly
/// quantity * rate.
fn witness_unclaimed_priced() {
    assert(classify(CheckId::UnclaimedKubernetesDisk, unclaimed_priced_evidence())
        == Outcome::Match {
        check: CheckId::UnclaimedKubernetesDisk,
        observed_days: 14,
        component: Component::Priced { monthly_micros: 500_000 },
    });
}

/// Every admitted storage class remains priceable when the inventory class
/// and exact capacity meter are the same.
proof fn witness_supported_volume_api_names_price() {
    assert(classify(
        CheckId::StoppedInstanceRetention,
        stopped_priced_evidence_for(VolumeApiName::Gp2),
    ) == Outcome::Match {
        check: CheckId::StoppedInstanceRetention,
        observed_days: 30,
        component: Component::Priced { monthly_micros: 500_000 },
    });
    assert(classify(
        CheckId::StoppedInstanceRetention,
        stopped_priced_evidence_for(VolumeApiName::Gp3),
    ) == Outcome::Match {
        check: CheckId::StoppedInstanceRetention,
        observed_days: 30,
        component: Component::Priced { monthly_micros: 500_000 },
    });
    assert(classify(
        CheckId::StoppedInstanceRetention,
        stopped_priced_evidence_for(VolumeApiName::Io1),
    ) == Outcome::Match {
        check: CheckId::StoppedInstanceRetention,
        observed_days: 30,
        component: Component::Priced { monthly_micros: 500_000 },
    });
    assert(classify(
        CheckId::StoppedInstanceRetention,
        stopped_priced_evidence_for(VolumeApiName::Io2),
    ) == Outcome::Match {
        check: CheckId::StoppedInstanceRetention,
        observed_days: 30,
        component: Component::Priced { monthly_micros: 500_000 },
    });
    assert(classify(
        CheckId::StoppedInstanceRetention,
        stopped_priced_evidence_for(VolumeApiName::St1),
    ) == Outcome::Match {
        check: CheckId::StoppedInstanceRetention,
        observed_days: 30,
        component: Component::Priced { monthly_micros: 500_000 },
    });
    assert(classify(
        CheckId::StoppedInstanceRetention,
        stopped_priced_evidence_for(VolumeApiName::Sc1),
    ) == Outcome::Match {
        check: CheckId::StoppedInstanceRetention,
        observed_days: 30,
        component: Component::Priced { monthly_micros: 500_000 },
    });
    assert(classify(
        CheckId::StoppedInstanceRetention,
        stopped_priced_evidence_for(VolumeApiName::Standard),
    ) == Outcome::Match {
        check: CheckId::StoppedInstanceRetention,
        observed_days: 30,
        component: Component::Priced { monthly_micros: 500_000 },
    });
}

/// ID isolation: the released-claim evidence has no instance state, so the
/// stopped ID is NotAssessed(MissingInstanceState), never a second match.
fn witness_id_isolation() {
    assert(classify(CheckId::StoppedInstanceRetention, unclaimed_priced_evidence())
        == Outcome::NotAssessed(Unknown::MissingInstanceState));
    assert(classify(CheckId::UnclaimedKubernetesDisk, stopped_priced_evidence())
        == Outcome::NotAssessed(Unknown::MissingClaimState));
}

/// Threshold either-side law, symbolic over all observations: a proven
/// match requires observed >= threshold, and one day below is a near-miss
/// for the stopped ID.
fn witness_threshold_either_side_symbolic() {
    assert(forall|observed: int, threshold: int|
        threshold_met(observed, threshold) <==> observed >= threshold);
    assert(threshold_met(30, 30));
    assert(!threshold_met(29, 30));
    assert(threshold_met(14, 14));
    assert(!threshold_met(13, 14));
}

/// Boundary exactness on the stopped rule: exactly 30 matches, 29 is a
/// near-miss exclusion, never a priced match.
fn witness_stopped_threshold_boundary() {
    assert(classify(
        CheckId::StoppedInstanceRetention,
        Evidence { observed_days: Some(29), ..stopped_priced_evidence() },
    ) == Outcome::NoMatch(Exclusion::BelowThreshold));
    assert(classify(
        CheckId::StoppedInstanceRetention,
        Evidence { observed_days: Some(30), ..stopped_priced_evidence() },
    ) == Outcome::Match {
        check: CheckId::StoppedInstanceRetention,
        observed_days: 30,
        component: Component::Priced { monthly_micros: 500_000 },
    });
}

/// Boundary exactness on the unclaimed rule: exactly 14 matches, 13 is a
/// near-miss exclusion.
fn witness_unclaimed_threshold_boundary() {
    assert(classify(
        CheckId::UnclaimedKubernetesDisk,
        Evidence { observed_days: Some(13), ..unclaimed_priced_evidence() },
    ) == Outcome::NoMatch(Exclusion::BelowThreshold));
}

/// Removing the observation window removes the savings claim: the interval
/// gate fails closed to MissingObservationWindow, no stale priced result.
fn witness_removed_window_not_assessed() {
    assert(classify(
        CheckId::StoppedInstanceRetention,
        Evidence { observation_window_days: None, ..stopped_priced_evidence() },
    ) == Outcome::NotAssessed(Unknown::MissingObservationWindow));
}

/// An incomplete dependency join (partial instance or claim inventory) is
/// an unknown outcome, never a priced claim.
fn witness_incomplete_dependency_scope_not_assessed() {
    assert(classify(
        CheckId::StoppedInstanceRetention,
        Evidence { dependency_scope_complete: Some(false), ..stopped_priced_evidence() },
    ) == Outcome::NotAssessed(Unknown::IncompleteDependencyScope));
}

/// Active counterexamples: a running instance blocks the stopped ID, and a
/// bound claim blocks the unclaimed ID, even with complete windows.
fn witness_active_counterexamples() {
    assert(classify(
        CheckId::StoppedInstanceRetention,
        Evidence { instance_state: Some(InstanceState::Running), ..stopped_priced_evidence() },
    ) == Outcome::NoMatch(Exclusion::ActiveCounterexample));
    assert(classify(
        CheckId::UnclaimedKubernetesDisk,
        Evidence { claim_state: Some(ClaimState::Bound), ..unclaimed_priced_evidence() },
    ) == Outcome::NoMatch(Exclusion::ActiveCounterexample));
}

/// Hygiene flags suppress match and guidance entirely.
fn witness_hygiene_flags_suppress_match() {
    assert(classify(
        CheckId::StoppedInstanceRetention,
        Evidence { protected: true, ..stopped_priced_evidence() },
    ) == Outcome::NoMatch(Exclusion::Protected));
    assert(classify(
        CheckId::UnclaimedKubernetesDisk,
        Evidence { retained: true, ..unclaimed_priced_evidence() },
    ) == Outcome::NoMatch(Exclusion::Retained));
}

/// Snapshots are the wrong kind: neither ID matches them.
fn witness_wrong_kind_not_eligible() {
    assert(classify(
        CheckId::StoppedInstanceRetention,
        Evidence { resource_kind: ResourceKind::Snapshot, ..stopped_priced_evidence() },
    ) == Outcome::NoMatch(Exclusion::WrongKind));
    assert(classify(
        CheckId::UnclaimedKubernetesDisk,
        Evidence { resource_kind: ResourceKind::Snapshot, ..unclaimed_priced_evidence() },
    ) == Outcome::NoMatch(Exclusion::WrongKind));
}

/// Every supported EBS volume class can participate in a correctly bound
/// monthly capacity-rate join.
proof fn witness_supported_volume_api_names_price() {
    assert(
        classify(
            CheckId::StoppedInstanceRetention,
            stopped_priced_evidence_for(VolumeApiName::Gp2),
        )
            == Outcome::Match {
                check: CheckId::StoppedInstanceRetention,
                observed_days: 30,
                component: Component::Priced {
                    monthly_micros: 500_000,
                },
            }
    );
    assert(
        classify(
            CheckId::StoppedInstanceRetention,
            stopped_priced_evidence_for(VolumeApiName::Gp3),
        )
            == Outcome::Match {
                check: CheckId::StoppedInstanceRetention,
                observed_days: 30,
                component: Component::Priced {
                    monthly_micros: 500_000,
                },
            }
    );
    assert(
        classify(
            CheckId::StoppedInstanceRetention,
            stopped_priced_evidence_for(VolumeApiName::Io1),
        )
            == Outcome::Match {
                check: CheckId::StoppedInstanceRetention,
                observed_days: 30,
                component: Component::Priced {
                    monthly_micros: 500_000,
                },
            }
    );
    assert(
        classify(
            CheckId::StoppedInstanceRetention,
            stopped_priced_evidence_for(VolumeApiName::Io2),
        )
            == Outcome::Match {
                check: CheckId::StoppedInstanceRetention,
                observed_days: 30,
                component: Component::Priced {
                    monthly_micros: 500_000,
                },
            }
    );
    assert(
        classify(
            CheckId::StoppedInstanceRetention,
            stopped_priced_evidence_for(VolumeApiName::St1),
        )
            == Outcome::Match {
                check: CheckId::StoppedInstanceRetention,
                observed_days: 30,
                component: Component::Priced {
                    monthly_micros: 500_000,
                },
            }
    );
    assert(
        classify(
            CheckId::StoppedInstanceRetention,
            stopped_priced_evidence_for(VolumeApiName::Sc1),
        )
            == Outcome::Match {
                check: CheckId::StoppedInstanceRetention,
                observed_days: 30,
                component: Component::Priced {
                    monthly_micros: 500_000,
                },
            }
    );
    assert(
        classify(
            CheckId::StoppedInstanceRetention,
            stopped_priced_evidence_for(VolumeApiName::Standard),
        )
            == Outcome::Match {
                check: CheckId::StoppedInstanceRetention,
                observed_days: 30,
                component: Component::Priced {
                    monthly_micros: 500_000,
                },
            }
    );
}

/// A priced rate cannot be joined when the inventory omits the volume API
/// name that binds the rate's EBS capacity meter.
proof fn witness_capacity_meter_requires_volume_api_name() {
    assert(classify(
        CheckId::StoppedInstanceRetention,
        Evidence { volume_api_name: None, ..stopped_priced_evidence() },
    ) == Outcome::Match {
        check: CheckId::StoppedInstanceRetention,
        observed_days: 30,
        component: Component::Unpriced(Unpriced::MissingRate),
    });
    assert(classify(
        CheckId::StoppedInstanceRetention,
        Evidence { volume_api_name: Some(VolumeApiName::Gp2), ..stopped_priced_evidence() },
    ) == Outcome::Match {
        check: CheckId::StoppedInstanceRetention,
        observed_days: 30,
        component: Component::Unpriced(Unpriced::MissingRate),
    });
    assert(classify(
        CheckId::StoppedInstanceRetention,
        Evidence { volume_api_name: Some(VolumeApiName::Io2), ..stopped_priced_evidence() },
    ) == Outcome::Match {
        check: CheckId::StoppedInstanceRetention,
        observed_days: 30,
        component: Component::Unpriced(Unpriced::MissingRate),
    });
}

/// A hygiene flag alone with no resolved rates stays a match with an
/// explicit Unpriced reason; it is never a billing claim and never zero.
fn witness_unpriced_explicit() {
    assert(classify(
        CheckId::StoppedInstanceRetention,
        Evidence {
            provisioned_gib: None,
            priced_gib: None,
            monthly_rate: None,
            price_scope_complete: false,
            ..stopped_priced_evidence()
        },
    ) == Outcome::Match {
        check: CheckId::StoppedInstanceRetention,
        observed_days: 30,
        component: Component::Unpriced(Unpriced::MissingQuantity),
    });
    assert(classify(
        CheckId::StoppedInstanceRetention,
        Evidence { monthly_rate: Some(MonthlyRateEvidence { volume_api_name: VolumeApiName::Gp3, rate_micros: None, is_usd: true, is_gib_month: true }), ..stopped_priced_evidence() },
    ) == Outcome::Match {
        check: CheckId::StoppedInstanceRetention,
        observed_days: 30,
        component: Component::Unpriced(Unpriced::MissingRate),
    });
    assert(classify(
        CheckId::StoppedInstanceRetention,
        Evidence { priced_gib: Some(60), ..stopped_priced_evidence() },
    ) == Outcome::Match {
        check: CheckId::StoppedInstanceRetention,
        observed_days: 30,
        component: Component::Unpriced(Unpriced::QuantityMismatch),
    });
}

/// Resolved non-USD evidence cannot produce a USD savings claim; missing
/// evidence remains explicitly unpriced.
proof fn witness_currency_must_be_usd() {
    assert(classify(
        CheckId::StoppedInstanceRetention,
        Evidence { monthly_rate: Some(MonthlyRateEvidence { volume_api_name: VolumeApiName::Gp3, rate_micros: Some(5_000), is_usd: false, is_gib_month: true }), ..stopped_priced_evidence() },
    ) == Outcome::Match {
        check: CheckId::StoppedInstanceRetention,
        observed_days: 30,
        component: Component::Unpriced(Unpriced::UnsupportedCurrency),
    });
    assert(classify(
        CheckId::StoppedInstanceRetention,
        Evidence { monthly_rate: None, ..stopped_priced_evidence() },
    ) == Outcome::Match {
        check: CheckId::StoppedInstanceRetention,
        observed_days: 30,
        component: Component::Unpriced(Unpriced::MissingRate),
    });
}

/// Invalid pricing evidence fails closed for invalid amounts and quantities.
proof fn witness_invalid_pricing_fails_closed() {
    assert(classify(
        CheckId::StoppedInstanceRetention,
        Evidence { monthly_rate: Some(MonthlyRateEvidence { volume_api_name: VolumeApiName::Gp3, rate_micros: Some(-1), is_usd: true, is_gib_month: true }), ..stopped_priced_evidence() },
    ) == Outcome::NotAssessed(Unknown::InvalidRate));
    assert(classify(
        CheckId::StoppedInstanceRetention,
        Evidence { monthly_rate: Some(MonthlyRateEvidence { volume_api_name: VolumeApiName::Gp3, rate_micros: Some(0), is_usd: true, is_gib_month: true }), ..stopped_priced_evidence() },
    ) == Outcome::NotAssessed(Unknown::InvalidRate));
    assert(classify(
        CheckId::StoppedInstanceRetention,
        Evidence { monthly_rate: None, ..stopped_priced_evidence() },
    ) == Outcome::Match {
        check: CheckId::StoppedInstanceRetention,
        observed_days: 30,
        component: Component::Unpriced(Unpriced::MissingRate),
    });
    assert(classify(
        CheckId::StoppedInstanceRetention,
        Evidence { provisioned_gib: Some(-5i128), ..stopped_priced_evidence() },
    ) == Outcome::NotAssessed(Unknown::InvalidQuantity));
    assert(classify(
        CheckId::StoppedInstanceRetention,
        Evidence { provisioned_gib: Some(0), ..stopped_priced_evidence() },
    ) == Outcome::NotAssessed(Unknown::InvalidQuantity));
    assert(classify(
        CheckId::StoppedInstanceRetention,
        Evidence {
            provisioned_gib: Some(i128::MAX),
            priced_gib: Some(i128::MAX),
            monthly_rate: Some(MonthlyRateEvidence { volume_api_name: VolumeApiName::Gp3, rate_micros: Some(i128::MAX), is_usd: true, is_gib_month: true }),
            ..stopped_priced_evidence()
        },
    ) == Outcome::NotAssessed(Unknown::ArithmeticOverflow));
}

/// Recovery: a priced match, then the window withdrawn (unknown, savings
/// gone), then fresh proven evidence prices a new exact match. The
/// recovered classification is a fresh Match, never the stale earlier
/// result.
proof fn witness_recovery_publishes_fresh_match() {
    let valid = classify(CheckId::StoppedInstanceRetention, stopped_priced_evidence());
    assert(valid == Outcome::Match {
        check: CheckId::StoppedInstanceRetention,
        observed_days: 30,
        component: Component::Priced { monthly_micros: 500_000 },
    });
    let adverse = classify(
        CheckId::StoppedInstanceRetention,
        Evidence { observation_window_days: None, ..stopped_priced_evidence() },
    );
    assert(adverse == Outcome::NotAssessed(Unknown::MissingObservationWindow));
    assert(adverse != valid);
    let recovered = classify(
        CheckId::StoppedInstanceRetention,
        Evidence { observed_days: Some(40), ..stopped_priced_evidence() },
    );
    assert(recovered == Outcome::Match {
        check: CheckId::StoppedInstanceRetention,
        observed_days: 40,
        component: Component::Priced { monthly_micros: 500_000 },
    });
}

/// Production-linked provenance gate: the recorded positive gross USD
/// micros must equal the classified priced micros exactly; an absent,
/// zero, or divergent recorded price is rejected by the production
/// `priced_amount_matches_recorded` predicate in `webs05.rs`.
proof fn witness_amount_mismatch_rejected() {
    let outcome = classify(CheckId::StoppedInstanceRetention, stopped_priced_evidence());
    assert(priced_amount_matches_recorded(outcome, Some(500_000)));
    assert(!priced_amount_matches_recorded(outcome, Some(5_000_000)));
    assert(!priced_amount_matches_recorded(outcome, Some(0)));
    assert(!priced_amount_matches_recorded(outcome, None));
    let unpriced = classify(
        CheckId::StoppedInstanceRetention,
        Evidence { monthly_rate: None, ..stopped_priced_evidence() },
    );
    assert(!priced_amount_matches_recorded(unpriced, Some(500_000)));
}

/// Recovery after a provenance mismatch: valid price is followed by a
/// mismatched recorded basis (rejected), then a later finding with the
/// exact recorded amount is accepted. The rejected claim cannot remain
/// published or be adopted during recovery.
proof fn witness_mismatch_recovery_publishes_only_exact_price() {
    let valid = classify(CheckId::StoppedInstanceRetention, stopped_priced_evidence());
    assert(priced_amount_matches_recorded(valid, Some(500_000)));
    assert(!priced_amount_matches_recorded(valid, Some(5_000_000)));
    let recovered = classify(
        CheckId::StoppedInstanceRetention,
        Evidence { observed_days: Some(40), ..stopped_priced_evidence() },
    );
    assert(recovered == Outcome::Match {
        check: CheckId::StoppedInstanceRetention,
        observed_days: 40,
        component: Component::Priced { monthly_micros: 500_000 },
    });
    assert(priced_amount_matches_recorded(recovered, Some(500_000)));
}

/// Component exclusivity on the concrete witnesses: every match carries
/// exactly one component, and exclusions/unknowns carry none.
proof fn witness_component_is_exclusive() {
    assert(component_is_exclusive(
        classify(CheckId::StoppedInstanceRetention, stopped_priced_evidence()),
    ));
    assert(component_is_exclusive(
        classify(
            CheckId::StoppedInstanceRetention,
            Evidence { observed_days: Some(29), ..stopped_priced_evidence() },
        ),
    ));
    assert(component_is_exclusive(
        classify(
            CheckId::StoppedInstanceRetention,
            Evidence { observation_window_days: None, ..stopped_priced_evidence() },
        ),
    ));
}

/// Actual deployed checked-arithmetic outputs: the accepted product and
/// the adverse overflow are both observed through the shared executable.
pub fn checked_accepted_output() -> (result: Option<i128>)
    ensures
        result == Some(500_000),
{
    checked_monthly_micros(100, 5_000)
}

pub fn checked_adverse_output() -> (result: Option<i128>)
    ensures
        result == None,
{
    checked_monthly_micros(i128::MAX, i128::MAX)
}

fn main() {
}

} // verus!
