#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "crates/assessment/src/iac/pulumi_ingest/decision.rs"]
mod decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    use decision::{DeliveryDecision, classify_delivery, has_complete_coverage, publishes_export};

    pub fn valid_export_with_complete_inventory_is_complete() -> (result: DeliveryDecision)
        ensures result == DeliveryDecision::Complete,
    {
        classify_delivery(true, true, true, true)
    }

    pub fn failed_read_is_failed_coverage() -> (result: DeliveryDecision)
        ensures result == DeliveryDecision::Failed,
    {
        classify_delivery(true, false, false, true)
    }

    pub fn failed_parse_is_failed_coverage() -> (result: DeliveryDecision)
        ensures result == DeliveryDecision::Failed,
    {
        classify_delivery(true, true, false, true)
    }

    pub fn absent_export_is_unobserved() -> (result: DeliveryDecision)
        ensures result == DeliveryDecision::Unobserved,
    {
        classify_delivery(false, true, true, true)
    }

    pub fn valid_export_with_partial_inventory_is_partial() -> (result: DeliveryDecision)
        ensures result == DeliveryDecision::Partial,
    {
        classify_delivery(true, true, true, false)
    }

    pub fn failed_read_cannot_be_published() -> (result: bool)
        ensures result == false,
    {
        publishes_export(classify_delivery(true, false, false, true))
    }

    pub fn failed_parse_cannot_claim_complete_coverage() -> (result: bool)
        ensures result == false,
    {
        has_complete_coverage(classify_delivery(true, true, false, true))
    }

    pub fn publication_is_equivalent_to_successful_supply_and_parse(
        supplied: bool,
        read_succeeded: bool,
        parse_succeeded: bool,
        inventory_complete: bool,
    ) -> (result: bool)
        ensures result == (supplied && read_succeeded && parse_succeeded),
    {
        publishes_export(classify_delivery(supplied, read_succeeded, parse_succeeded, inventory_complete))
    }

    pub fn complete_coverage_requires_success_and_inventory(
        supplied: bool,
        read_succeeded: bool,
        parse_succeeded: bool,
        inventory_complete: bool,
    ) -> (result: bool)
        ensures result == (supplied && read_succeeded && parse_succeeded && inventory_complete),
    {
        has_complete_coverage(classify_delivery(supplied, read_succeeded, parse_succeeded, inventory_complete))
    }
}
