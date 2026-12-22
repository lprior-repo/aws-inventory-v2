#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/finance/gpu_sagemaker_spend/decision.rs"]
mod decision;

#[cfg_attr(flux, flux::sig(fn() -> decision::ProductClass[1]))]
fn production_ec2_gpu_classification() -> decision::ProductClass {
    decision::classify_codes(1, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> decision::ProductClass[2]))]
fn production_sagemaker_gpu_classification() -> decision::ProductClass {
    decision::classify_codes(2, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> decision::ProductClass[0]))]
fn production_wrong_product_code_is_unclassified() -> decision::ProductClass {
    decision::classify_codes(1, 2)
}

#[cfg_attr(flux, flux::sig(fn() -> decision::ProductClass[0]))]
fn production_unknown_service_is_unclassified() -> decision::ProductClass {
    decision::classify_codes(3, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn production_service_code_boundary_and_near_miss() -> bool {
    decision::known_compute_service_code(1)
        && decision::known_compute_service_code(2)
        && !decision::known_compute_service_code(0)
        && !decision::known_compute_service_code(3)
}
