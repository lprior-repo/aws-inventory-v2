#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wrds07/decision.rs"]
mod decision;
use decision::{
    CheckId, Classification, Evidence, Lifecycle, NotAssessedReason, ReservationScope,
    ResourceKind, UnpricedReason,
};
use vstd::prelude::*;

verus! {

pub open spec fn scope_spec() -> ReservationScope {
    ReservationScope { account: 7, region: 2, engine: 3, db_class: 4, multi_az: false }
}

fn scope() -> (result: ReservationScope)
    ensures
        result == scope_spec(),
{
    ReservationScope { account: 7, region: 2, engine: 3, db_class: 4, multi_az: false }
}

fn evidence(id: u8, lifecycle: Lifecycle) -> (result: Evidence)
    ensures
        result.resource_kind == ResourceKind::RdsDbInstance,
        result.lifecycle == lifecycle,
        result.scope_complete,
        result.lookback_hours == Some::<i128>(720),
        result.observed_hours == Some::<i128>(720),
        result.status_age_hours == Some::<i128>(721),
        result.continuously_stopped == Some(true),
        result.continuously_unmatched == Some(true),
        result.reservation_scope == Some::<ReservationScope>(scope_spec()),
        result.deployed_scope == Some::<ReservationScope>(scope_spec()),
        result.reserved_units == Some::<i128>(2),
        result.active_matching_units == Some::<i128>(1),
        result.retained_storage_gib == Some::<i128>(100),
        result.deletion_protected == Some(false),
        result.backup_retention_blocks_deletion == Some(false),
{
    Evidence {
        subject: [
            id,
            id,
            id,
            id,
            id,
            id,
            id,
            id,
            id,
            id,
            id,
            id,
            id,
            id,
            id,
            id,
            id,
            id,
            id,
            id,
            id,
            id,
            id,
            id,
            id,
            id,
            id,
            id,
            id,
            id,
            id,
            id,
        ],
        resource_kind: ResourceKind::RdsDbInstance,
        lifecycle,
        scope_complete: true,
        lookback_hours: Some::<i128>(720),
        observed_hours: Some::<i128>(720),
        status_age_hours: Some::<i128>(721),
        continuously_stopped: Some(true),
        continuously_unmatched: Some(true),
        reservation_scope: Some::<ReservationScope>(scope()),
        deployed_scope: Some::<ReservationScope>(scope()),
        reserved_units: Some::<i128>(2),
        active_matching_units: Some::<i128>(1),
        retained_storage_gib: Some::<i128>(100),
        deletion_protected: Some(false),
        backup_retention_blocks_deletion: Some(false),
    }
}

fn exec_witness_unmatched_rds_scope() -> (result: Classification)
    ensures
        result == (Classification::Unpriced {
            reason: UnpricedReason::ReservationCommitmentNotAvoidable,
        }),
{
    proof! {
            reveal(decision::classify_spec);
            reveal(decision::classify_unmatched_spec);
            reveal(decision::classify_stopped_spec);
        }
    let e = evidence(1, Lifecycle::Available);
    let result = decision::classify(CheckId::UnmatchedReservedDb, e);
    let stopped = decision::classify(CheckId::StoppedRetainedCapacity, e);
    proof {
        assert(result == (Classification::Unpriced {
            reason: UnpricedReason::ReservationCommitmentNotAvoidable,
        }));
        assert(stopped == Classification::NotEligible);
    }
    result
}

fn exec_witness_unmatched_interval_boundaries() -> (result: Classification)
    ensures
        result == (Classification::Unpriced {
            reason: UnpricedReason::ReservationCommitmentNotAvoidable,
        }),
{
    proof! {
            reveal(decision::classify_spec);
            reveal(decision::classify_unmatched_spec);
            reveal(decision::classify_stopped_spec);
        }
    let mut below = evidence(3, Lifecycle::Available);
    below.lookback_hours = Some::<i128>(719);
    let below_result = decision::classify(CheckId::UnmatchedReservedDb, below);
    let mut short_observation = evidence(6, Lifecycle::Available);
    short_observation.observed_hours = Some::<i128>(719);
    let short_result = decision::classify(CheckId::UnmatchedReservedDb, short_observation);
    let exact = evidence(4, Lifecycle::Available);
    let result = decision::classify(CheckId::UnmatchedReservedDb, exact);
    let mut mismatched = exact;
    mismatched.deployed_scope = Some(ReservationScope { account: 8, ..scope() });
    let mismatched_result = decision::classify(CheckId::UnmatchedReservedDb, mismatched);
    let mut discontinuous = evidence(5, Lifecycle::Available);
    discontinuous.continuously_unmatched = Some(false);
    let discontinuous_result = decision::classify(CheckId::UnmatchedReservedDb, discontinuous);
    proof {
        assert(below_result == Classification::NotAssessed(
            NotAssessedReason::InsufficientLookback,
        ));
        assert(short_result == Classification::NotAssessed(
            NotAssessedReason::InsufficientLookback,
        ));
        assert(result == (Classification::Unpriced {
            reason: UnpricedReason::ReservationCommitmentNotAvoidable,
        }));
        assert(mismatched_result == Classification::NotEligible);
        assert(discontinuous_result == Classification::NotEligible);
    }
    result
}

fn exec_witness_stopped_rds_retention() -> (result: Classification)
    ensures
        result == (Classification::Unpriced {
            reason: UnpricedReason::RetainedStoragePriceUnbound,
        }),
{
    proof! {
            reveal(decision::classify_spec);
            reveal(decision::classify_unmatched_spec);
            reveal(decision::classify_stopped_spec);
        }
    let e = evidence(2, Lifecycle::Stopped);
    let result = decision::classify(CheckId::StoppedRetainedCapacity, e);
    let exact_age = Evidence { status_age_hours: Some::<i128>(720), ..e };
    let exact_age_result = decision::classify(CheckId::StoppedRetainedCapacity, exact_age);
    let unmatched = decision::classify(CheckId::UnmatchedReservedDb, e);
    proof {
        assert(exact_age_result == Classification::NotEligible);
        assert(result == (Classification::Unpriced {
            reason: UnpricedReason::RetainedStoragePriceUnbound,
        }));
        assert(unmatched == Classification::NotEligible);
    }
    result
}

fn exec_witness_available_report_check() -> (result: Option<CheckId>)
    ensures
        result == Some(CheckId::UnmatchedReservedDb),
{
    decision::report_check_for_lifecycle(Lifecycle::Available)
}

fn exec_witness_stopped_report_check() -> (result: Option<CheckId>)
    ensures
        result == Some(CheckId::StoppedRetainedCapacity),
{
    decision::report_check_for_lifecycle(Lifecycle::Stopped)
}

fn exec_witness_available_check_match() -> (result: bool)
    ensures
        result,
{
    decision::report_check_matches(Lifecycle::Available, CheckId::UnmatchedReservedDb)
}

fn exec_witness_available_wrong_check_rejected() -> (result: bool)
    ensures
        !result,
{
    decision::report_check_matches(Lifecycle::Available, CheckId::StoppedRetainedCapacity)
}

fn exec_witness_stopped_check_match() -> (result: bool)
    ensures
        result,
{
    decision::report_check_matches(Lifecycle::Stopped, CheckId::StoppedRetainedCapacity)
}

fn exec_witness_stopped_wrong_check_rejected() -> (result: bool)
    ensures
        !result,
{
    decision::report_check_matches(Lifecycle::Stopped, CheckId::UnmatchedReservedDb)
}

fn exec_witness_other_report_check() -> (result: Option<CheckId>)
    ensures
        result == None::<CheckId>,
{
    decision::report_check_for_lifecycle(Lifecycle::Other)
}

fn exec_witness_missing_evidence_and_active() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingObservation),
{
    proof! {
            reveal(decision::classify_spec);
            reveal(decision::classify_unmatched_spec);
            reveal(decision::classify_stopped_spec);
        }
    let mut missing = evidence(2, Lifecycle::Stopped);
    missing.observed_hours = None;
    let result = decision::classify(CheckId::StoppedRetainedCapacity, missing);
    let active = evidence(2, Lifecycle::Available);
    let active_result = decision::classify(CheckId::StoppedRetainedCapacity, active);
    proof {
        assert(result == Classification::NotAssessed(NotAssessedReason::MissingObservation));
        assert(active_result == Classification::NotEligible);
    }
    result
}

pub fn rds_production_policy_witnesses() {
    exec_witness_unmatched_rds_scope();
    exec_witness_unmatched_interval_boundaries();
    exec_witness_stopped_rds_retention();
    exec_witness_available_report_check();
    exec_witness_stopped_report_check();
    exec_witness_available_check_match();
    exec_witness_available_wrong_check_rejected();
    exec_witness_stopped_check_match();
    exec_witness_stopped_wrong_check_rejected();
    exec_witness_other_report_check();
    exec_witness_missing_evidence_and_active();
}

}
fn main() {}
