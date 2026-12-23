#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wother04.rs"]
mod wother04;

use vstd::prelude::*;
use wother04::specs;
use wother04::verus_defs::{verifier_directory_fixture, verifier_fixture};
use wother04::{
    CheckId, Classification, NotAssessedReason, PriceService, PriceUnit, ProvenQuantityUnit,
    Remediation, SubjectEvidence, WorkspaceState, classify,
};

verus! {

fn witness_idle_workspace_is_priced_for_its_own_id() -> (result: Classification)
    ensures
        result == (Classification::Priced {
            monthly_savings: 1000,
            remediation: Some(Remediation::StopWorkspace),
        }),
{
    let fixture = verifier_fixture(60, false);
    let result = classify(CheckId::IdleWorkspace, fixture.evidence, fixture.rates);
    proof! {
        reveal(specs::classify_spec);
        reveal(specs::check_accepts_kind_spec);
        reveal(specs::quantities_valid_spec);
        reveal(specs::classify_idle_workspace_spec);
        reveal(specs::checked_mul_spec);
        reveal(specs::threshold_met_spec);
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
        assert(specs::classify_spec(CheckId::IdleWorkspace, fixture.evidence, fixture.rates) == Classification::Priced {
            monthly_savings: 1000,
            remediation: Some(Remediation::StopWorkspace),
        });
        assert(result == Classification::Priced {
            monthly_savings: 1000,
            remediation: Some(Remediation::StopWorkspace),
        });
    }
    result
}

fn witness_unused_directory_is_priced_for_its_own_id() -> (result: Classification)
    ensures
        result == (Classification::Priced {
            monthly_savings: 1500,
            remediation: Some(Remediation::DeleteDirectory),
        }),
{
    let mut fixture = verifier_directory_fixture(60, 0);
    fixture.evidence.unused_days = Some(60);
    fixture.evidence.active_dependencies = Some(0);
    let result = classify(CheckId::UnusedDirectory, fixture.evidence, fixture.rates);
    proof! {
        reveal(specs::classify_spec);
        reveal(specs::classify_idle_workspace_spec);
        reveal(specs::classify_unused_directory_spec);
        reveal(specs::pricing_evidence_reason);
        reveal(specs::pricing_evidence_reason_with_scope);
        reveal(specs::validate_quantity_public);
        reveal(specs::validate_quote_public);
        reveal(specs::price_quote_well_formed);
        assert(result == specs::classify_spec(
            CheckId::UnusedDirectory,
            fixture.evidence,
            fixture.rates,
        ));
        assert(result == Classification::Priced {
            monthly_savings: 1500,
            remediation: Some(Remediation::DeleteDirectory),
        });
    }
    result
}

fn witness_directory_exact_threshold_is_inclusive() -> (result: Classification)
    ensures
        result == (Classification::Priced {
            monthly_savings: 1500,
            remediation: Some(Remediation::DeleteDirectory),
        }),
{
    let mut fixture = verifier_directory_fixture(30, 0);
    fixture.evidence.unused_days = Some(30);
    fixture.evidence.active_dependencies = Some(0);
    let result = classify(CheckId::UnusedDirectory, fixture.evidence, fixture.rates);
    proof! {
        reveal(specs::classify_spec);
        reveal(specs::pricing_evidence_reason_with_scope);
        reveal(specs::validate_quantity_public);
        reveal(specs::validate_quote_public);
        reveal(specs::price_quote_well_formed);
        assert(result == Classification::Priced {
            monthly_savings: 1500,
            remediation: Some(Remediation::DeleteDirectory),
        });
    }
    result
}

fn witness_locked_directory_keeps_savings_without_remediation() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 1500, remediation: None }),
{
    let mut fixture = verifier_directory_fixture(60, 0);
    fixture.evidence.unused_days = Some(60);
    fixture.evidence.active_dependencies = Some(0);
    fixture.evidence.retention_locked = true;
    let result = classify(CheckId::UnusedDirectory, fixture.evidence, fixture.rates);
    proof! {
        reveal(specs::classify_spec);
        reveal(specs::check_accepts_kind_spec);
        reveal(specs::quantities_valid_spec);
        reveal(specs::classify_unused_directory_spec);
        reveal(specs::threshold_met_spec);
        reveal(specs::pricing_evidence_reason);
        reveal(specs::pricing_evidence_reason_with_scope);
        reveal(specs::validate_quantity_public);
        reveal(specs::validate_quote_public);
        reveal(specs::price_quote_well_formed);
        reveal(specs::proof_digest);
        assert(result == Classification::Priced { monthly_savings: 1500, remediation: None });
    }
    result
}

