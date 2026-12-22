#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#![crate_type = "lib"]

#[path = "../../crates/assessment/src/finance/gpu_sagemaker_spend/decision.rs"]
mod decision;

use vstd::prelude::*;

verus! {

fn production_classifies_ec2_gpu() -> (result: decision::ProductClass)
    ensures result == decision::ProductClass::Ec2Gpu,
{
    decision::classify_codes(1, 1)
}

fn production_classifies_sagemaker_gpu() -> (result: decision::ProductClass)
    ensures result == decision::ProductClass::SageMakerGpu,
{
    decision::classify_codes(2, 1)
}

fn production_rejects_near_miss_product_code() -> (result: decision::ProductClass)
    ensures result == decision::ProductClass::Unclassified,
{
    decision::classify_codes(1, 2)
}

fn production_rejects_unknown_service_code() -> (result: decision::ProductClass)
    ensures result == decision::ProductClass::Unclassified,
{
    decision::classify_codes(3, 1)
}

fn production_service_code_admission(service_code: u8) -> (known: bool)
    ensures known == (service_code == 1 || service_code == 2),
{
    decision::known_compute_service_code(service_code)
}

} // verus!
