#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/webs01.rs"]
mod webs01;

// These boundary refinements bind directly to the deployed EBS policy functions.
#[cfg_attr(flux, flux::sig(fn(check: webs01::CheckId) -> i128[webs01::LOOKBACK_DAYS]))]
fn production_lookback_days(check: webs01::CheckId) -> i128 {
    webs01::lookback_days(check)
}

#[cfg_attr(flux, flux::sig(fn(check: webs01::CheckId) -> i128[if check == webs01::CheckId::UnattachedVolume { webs01::UNATTACHED_STALE_DAYS } else { webs01::STALE_IOPS_STALE_DAYS }]))]
fn production_stale_threshold(check: webs01::CheckId) -> i128 {
    webs01::stale_threshold(check)
}

#[cfg_attr(flux, flux::sig(fn(check: webs01::CheckId) -> webs01::Remediation[if check == webs01::CheckId::UnattachedVolume { webs01::Remediation::DeleteVolume } else { webs01::Remediation::ReduceIopsToBaseline }]))]
fn production_remediation(check: webs01::CheckId) -> webs01::Remediation {
    webs01::remediation_for(check)
}

#[cfg_attr(flux, flux::sig(fn(scope: webs01::DependencyScope) -> bool[scope == webs01::DependencyScope::Ec2DescribeVolumes]))]
fn production_dependency_scope_is_known(scope: webs01::DependencyScope) -> bool {
    webs01::dependency_scope_is_known(scope)
}

#[cfg_attr(flux, flux::sig(fn(state: webs01::VolumeState) -> bool[state == webs01::VolumeState::Unknown]))]
fn production_unknown_state_gate(state: webs01::VolumeState) -> bool {
    webs01::volume_state_is_unknown(state)
}

#[cfg_attr(flux, flux::sig(fn(state: webs01::VolumeState) -> bool[state == webs01::VolumeState::InUse]))]
fn production_in_use_exclusion(state: webs01::VolumeState) -> bool {
    webs01::volume_state_is_in_use(state)
}

#[cfg_attr(flux, flux::sig(fn(vol: webs01::VolumeEvidence) -> bool[vol.provisioned_gib >= 0 && match vol.provisioned_iops { Some(value) => value >= 0, None => true }]))]
fn production_quantities_admissible(vol: webs01::VolumeEvidence) -> bool {
    webs01::quantities_valid(vol)
}

#[cfg_attr(flux, flux::sig(fn(quantity: i128, rate: i128) -> bool[quantity < 0 || rate < 0]))]
fn production_unattached_invalid_quantity_or_rate(quantity: i128, rate: i128) -> bool {
    webs01::flux_core::invalid_storage_inputs(quantity, rate)
}

#[cfg_attr(flux, flux::sig(fn(quantity: i128, rate: i128) -> Option<i128[quantity * rate]>[
    i128::MIN <= quantity * rate && quantity * rate <= i128::MAX
]))]
fn production_unattached_priced_component(quantity: i128, rate: i128) -> Option<i128> {
    webs01::checked_product(quantity, rate)
}

#[cfg_attr(flux, flux::sig(fn(days: i128, threshold: i128) -> bool[days >= threshold]))]
fn production_threshold_edge(days: i128, threshold: i128) -> bool {
    webs01::threshold_met(days, threshold)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn unattached_at_exact_stale_boundary() -> bool {
    production_threshold_edge(
        webs01::UNATTACHED_STALE_DAYS,
        production_stale_threshold(webs01::CheckId::UnattachedVolume),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn unattached_one_day_below_stale_boundary() -> bool {
    production_threshold_edge(
        webs01::UNATTACHED_STALE_DAYS - 1,
        production_stale_threshold(webs01::CheckId::UnattachedVolume),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn stale_iops_at_exact_stale_boundary() -> bool {
    production_threshold_edge(
        webs01::STALE_IOPS_STALE_DAYS,
        production_stale_threshold(webs01::CheckId::DetachedStaleIops),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn stale_iops_one_day_below_stale_boundary() -> bool {
    production_threshold_edge(
        webs01::STALE_IOPS_STALE_DAYS - 1,
        production_stale_threshold(webs01::CheckId::DetachedStaleIops),
    )
}

#[cfg_attr(flux, flux::sig(fn(iops: i128[iops >= 0]) -> Option<i128[iops - webs01::GP3_FREE_IOPS]>))]
fn production_gp3_iops_excess(iops: i128) -> Option<i128> {
    webs01::flux_core::stale_iops_excess(true, iops)
}

#[cfg_attr(flux, flux::sig(fn(iops: i128[iops >= 0]) -> Option<i128[iops]>))]
fn production_io1_iops_excess(iops: i128) -> Option<i128> {
    webs01::flux_core::stale_iops_excess(false, iops)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[0]>))]
fn gp3_free_baseline_has_no_priced_excess() -> Option<i128> {
    webs01::flux_core::stale_iops_excess(true, webs01::GP3_FREE_IOPS)
}

#[cfg_attr(flux, flux::sig(fn(iops: i128, rate: i128) -> bool[iops < 0 || rate < 0]))]
fn production_iops_invalid_quantity_or_rate(iops: i128, rate: i128) -> bool {
    webs01::flux_core::invalid_iops_inputs(iops, rate)
}

#[cfg_attr(flux, flux::sig(fn(iops: i128) -> bool[iops < 0]))]
fn production_negative_iops_rejected(iops: i128) -> bool {
    webs01::flux_core::negative_iops(iops)
}

#[cfg_attr(flux, flux::sig(fn(excess: i128, rate: i128) -> Option<i128[excess * rate]>[
    i128::MIN <= excess * rate && excess * rate <= i128::MAX
]))]
fn production_stale_iops_priced_component(excess: i128, rate: i128) -> Option<i128> {
    webs01::checked_product(excess, rate)
}

#[cfg_attr(flux, flux::sig(fn(volume_type: webs01::VolumeType) -> bool[
    volume_type == webs01::VolumeType::Io1
    || volume_type == webs01::VolumeType::Io2
    || volume_type == webs01::VolumeType::Gp3
]))]
fn production_provisioned_iops_eligibility(volume_type: webs01::VolumeType) -> bool {
    webs01::bills_provisioned_iops(volume_type)
}

#[cfg_attr(flux, flux::sig(fn(scaled: i128) -> Option<i128[scaled / 10_000]>[scaled % 10_000 == 0]))]
fn production_usd_micros_conversion(scaled: i128) -> Option<i128> {
    webs01::flux_core::exact_usd_micros(scaled)
}
