#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/evidence/fact/decision.rs"]
mod fact_decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

fn main() {
    let fresh = fact_decision::Evidence {
        coverage_class: fact_decision::CoverageClass::Fresh,
        reason_code: fact_decision::ReasonCode::None,
        observed_at_ms: 20,
        confidence_permille: 1000,
        amount_basis: fact_decision::AmountBasis::Gross { usd_micros: 1 },
        context: fact_decision::EvidenceContext {
            eligibility: fact_decision::Eligibility::Eligible,
            scope: fact_decision::ResourceScope::Unknown,
        },
    };
    let stale = fact_decision::Evidence {
        coverage_class: fact_decision::CoverageClass::Stale,
        reason_code: fact_decision::ReasonCode::StaleWindow,
        observed_at_ms: 10,
        confidence_permille: 1000,
        amount_basis: fact_decision::AmountBasis::Gross { usd_micros: 1 },
        context: fact_decision::EvidenceContext {
            eligibility: fact_decision::Eligibility::Eligible,
            scope: fact_decision::ResourceScope::Unknown,
        },
    };
    let stale_near_miss = fact_decision::Evidence {
        coverage_class: fact_decision::CoverageClass::Stale,
        reason_code: fact_decision::ReasonCode::None,
        observed_at_ms: 10,
        confidence_permille: 1000,
        amount_basis: fact_decision::AmountBasis::Gross { usd_micros: 1 },
        context: fact_decision::EvidenceContext {
            eligibility: fact_decision::Eligibility::Eligible,
            scope: fact_decision::ResourceScope::Unknown,
        },
    };

    proof {
        fact_decision::ordinary_fresh_model_witness(fresh);
        fact_decision::ordinary_stale_model_witness(stale);
        fact_decision::ordinary_stale_model_near_miss(stale_near_miss);
        fact_decision::competing_recovery_model_witness(stale, fresh);
        fact_decision::recovery_supersedes_witness(fact_decision::SnapshotEnvelope(fresh), 21);
        assert(fact_decision::ordinary_fresh_model(fresh));
        assert(fact_decision::ordinary_stale_model(stale));
        assert(!fact_decision::ordinary_stale_model(stale_near_miss));
        assert(fact_decision::competing_recovery_model(stale, fresh));
        assert(fact_decision::recovery_supersedes(fact_decision::SnapshotEnvelope(fresh), 21));
    }
}

}

#[cfg(not(inventory_verus))]
fn main() {}