fn witness_active_dependency_is_not_eligible() {
    let mut fixture = verifier_directory_fixture(60, 2);
    fixture.evidence.active_dependencies = Some(2);
    let result = classify(CheckId::UnusedDirectory, fixture.evidence, fixture.rates);
    proof! {
        reveal(specs::classify_spec);
        reveal(specs::check_accepts_kind_spec);
        reveal(specs::quantities_valid_spec);
        reveal(specs::classify_idle_workspace_spec);
        reveal(specs::classify_unused_directory_spec);
        assert(result == Classification::NotEligible);
    }
}

fn witness_running_workspace_is_not_eligible() {
    let fixture = verifier_fixture(60, false);
    let evidence = SubjectEvidence { workspace_state: WorkspaceState::Running, ..fixture.evidence };
    let result = classify(CheckId::IdleWorkspace, evidence, fixture.rates);
    proof! {
        reveal(specs::classify_spec);
        reveal(specs::check_accepts_kind_spec);
        reveal(specs::quantities_valid_spec);
        reveal(specs::classify_idle_workspace_spec);
        reveal(specs::classify_unused_directory_spec);
        reveal(specs::pricing_evidence_reason);
        reveal(specs::pricing_evidence_reason_with_scope);
        assert(result == Classification::NotEligible);
    }
}

fn witness_threshold_boundary_and_retention() {
    let mut at_fixture = verifier_fixture(30, false);
    at_fixture.evidence.unused_days = Some(30);
    let at_threshold = classify(CheckId::IdleWorkspace, at_fixture.evidence, at_fixture.rates);
    proof! {
        reveal(specs::classify_spec);
        reveal(specs::check_accepts_kind_spec);
        reveal(specs::quantities_valid_spec);
        reveal(specs::classify_idle_workspace_spec);
        reveal(specs::checked_mul_spec);
        reveal(specs::threshold_met_spec);
        reveal(specs::pricing_evidence_reason);
        reveal(specs::pricing_evidence_reason_with_scope);
        reveal(specs::validate_quantity_public);
        reveal(specs::validate_quote_public);
        reveal(specs::price_quote_well_formed);
        reveal(specs::proof_digest);
        assert(at_threshold == Classification::Priced {
            monthly_savings: 1000,
            remediation: Some(Remediation::StopWorkspace),
        });
    }
    let below_fixture = verifier_fixture(29, false);
    let below_threshold = classify(
        CheckId::IdleWorkspace,
        below_fixture.evidence,
        below_fixture.rates,
    );
    proof! {
        reveal(specs::classify_spec);
        reveal(specs::check_accepts_kind_spec);
        reveal(specs::quantities_valid_spec);
        reveal(specs::classify_idle_workspace_spec);
        reveal(specs::checked_mul_spec);
        reveal(specs::threshold_met_spec);
        reveal(specs::pricing_evidence_reason);
        reveal(specs::pricing_evidence_reason_with_scope);
        reveal(specs::proof_digest);
        assert(below_threshold == Classification::BelowThreshold { unused_days: 29 });
    }
    let locked_fixture = verifier_fixture(60, true);
    let locked_result = classify(
        CheckId::IdleWorkspace,
        locked_fixture.evidence,
        locked_fixture.rates,
    );
    proof! {
        reveal(specs::classify_spec);
        reveal(specs::check_accepts_kind_spec);
        reveal(specs::quantities_valid_spec);
        reveal(specs::classify_idle_workspace_spec);
        reveal(specs::checked_mul_spec);
        reveal(specs::threshold_met_spec);
        reveal(specs::pricing_evidence_reason);
        reveal(specs::pricing_evidence_reason_with_scope);
        reveal(specs::validate_quantity_public);
        reveal(specs::validate_quote_public);
        reveal(specs::price_quote_well_formed);
        reveal(specs::proof_digest);
        assert(locked_result == Classification::Priced { monthly_savings: 1000, remediation: None });
    }
    let mut no_quote_evidence = verifier_fixture(60, false).evidence;
    no_quote_evidence.pricing_as_of = None;
    let rejected = classify(
        CheckId::IdleWorkspace,
        no_quote_evidence,
        verifier_fixture(60, false).rates,
    );
    proof! {
        reveal(specs::classify_spec);
        reveal(specs::check_accepts_kind_spec);
        reveal(specs::quantities_valid_spec);
        reveal(specs::classify_idle_workspace_spec);
        reveal(specs::pricing_evidence_reason);
        reveal(specs::pricing_evidence_reason_with_scope);
        reveal(specs::proof_digest);
        assert(rejected == Classification::NotAssessed(NotAssessedReason::MissingPricingDate));
    }
}

fn main() {
}

} // verus!
