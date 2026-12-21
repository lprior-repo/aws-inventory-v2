#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#[path = "../../crates/assessment/src/waste/wnetwork07.rs"]
mod wnetwork07;

use vstd::prelude::*;
use wnetwork07::*;

verus! {

pub open spec fn evidence() -> Evidence {
    Evidence {
        deployed: Some(true),
        interval: Some(Interval { start_hour: 0, end_hour: 720 }),
        dependency_scope: Some(DependencyScope::Complete { active_references: 0 }),
        region_enabled: Some(false),
        address_retained: Some(true),
        protected: false,
        retention_required: false,
    }
}

pub open spec fn missing_scope() -> Evidence {
    Evidence {
        deployed: Some(true),
        interval: Some(Interval { start_hour: 0, end_hour: 720 }),
        dependency_scope: None,
        region_enabled: Some(false),
        address_retained: Some(true),
        protected: false,
        retention_required: false,
    }
}

pub open spec fn charge(amount: Option<i128>) -> ChargeEvidence {
    ChargeEvidence {
        quantity_scaled: Some(720 * HOUR_SCALE),
        amount_minor: amount,
        currency: Some(Currency::Usd),
        source: Some(PriceSource::AwsPriceIndex),
        provenance_present: true,
        unpriced_reason: None,
    }
}

fn evidence_exec() -> Evidence
    ensures
        result == evidence(),
{
    Evidence {
        deployed: Some(true),
        interval: Some(Interval { start_hour: 0, end_hour: 720 }),
        dependency_scope: Some(DependencyScope::Complete { active_references: 0 }),
        region_enabled: Some(false),
        address_retained: Some(true),
        protected: false,
        retention_required: false,
    }
}

fn missing_scope_exec() -> Evidence
    ensures
        result == missing_scope(),
{
    Evidence {
        deployed: Some(true),
        interval: Some(Interval { start_hour: 0, end_hour: 720 }),
        dependency_scope: None,
        region_enabled: Some(false),
        address_retained: Some(true),
        protected: false,
        retention_required: false,
    }
}

fn charge_exec(amount: Option<i128>) -> ChargeEvidence
    ensures
        result == charge(amount),
{
    ChargeEvidence {
        quantity_scaled: Some(720 * HOUR_SCALE),
        amount_minor: amount,
        currency: Some(Currency::Usd),
        source: Some(PriceSource::AwsPriceIndex),
        provenance_present: true,
        unpriced_reason: None,
    }
}

/// Happy deployed endpoint: complete zero-reference lookback and a real
/// charge at the exact 100 minor-unit threshold produces the endpoint policy.
fn witness_endpoint_priced() {
    let decision = decide(
        PolicyId::UnreferencedEndpoint,
        NetworkKind::VpcEndpoint,
        evidence_exec(),
        charge_exec(Some(100)),
    );
    let result = assess(
        PolicyId::UnreferencedEndpoint,
        NetworkKind::VpcEndpoint,
        evidence_exec(),
        charge_exec(Some(100)),
    );
    assert(decision == Decision::Priced { amount_minor: 100 });
    assert(result.decision == Decision::Priced { amount_minor: 100 });
    assert(result.decision == decision);
    assert(result.id == PolicyId::UnreferencedEndpoint);
    assert(result.evidence == evidence());
    assert(result.guidance == Guidance::ReviewRemediation);
}

/// Active failure: removing dependency scope after a valid observation
/// cannot retain the earlier price or fabricate savings.
fn witness_missing_scope_unknown() {
    let result = assess(
        PolicyId::UnreferencedEndpoint,
        NetworkKind::VpcEndpoint,
        missing_scope_exec(),
        charge_exec(Some(100)),
    );
    assert(result.decision == Decision::Unknown(UnknownReason::MissingDependencyScope));
    assert(result.id == PolicyId::UnreferencedEndpoint);
    assert(result.evidence == missing_scope());
    assert(result.guidance == Guidance::None);
    assert(result.savings_minor() == None);
}

/// Edge deployed retained address: 200 is exactly its distinct threshold.
fn witness_address_boundary() {
    let at_minor = scaled_to_minor(20_000_000_000);
    let below_minor = scaled_to_minor(19_999_999_999);
    assert(at_minor == Some(200));
    assert(below_minor == Some(199));
    let at = assess(
        PolicyId::DisabledRegionRetainedAddress,
        NetworkKind::PublicIpv4,
        evidence_exec(),
        charge_exec(at_minor),
    );
    let below = assess(
        PolicyId::DisabledRegionRetainedAddress,
        NetworkKind::PublicIpv4,
        evidence_exec(),
        charge_exec(below_minor),
    );
    assert(at.decision == Decision::Priced { amount_minor: 200 });
    assert(at.id == PolicyId::DisabledRegionRetainedAddress);
    assert(at.evidence == evidence());
    assert(at.savings_minor() == Some(200));
    assert(below.decision == Decision::BelowThreshold { amount_minor: 199 });
    assert(below.savings_minor() == None);
}

/// The production 1e-10 USD scale is converted before applying either
/// integer-cent threshold. A positive amount below one cent remains an
/// observed zero, while 99/100 and 199/200 stay on opposite sides.
fn witness_money_scale_and_endpoint_boundary() {
    let sub_cent = scaled_to_minor(99_999_999);
    let below_minor = scaled_to_minor(9_999_999_999);
    let at_minor = scaled_to_minor(10_000_000_000);
    assert(sub_cent == Some(0));
    assert(below_minor == Some(99));
    assert(at_minor == Some(100));
    let sub_cent_result = assess(
        PolicyId::UnreferencedEndpoint,
        NetworkKind::VpcEndpoint,
        evidence_exec(),
        charge_exec(sub_cent),
    );
    let below = assess(
        PolicyId::UnreferencedEndpoint,
        NetworkKind::VpcEndpoint,
        evidence_exec(),
        charge_exec(below_minor),
    );
    let at = assess(
        PolicyId::UnreferencedEndpoint,
        NetworkKind::VpcEndpoint,
        evidence_exec(),
        charge_exec(at_minor),
    );
    assert(sub_cent_result.decision == Decision::BelowThreshold { amount_minor: 0 });
    assert(sub_cent_result.observed_charge_minor() == Some(0));
    assert(sub_cent_result.savings_minor() == None);
    assert(below.decision == Decision::BelowThreshold { amount_minor: 99 });
    assert(at.decision == Decision::Priced { amount_minor: 100 });
}

/// Isolation counterexample: endpoint policy never prices an EIP subject.
fn witness_wrong_kind_no_match() {
    let result = assess(
        PolicyId::UnreferencedEndpoint,
        NetworkKind::PublicIpv4,
        evidence_exec(),
        charge_exec(Some(1000)),
    );
    assert(result.decision == Decision::NoMatch);
    assert(result.observed_charge_minor() == None);
}

fn main() {
}

} // verus!
