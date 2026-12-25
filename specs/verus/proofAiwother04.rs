#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wother04.rs"]
mod wother04;

use vstd::prelude::*;
use wother04::specs;
use wother04::verus_defs::verifier_fixture;
use wother04::{
    CheckId, Classification, NotAssessedReason, PriceService, PriceUnit, ProvenQuantityUnit,
    Remediation, WorkspaceSessionEvidence, WorkspaceState, classify,
};

verus! {

fn witness_thirty_complete_days_without_connections_is_priced() -> (result: Classification)
    ensures
        result == (Classification::Priced {
            monthly_savings: 1000,
            remediation: Some(Remediation::StopWorkspace),
        }),
{
    let mut fixture = verifier_fixture(false);
    fixture.evidence.workspace_state = WorkspaceState::Running;
    fixture.evidence.billed_workspace_hours = Some(40);
    fixture.evidence.workspace_sessions = Some(WorkspaceSessionEvidence {
        complete_daily_periods: 30,
        connection_attempts: 0,
        connection_successes: 0,
        owner_standby: Some(false),
    });
    let result = classify(CheckId::IdleWorkspace, fixture.evidence, fixture.rates);
    proof! {
        reveal(specs::classify_spec);
        reveal(specs::check_accepts_kind_spec);
        reveal(specs::quantities_valid_spec);
        reveal(specs::classify_idle_workspace_spec);
        reveal(specs::checked_mul_spec);
        reveal(specs::proof_price_date);
        reveal(specs::pricing_evidence_reason);
        reveal(specs::pricing_evidence_reason_with_scope);
        reveal(specs::validate_quantity_public);
        reveal(specs::validate_quote_public);
        reveal(specs::price_quote_well_formed);
        reveal(specs::proof_digest);
        assert(fixture.evidence.evidence_reference =~= Some(specs::proof_digest(7)));
        assert(fixture.rates.pricing_evidence.unwrap().unused_hours.unwrap().evidence_reference =~= specs::proof_digest(7));
        assert(fixture.evidence.pricing_scope =~= Some(specs::proof_digest(9)));
        assert(fixture.rates.pricing_evidence.unwrap().unused_hours.unwrap().scope =~= specs::proof_digest(9));
        assert(specs::validate_quantity_public(
            fixture.rates.pricing_evidence.unwrap().unused_hours.unwrap(),
            ProvenQuantityUnit::BundleHours,
            specs::proof_digest(7),
            1,
            specs::proof_digest(9),
        ) == None::<NotAssessedReason>);
        let quote = fixture.rates.pricing_evidence.unwrap().workspace_hourly_rate.unwrap();
        assert(quote.amount_micros() == 25);
        assert(quote.currency() =~= [85, 83, 68]);
        assert(quote.unit() == PriceUnit::BundleHour);
        assert(quote.service() == PriceService::WorkSpaces);
        assert(quote.source_document_sha256() =~= specs::proof_digest(3));
        assert(quote.source_date() == specs::proof_price_date(110));
        assert(quote.effective_date() == specs::proof_price_date(100));
        assert(quote.assessment_date() == specs::proof_price_date(120));
        assert(quote.scope() =~= specs::proof_digest(9));
        assert(quote.period() == 1);
        assert(quote.dimension_is_unambiguous());
        assert(specs::price_quote_well_formed(quote));
        assert(specs::validate_quote_public(
            quote,
            PriceUnit::BundleHour,
            PriceService::WorkSpaces,
            specs::proof_price_date(120),
            specs::proof_digest(9),
            1,
        ) == None::<NotAssessedReason>);
        assert(specs::pricing_evidence_reason(CheckId::IdleWorkspace, fixture.evidence, fixture.rates) == None::<NotAssessedReason>);
        assert(result == specs::classify_spec(CheckId::IdleWorkspace, fixture.evidence, fixture.rates));
        assert(result == Classification::Priced {
            monthly_savings: 1000,
            remediation: Some(Remediation::StopWorkspace),
        });
    }
    result
}

fn witness_twenty_nine_complete_days_is_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingObservationInterval),
{
    let mut fixture = verifier_fixture(false);
    fixture.evidence.workspace_state = WorkspaceState::Running;
    fixture.evidence.billed_workspace_hours = Some(40);
    fixture.evidence.workspace_sessions = Some(WorkspaceSessionEvidence {
        complete_daily_periods: 29,
        connection_attempts: 0,
        connection_successes: 0,
        owner_standby: Some(false),
    });
    let result = classify(CheckId::IdleWorkspace, fixture.evidence, fixture.rates);
    proof! {
        reveal(specs::classify_spec);
        reveal(specs::check_accepts_kind_spec);
        assert(result == Classification::NotAssessed(NotAssessedReason::MissingObservationInterval));
    }
    result
}

fn witness_one_connection_session_is_not_eligible() -> (result: Classification)
    ensures
        result == Classification::NotEligible,
{
    let mut fixture = verifier_fixture(false);
    fixture.evidence.workspace_state = WorkspaceState::Running;
    fixture.evidence.billed_workspace_hours = Some(40);
    fixture.evidence.workspace_sessions = Some(WorkspaceSessionEvidence {
        complete_daily_periods: 30,
        connection_attempts: 1,
        connection_successes: 0,
        owner_standby: Some(false),
    });
    let result = classify(CheckId::IdleWorkspace, fixture.evidence, fixture.rates);
    proof! {
        reveal(specs::classify_spec);
        reveal(specs::check_accepts_kind_spec);
        assert(result == Classification::NotEligible);
    }
    result
}

fn witness_missing_session_history_is_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingWorkspaceSessionEvidence),
{
    let mut fixture = verifier_fixture(false);
    fixture.evidence.workspace_state = WorkspaceState::Running;
    fixture.evidence.billed_workspace_hours = Some(40);
    fixture.evidence.workspace_sessions = None;
    let result = classify(CheckId::IdleWorkspace, fixture.evidence, fixture.rates);
    proof! {
        reveal(specs::classify_spec);
        reveal(specs::check_accepts_kind_spec);
        assert(result == Classification::NotAssessed(NotAssessedReason::MissingWorkspaceSessionEvidence));
    }
    result
}

fn witness_negative_complete_days_is_invalid_quantity() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    let mut fixture = verifier_fixture(false);
    fixture.evidence.workspace_state = WorkspaceState::Running;
    fixture.evidence.billed_workspace_hours = Some(40);
    fixture.evidence.workspace_sessions = Some(WorkspaceSessionEvidence {
        complete_daily_periods: -1,
        connection_attempts: 0,
        connection_successes: 0,
        owner_standby: Some(false),
    });
    let result = classify(CheckId::IdleWorkspace, fixture.evidence, fixture.rates);
    proof! {
        reveal(specs::classify_spec);
        reveal(specs::check_accepts_kind_spec);
        assert(result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    }
    result
}

fn main() {
}

} // verus!
