#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wother08.rs"]
mod wother08;

use vstd::prelude::*;
use wother08::*;

verus! {

/// Compact formal bridge for one resolved PriceIndex rate and proven monthly
/// usage. Runtime constructs this obligation only after selecting the dated
/// USD OnDemand offer and matching the AWS partition, region, service, SKU,
/// rate dimension and proven monthly usage unit.
#[derive(Clone, Copy)]
struct PriceOfferBridge {
    publication_age_days: i128,
    effective_age_days: i128,
    aws_scope_matches: bool,
    usd: bool,
    unit_matches: bool,
    rate_microusd_per_unit: i128,
    monthly_quantity: i128,
    monthly_cost_cents: i128,
}

open spec fn price_offer_bridge_valid(bridge: PriceOfferBridge) -> bool {
    0 <= bridge.publication_age_days <= 31 && bridge.effective_age_days >= 0
        && bridge.aws_scope_matches && bridge.usd && bridge.unit_matches
        && bridge.rate_microusd_per_unit >= 0 && bridge.monthly_quantity >= 0
        && bridge.rate_microusd_per_unit * bridge.monthly_quantity == bridge.monthly_cost_cents
        * 10_000
}

proof fn witness_quote_bridge_contract() {
    let offer = PriceOfferBridge {
        publication_age_days: 1,
        effective_age_days: 1,
        aws_scope_matches: true,
        usd: true,
        unit_matches: true,
        rate_microusd_per_unit: 1,
        monthly_quantity: 25_000_000,
        monthly_cost_cents: 2500,
    };
    assert(price_offer_bridge_valid(offer));
    assert(offer.rate_microusd_per_unit * offer.monthly_quantity == offer.monthly_cost_cents
        * 10_000);
    assert(policy_cleanup().min_savings_cents == 1000);
    assert(policy_cleanup().expiry_days == 90);
    assert(PolicyRow::TABLE[0] == policy_cleanup());
    assert(PolicyRow::TABLE[1] == policy_retained());
    let ev = StackEvidence {
        environment: Some(Environment::Sandbox),
        status: Some(StackState::UpdateComplete),
        age_days: Some(120),
        retention_protected: Some(false),
        monthly_cost_cents: Some(offer.monthly_cost_cents),
    };
    assert(classify(CheckId::SandboxStackExpiredCleanup, ev, policy_cleanup())
        == Classification::Priced { monthly_savings: offer.monthly_cost_cents });
    assert(classify(CheckId::SandboxStackExpiredRetained, ev, policy_retained())
        == Classification::NotEligible);
    assert(threshold_classification(999, policy_cleanup().min_savings_cents)
        == Classification::BelowThreshold { monthly_cost: 999 });
}

/// Deployed expired sandbox example: sandbox-tagged, terminal, 120 days
/// old, unprotected, proven $25.00/month >= $10.00 threshold => Priced(2500)
/// on the cleanup ID only.
/// Production bridge obligation: price is not a StackEvidence field. A priced
/// result requires the resolver to supply a cost proven from a dated USD offer
/// for the exact AWS service, region, SKU, rate dimension and monthly quantity;
/// quote resolver failures map to typed non-priced outcomes in `assess_table`.
/// This proof covers the integer unit conversion only; the production path
/// obtains currency/date/scope/term/unit from the PriceIndex resolver and is
/// exercised by integration tests, not assumed from this pure numeric lemma.
fn witness_quote_bridge_contract() {
    assert(policy_cleanup().min_savings_cents == 1000);
    assert(policy_cleanup().expiry_days == 90);
    // AWS price list rates are USD per offer unit in millionths of USD;
    // 1 micro-dollar x 25,000,000 monthly requests = 25 USD = 2,500 cents.
    let rate_micro_usd_per_request: i128 = 1;
    let monthly_requests: i128 = 25_000_000;
    let monthly_usd_cents: i128 = rate_micro_usd_per_request * monthly_requests / 10_000;
    assert(monthly_usd_cents == 2500);
    assert(threshold_classification(monthly_usd_cents, policy_cleanup().min_savings_cents)
        == Classification::Priced { monthly_savings: 2500 });
    assert(threshold_classification(999, policy_cleanup().min_savings_cents)
        == Classification::BelowThreshold { monthly_cost: 999 });
}

fn witness_cleanup_priced() {
    let ev = StackEvidence {
        environment: Some(Environment::Sandbox),
        status: Some(StackState::UpdateComplete),
        age_days: Some(120),
        retention_protected: Some(false),
        monthly_cost_cents: Some(2500),
    };
    assert(classify(CheckId::SandboxStackExpiredCleanup, ev, policy_cleanup())
        == Classification::Priced { monthly_savings: 2500 });
    assert(classify(CheckId::SandboxStackExpiredRetained, ev, policy_retained())
        == Classification::NotEligible);
}

/// Deployed protected expired sandbox example: same evidence with retention
/// protection => Retained on the retained ID, and cleanup guidance blocked
/// on the cleanup ID.
fn witness_retained() {
    let ev = StackEvidence {
        environment: Some(Environment::Sandbox),
        status: Some(StackState::UpdateComplete),
        age_days: Some(120),
        retention_protected: Some(true),
        monthly_cost_cents: Some(2500),
    };
    assert(classify(CheckId::SandboxStackExpiredRetained, ev, policy_retained())
        == Classification::Retained);
    assert(classify(CheckId::SandboxStackExpiredCleanup, ev, policy_cleanup())
        == Classification::NotEligible);
}

/// Expired eligible stack whose cost was not resolved: explicit unpriced
/// reason, no savings claim, never recast as zero.
fn witness_unpriced_reason() {
    let ev = StackEvidence {
        environment: Some(Environment::Sandbox),
        status: Some(StackState::UpdateComplete),
        age_days: Some(120),
        retention_protected: Some(false),
        monthly_cost_cents: None,
    };
    assert(classify(CheckId::SandboxStackExpiredCleanup, ev, policy_cleanup())
        == Classification::Unpriced(NotAssessedReason::MissingCost));
}

/// Removing a required field (the stack status) makes the check
/// NotAssessed with MissingStatus — unknown, no savings.
fn witness_missing_status_not_assessed() {
    let ev = StackEvidence {
        environment: Some(Environment::Sandbox),
        status: None,
        age_days: Some(120),
        retention_protected: Some(false),
        monthly_cost_cents: Some(2500),
    };
    assert(classify(CheckId::SandboxStackExpiredCleanup, ev, policy_cleanup())
        == Classification::NotAssessed(NotAssessedReason::MissingStatus));
}

/// Removing the observation interval (LastUpdateTime) is unknown, no
/// savings.
fn witness_missing_last_update_not_assessed() {
    let ev = StackEvidence {
        environment: Some(Environment::Sandbox),
        status: Some(StackState::UpdateComplete),
        age_days: None,
        retention_protected: Some(false),
        monthly_cost_cents: Some(2500),
    };
    assert(classify(CheckId::SandboxStackExpiredCleanup, ev, policy_cleanup())
        == Classification::NotAssessed(NotAssessedReason::MissingLastUpdate));
}

/// Active counterexample: an in-progress (churning) stack is NotEligible —
/// no cleanup guidance or savings is fabricated for an active stack.
fn witness_active_stack_not_eligible() {
    let ev = StackEvidence {
        environment: Some(Environment::Sandbox),
        status: Some(StackState::InProgress),
        age_days: Some(120),
        retention_protected: Some(false),
        monthly_cost_cents: Some(2500),
    };
    assert(classify(CheckId::SandboxStackExpiredCleanup, ev, policy_cleanup())
        == Classification::NotEligible);
}

/// A production-tagged stack is never a sandbox subject.
fn witness_production_not_eligible() {
    let ev = StackEvidence {
        environment: Some(Environment::Production),
        status: Some(StackState::UpdateComplete),
        age_days: Some(120),
        retention_protected: Some(false),
        monthly_cost_cents: Some(2500),
    };
    assert(classify(CheckId::SandboxStackExpiredCleanup, ev, policy_cleanup())
        == Classification::NotEligible);
}

/// Lookback boundary: age 89 does not match, age 90 does.
fn witness_lookback_boundary() {
    let ev89 = StackEvidence {
        environment: Some(Environment::Sandbox),
        status: Some(StackState::UpdateComplete),
        age_days: Some(89),
        retention_protected: Some(false),
        monthly_cost_cents: Some(2500),
    };
    assert(classify(CheckId::SandboxStackExpiredCleanup, ev89, policy_cleanup())
        == Classification::NotEligible);
    let ev90 = StackEvidence { age_days: Some(90), ..ev89 };
    assert(classify(CheckId::SandboxStackExpiredCleanup, ev90, policy_cleanup())
        == Classification::Priced { monthly_savings: 2500 });
}

/// Threshold boundary on concrete values: == prices, one below does not.
fn witness_threshold_boundary() {
    assert(threshold_classification(1000, 1000) == Classification::Priced {
        monthly_savings: 1000,
    });
    assert(threshold_classification(999, 1000) == Classification::BelowThreshold {
        monthly_cost: 999,
    });
    assert(threshold_classification(1001, 1000) == Classification::Priced {
        monthly_savings: 1001,
    });
}

/// Core either-side invariant, proven symbolically for every cost/threshold
/// pair: Priced iff cost >= threshold and savings == cost; BelowThreshold
/// iff cost < threshold.
fn witness_threshold_either_side_symbolic() {
    assert(forall|cost: i128, threshold: i128| either_side(cost, threshold));
}

/// Negative age is InvalidAge; a negative cost is InvalidCost — never a
/// priced delta.
fn witness_negative_values_invalid() {
    let ev = StackEvidence {
        environment: Some(Environment::Sandbox),
        status: Some(StackState::UpdateComplete),
        age_days: Some(-1),
        retention_protected: Some(false),
        monthly_cost_cents: Some(2500),
    };
    assert(classify(CheckId::SandboxStackExpiredCleanup, ev, policy_cleanup())
        == Classification::NotAssessed(NotAssessedReason::InvalidAge));
    let ev = StackEvidence {
        environment: Some(Environment::Sandbox),
        status: Some(StackState::UpdateComplete),
        age_days: Some(120),
        retention_protected: Some(false),
        monthly_cost_cents: Some(-500),
    };
    assert(classify(CheckId::SandboxStackExpiredCleanup, ev, policy_cleanup())
        == Classification::NotAssessed(NotAssessedReason::InvalidCost));
}

/// A non-positive threshold never turns a zero or a loss into a savings claim.
fn witness_zero_cost_zero_threshold() {
    assert(threshold_classification(0, 0) == Classification::BelowThreshold { monthly_cost: 0 });
    assert(threshold_classification(-5, -10) == Classification::BelowThreshold {
        monthly_cost: -5,
    });
}

fn main() {
}

} // verus!
