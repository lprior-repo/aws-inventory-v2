#![forbid(unsafe_code)]
#![cfg(inventory_verus)]
#![feature(proc_macro_hygiene)]

use vstd::prelude::*;

#[path = "../../crates/assessment/src/waste/wnetwork02/mod.rs"]
mod wnetwork02;

use wnetwork02::{
    AssessmentInput, CheckId, CleanupBlock, Evaluation, Evidence, Match,
    MetricNamespace, NetworkKind, Observation, PriceComponent, PriceDecision, Protection,
    Retention, Subject, UnknownReason, amount_spec, evaluate_spec, policy_spec,
    price_decision_spec, savings_spec,
};

verus! {

// Kernel lemmas over the decision spec. Concrete multi-step examples live as
// ordinary tests in crates/assessment/tests/aiwnetwork02.rs.

proof fn missing_kind_is_unknown(
    id: CheckId,
    subject: Subject<'static>,
    observation: Observation<'static>,
    price: Option<PriceComponent>,
)
    requires
        observation.kind is None,
    ensures
        evaluate_spec(id, subject, observation, price)
            == Evaluation::Unknown(UnknownReason::MissingKind),
{
}

proof fn missing_interval_is_unknown(
    id: CheckId,
    subject: Subject<'static>,
    observation: Observation<'static>,
    price: Option<PriceComponent>,
)
    requires
        observation.kind == Some(policy_spec(id).kind),
        observation.deployed == Some(true),
        observation.interval is None,
    ensures
        evaluate_spec(id, subject, observation, price)
            == Evaluation::Unknown(UnknownReason::MissingInterval),
{
    match policy_spec(id).kind {
        NetworkKind::NatGateway => {}
        NetworkKind::VpcEndpoint => {}
        NetworkKind::Other => {}
    }
}

proof fn protected_observation_has_no_saving(
    id: CheckId,
    evidence: Evidence<'static>,
    observation: Observation<'static>,
    subject: Subject<'static>,
    price: Option<PriceComponent>,
)
    requires
        observation.protection == Some(Protection::Protected),
    ensures
        price_decision_spec(id, evidence, observation, subject, price)
            == PriceDecision::CleanupBlocked(CleanupBlock::Protected),
        savings_spec(Evaluation::Match(Match {
            id,
            evidence,
            decision: price_decision_spec(id, evidence, observation, subject, price),
        })) is None,
{
}

proof fn retained_observation_has_no_saving(
    id: CheckId,
    evidence: Evidence<'static>,
    observation: Observation<'static>,
    subject: Subject<'static>,
    price: Option<PriceComponent>,
)
    requires
        observation.protection != Some(Protection::Protected),
        observation.retention == Some(Retention::Retained),
    ensures
        price_decision_spec(id, evidence, observation, subject, price)
            == PriceDecision::CleanupBlocked(CleanupBlock::Retained),
        savings_spec(Evaluation::Match(Match {
            id,
            evidence,
            decision: price_decision_spec(id, evidence, observation, subject, price),
        })) is None,
{
}

proof fn priced_savings_are_the_spec_amount(
    id: CheckId,
    evidence: Evidence<'static>,
    observation: Observation<'static>,
    subject: Subject<'static>,
    price: Option<PriceComponent>,
    priced: PriceComponent,
)
    requires
        price_decision_spec(id, evidence, observation, subject, price) == PriceDecision::Priced(priced),
    ensures
        amount_spec(priced.rate_minor_per_hour, priced.quantity) is Some,
        savings_spec(Evaluation::Match(Match {
            id,
            evidence,
            decision: PriceDecision::Priced(priced),
        })) == amount_spec(priced.rate_minor_per_hour, priced.quantity),
{
}

proof fn each_check_id_maps_to_its_own_policy()
    ensures
        policy_spec(CheckId::NatSustainedZeroTraffic).id == CheckId::NatSustainedZeroTraffic,
        policy_spec(CheckId::NatSustainedZeroTraffic).kind == NetworkKind::NatGateway,
        policy_spec(CheckId::NatSustainedZeroTraffic).namespace == MetricNamespace::NatGateway,
        policy_spec(CheckId::EndpointSustainedZeroTraffic).id
            == CheckId::EndpointSustainedZeroTraffic,
        policy_spec(CheckId::EndpointSustainedZeroTraffic).kind == NetworkKind::VpcEndpoint,
        policy_spec(CheckId::EndpointSustainedZeroTraffic).namespace
            == MetricNamespace::PrivateLinkEndpoints,
{
}

proof fn assessment_keeps_its_check_id(input: AssessmentInput<'static>)
    ensures
        wnetwork02::spec::assessment_spec(input).id() == input.id,
{
}

fn main() {
}

} // verus!
