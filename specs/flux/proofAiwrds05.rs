#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wrds05/flux_core.rs"]
mod kernel;

#[flux::sig(fn() -> kernel::Classification[1, 1500000000])]
pub fn deployed_throughput_classification_is_priced() -> kernel::Classification {
    let evidence = kernel::DbEvidence {
        db_kind: kernel::DbKind::ProvisionedThroughput,
        allocated_gib: 1000,
        provisioned_throughput_mbps: Some(1000),
        observed_peak_throughput_mbps: Some(250),
        observed_max_used_gib: None,
        dependency_scope_proven: true,
        lookback_hours: Some(720),
    };
    let adapter_result = kernel::classify_with_rate(
        kernel::CheckId::ExcessThroughput,
        evidence,
        Some(2_000_000),
        100,
    );
    assert!(
        adapter_result
            == kernel::Classification::Priced {
                monthly_savings: 1_500_000_000
            }
    );
    kernel::classify_fields(kernel::ClassifyFieldsInput {
        check: kernel::CheckId::ExcessThroughput,
        db_kind: kernel::DbKind::ProvisionedThroughput,
        allocated_gib: 1000,
        has_provisioned: true,
        provisioned: 1000,
        has_observed: true,
        observed: 250,
        has_max_used: false,
        max_used: 0,
        dependency_scope_proven: true,
        hours_present: true,
        lookback_hours: 720,
        rate_present: true,
        rate_usd_micros: 2_000_000,
        threshold: 100,
    })
}

#[flux::sig(fn() -> kernel::Classification[1, 780000000])]
pub fn deployed_storage_classification_is_priced() -> kernel::Classification {
    kernel::classify_fields(kernel::ClassifyFieldsInput {
        check: kernel::CheckId::UnderusedStorage,
        db_kind: kernel::DbKind::GeneralPurpose,
        allocated_gib: 1000,
        has_provisioned: false,
        provisioned: 0,
        has_observed: false,
        observed: 0,
        has_max_used: true,
        max_used: 200,
        dependency_scope_proven: true,
        hours_present: true,
        lookback_hours: 720,
        rate_present: true,
        rate_usd_micros: 1_000_000,
        threshold: 100,
    })
}

#[flux::sig(fn() -> kernel::Classification[13, 0])]
pub fn missing_throughput_rate_remains_unknown() -> kernel::Classification {
    kernel::classify_fields(kernel::ClassifyFieldsInput {
        check: kernel::CheckId::ExcessThroughput,
        db_kind: kernel::DbKind::ProvisionedThroughput,
        allocated_gib: 1000,
        has_provisioned: true,
        provisioned: 1000,
        has_observed: true,
        observed: 250,
        has_max_used: false,
        max_used: 0,
        dependency_scope_proven: true,
        hours_present: true,
        lookback_hours: 720,
        rate_present: false,
        rate_usd_micros: 0,
        threshold: 100,
    })
}

#[flux::sig(fn() -> kernel::Classification[12, 0])]
pub fn missing_storage_rate_remains_unknown() -> kernel::Classification {
    kernel::classify_fields(kernel::ClassifyFieldsInput {
        check: kernel::CheckId::UnderusedStorage,
        db_kind: kernel::DbKind::GeneralPurpose,
        allocated_gib: 1000,
        has_provisioned: false,
        provisioned: 0,
        has_observed: false,
        observed: 0,
        has_max_used: true,
        max_used: 200,
        dependency_scope_proven: true,
        hours_present: true,
        lookback_hours: 720,
        rate_present: false,
        rate_usd_micros: 0,
        threshold: 100,
    })
}
#[flux::sig(fn() -> kernel::Classification[18, 0])]
pub fn missing_throughput_observation_remains_unknown() -> kernel::Classification {
    kernel::classify_fields(kernel::ClassifyFieldsInput {
        check: kernel::CheckId::ExcessThroughput,
        db_kind: kernel::DbKind::ProvisionedThroughput,
        allocated_gib: 1000,
        has_provisioned: true,
        provisioned: 1000,
        has_observed: false,
        observed: 0,
        has_max_used: false,
        max_used: 0,
        dependency_scope_proven: true,
        hours_present: true,
        lookback_hours: 720,
        rate_present: true,
        rate_usd_micros: 2,
        threshold: 100,
    })
}

#[flux::sig(fn() -> kernel::Classification[1, 100])]
pub fn threshold_at_boundary_is_priced() -> kernel::Classification {
    kernel::threshold_classification(100, 100)
}

#[flux::sig(fn() -> kernel::Classification[2, 99])]
pub fn threshold_one_below_is_not_priced() -> kernel::Classification {
    kernel::threshold_classification(99, 100)
}

#[flux::sig(fn() -> kernel::Classification[2, 0])]
pub fn zero_delta_cannot_be_priced() -> kernel::Classification {
    kernel::threshold_classification(0, 0)
}

#[flux::sig(fn() -> Option<i128[1]>[true])]
pub fn scaled_rate_converts_to_micros() -> Option<i128> {
    kernel::monthly_rate_micros(10_000)
}

#[flux::sig(fn() -> Option<i128[25000]>[true])]
pub fn larger_scaled_rate_converts_without_losing_authority() -> Option<i128> {
    kernel::monthly_rate_micros(250_000_000)
}

#[flux::sig(fn() -> Option<i128[0]>[false])]
pub fn negative_scaled_rate_is_unresolved() -> Option<i128> {
    kernel::monthly_rate_micros(-10_000)
}

#[flux::sig(fn() -> Option<i128[0]>[false])]
pub fn fractional_scaled_rate_is_unresolved() -> Option<i128> {
    kernel::monthly_rate_micros(1)
}
