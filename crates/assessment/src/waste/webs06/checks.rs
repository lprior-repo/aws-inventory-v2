#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
use crate::prices::p01::{Currency, DecimalScaled, Unit, UsageQuantity, price_quantity};
#[cfg(not(inventory_verus))]
use crate::prices::p02::{PriceIndex, PriceInstant};
#[cfg(not(inventory_verus))]
use crate::prices::rate::{RateQuery, resolve_rate};
#[cfg(not(inventory_verus))]
use inventory_core::inventory::Region;
#[cfg(not(inventory_verus))]
use inventory_fleet_core::Partition;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub const MIN_FILESYSTEM_VOLUME_GIB: i128 = 500;
    pub const REQUIRED_LOOKBACK_HOURS: i128 = 720;
}
#[cfg(not(inventory_verus))]
pub const MIN_FILESYSTEM_VOLUME_GIB: i128 = 500;
#[cfg(not(inventory_verus))]
pub const REQUIRED_LOOKBACK_HOURS: i128 = 720;

macro_rules! core_types {
    ($vis:vis) => {
        #[cfg_attr(inventory_verus, verus_verify)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        $vis enum CoreReason {
            MissingObservationInterval,
            MissingUsageObservation,
            ObservationIncomplete,
            ExcludedResource,
            MissingSupportedTarget,
            UnsupportedTargetSize,
            MissingSourceRate,
            MissingTargetRate,
            InvalidRate,
            InvalidQuantity,
            ArithmeticOverflow,
        }

        #[cfg_attr(inventory_verus, verus_verify)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        $vis struct CoreInput {
            $vis legacy_check: bool,
            $vis standard_volume: bool,
            $vis gp3_volume: bool,
            $vis provisioned: i128,
            $vis lookback_hours: i128,
            $vis used: Option<i128>,
            $vis allocation: Option<i128>,
            $vis complete: bool,
            $vis magnetic: Option<i128>,
            $vis gp3: Option<i128>,
            $vis threshold: i128,
            $vis unprotected: bool,
            $vis supported_target: Option<i128>,
            $vis documented_performance: Option<bool>,
            $vis excluded: bool,
            $vis exclusions_complete: bool,
            $vis protection_observed: bool,
        }

        #[cfg_attr(inventory_verus, verus_verify)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        $vis enum CoreClassification {
            Priced(i128, bool),
            BelowThreshold(i128),
            NoFinding,
            NotAssessed(CoreReason),
            NotEligible,
        }
    };
}

#[cfg(inventory_verus)]
core_types!(pub);
#[cfg(not(inventory_verus))]
core_types!(pub(crate));

#[cfg(inventory_verus)]
verus! {
    pub open spec fn spec_core_threshold(
        delta: i128,
        _threshold: i128,
        unprotected: bool,
    ) -> CoreClassification {
        if delta > 0 {
            CoreClassification::Priced(delta, unprotected)
        } else {
            CoreClassification::BelowThreshold(delta)
        }
    }


    pub open spec fn spec_core_legacy(
        provisioned: i128,
        magnetic: Option<i128>,
        gp3: Option<i128>,
        threshold: i128,
        unprotected: bool,
    ) -> CoreClassification {
        match magnetic {
            None => CoreClassification::NotAssessed(CoreReason::MissingSourceRate),
            Some(m) => match gp3 {
                None => CoreClassification::NotAssessed(CoreReason::MissingTargetRate),
                Some(g) => {
                    if m < 0 || g < 0 {
                        CoreClassification::NotAssessed(CoreReason::InvalidRate)
                    } else if provisioned < 0 {
                        CoreClassification::NotAssessed(CoreReason::InvalidQuantity)
                    } else {
                        let gap = (m as int) - (g as int);
                        if gap > i128::MAX || gap < i128::MIN {
                            CoreClassification::NotAssessed(CoreReason::ArithmeticOverflow)
                        } else {
                            let raw = (provisioned as int) * gap;
                            if raw > i128::MAX || raw < i128::MIN {
                                CoreClassification::NotAssessed(CoreReason::ArithmeticOverflow)
                            } else {
                                let delta = super::flux_core::truncated_micros_spec(raw) as i128;
                                spec_core_threshold(delta, threshold, unprotected)
                            }
                        }
                    }
                },
            },
        }
    }

    pub open spec fn spec_core_oversized(
        provisioned: i128,
        used: Option<i128>,
        allocation: Option<i128>,
        supported_target: Option<i128>,
        complete: bool,
        rate: Option<i128>,
        threshold: i128,
        unprotected: bool,
    ) -> CoreClassification {
        match used {
            None => CoreClassification::NotAssessed(CoreReason::MissingUsageObservation),
            Some(value) => match allocation {
                None => CoreClassification::NotAssessed(CoreReason::MissingUsageObservation),
                Some(allocated) => {
                    if !complete {
                        CoreClassification::NotAssessed(CoreReason::ObservationIncomplete)
                    } else {
                        match rate {
                            None => CoreClassification::NotAssessed(CoreReason::MissingTargetRate),
                            Some(rate) if rate < 0 => CoreClassification::NotAssessed(CoreReason::InvalidRate),
                            Some(rate) => {
                                if provisioned < 0 || value < 0 || allocated < 0 {
                                    CoreClassification::NotAssessed(CoreReason::InvalidQuantity)
                                } else if provisioned < 500 {
                                    CoreClassification::NotEligible
                                } else if allocated < value {
                                    CoreClassification::NotEligible
                                } else if allocated == 0 || (value as int) * 5int > (allocated as int) {
                                    CoreClassification::NotEligible
                                } else {
                                    match supported_target {
                                        None => CoreClassification::NotAssessed(CoreReason::MissingSupportedTarget),
                                        Some(target) if target < value || target <= 0 || target > provisioned =>
                                            CoreClassification::NotAssessed(CoreReason::UnsupportedTargetSize),
                                        Some(target) => {
                                            let removable = if provisioned > target { provisioned - target } else { 0 };
                                            if removable == 0 {
                                                CoreClassification::NoFinding
                                            } else {
                                                let raw = removable * (rate as int);
                                                if raw > i128::MAX || raw < i128::MIN {
                                                    CoreClassification::NotAssessed(CoreReason::ArithmeticOverflow)
                                                } else {
                                                    let delta = super::flux_core::truncated_micros_spec(raw) as i128;
                                                    spec_core_threshold(delta, threshold, unprotected)
                                                }
                                            }
                                        },
                                    }
                                }
                            }
                        }
                    }
                },
            },
        }
    }

    pub open spec fn spec_classify_core(
        legacy_check: bool,
        standard_volume: bool,
        gp3_volume: bool,
        provisioned: i128,
        lookback_hours: i128,
        used: Option<i128>,
        allocation: Option<i128>,
        supported_target: Option<i128>,
        documented_performance: Option<bool>,
        excluded: bool,
        exclusions_complete: bool,
        complete: bool,
        magnetic: Option<i128>,
        gp3: Option<i128>,
        threshold: i128,
        unprotected: bool,
        protection_observed: bool,
    ) -> CoreClassification {
        #[cfg(inventory_verus)]
        let exclusions_admissible = exclusions_complete && !excluded;
        #[cfg(not(inventory_verus))]
        let exclusions_admissible = super::flux_core::exclusion_evidence_admissible(exclusions_complete, excluded);
        if (legacy_check && !standard_volume) || (!legacy_check && !gp3_volume) {
            CoreClassification::NotEligible
        } else if !protection_observed {
            CoreClassification::NotAssessed(CoreReason::ObservationIncomplete)
        } else if !exclusions_admissible {
            if exclusions_complete {
                CoreClassification::NotEligible
            } else {
                CoreClassification::NotAssessed(CoreReason::ExcludedResource)
            }
        } else if !unprotected {
            CoreClassification::NotEligible
        } else if legacy_check {
            match documented_performance {
                None => CoreClassification::NotAssessed(CoreReason::ObservationIncomplete),
                Some(false) => {
                    CoreClassification::NotEligible
                },
                Some(true) => spec_core_legacy(provisioned, magnetic, gp3, threshold, unprotected),
            }
        } else if lookback_hours != REQUIRED_LOOKBACK_HOURS {
            CoreClassification::NotAssessed(CoreReason::MissingObservationInterval)
        } else {
            spec_core_oversized(provisioned, used, allocation, supported_target, complete, gp3, threshold, unprotected)
        }
    }

    pub open spec fn spec_public_classification(result: CoreClassification) -> Classification {
        match result {
            CoreClassification::Priced(amount, unprotected) => Classification::Priced {
                monthly_savings: amount,
                guidance: if unprotected { Guidance::Actionable } else { Guidance::Blocked },
            },
            CoreClassification::BelowThreshold(delta) => Classification::BelowThreshold { delta },
            CoreClassification::NoFinding =>
                Classification::NoFinding(NoFindingReason::NoRemovableCapacity),
            CoreClassification::NotAssessed(reason) => Classification::NotAssessed(match reason {
                CoreReason::MissingObservationInterval =>
                    NotAssessedReason::MissingObservationInterval,
                CoreReason::MissingUsageObservation => NotAssessedReason::MissingUsageObservation,
                CoreReason::MissingSupportedTarget => NotAssessedReason::MissingSupportedTarget,
                CoreReason::UnsupportedTargetSize => NotAssessedReason::UnsupportedTargetSize,
                CoreReason::ExcludedResource => NotAssessedReason::ExcludedResource,
                CoreReason::ObservationIncomplete => NotAssessedReason::ObservationIncomplete,
                CoreReason::MissingSourceRate => NotAssessedReason::MissingSourceRate,
                CoreReason::MissingTargetRate => NotAssessedReason::MissingTargetRate,
                CoreReason::InvalidRate => NotAssessedReason::InvalidRate,
                CoreReason::InvalidQuantity => NotAssessedReason::InvalidQuantity,
                CoreReason::ArithmeticOverflow => NotAssessedReason::ArithmeticOverflow,
            }),
            CoreClassification::NotEligible => Classification::NotEligible,
        }
    }
}

macro_rules! verified_classification_items {
    ($($item:item)*) => {
        #[cfg(inventory_verus)]
        verus! { $($item)* }
        $(
            #[cfg(not(inventory_verus))]
            $item
        )*
    };
}

verified_classification_items! {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == spec_core_threshold(delta, _threshold, unprotected),
    ))]
    fn core_threshold(delta: i128, _threshold: i128, unprotected: bool) -> CoreClassification {
        #[cfg(inventory_verus)]
        reveal(spec_core_threshold);
        let reached = super::flux_core::threshold_reached(delta, _threshold);
        let result = if reached {
            CoreClassification::Priced(delta, unprotected)
        } else {
            CoreClassification::BelowThreshold(delta)
        };
        #[cfg(inventory_verus)]
        assert(reached == (delta > 0));
        result
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == spec_core_legacy(provisioned, magnetic, gp3, threshold, unprotected),
    ))]
    fn core_legacy(
        provisioned: i128,
        magnetic: Option<i128>,
        gp3: Option<i128>,
        threshold: i128,
        unprotected: bool,
    ) -> CoreClassification {
        #[cfg(inventory_verus)]
        reveal(spec_core_legacy);
        let magnetic_rate = match magnetic {
            Some(rate) => rate,
            None => {
                #[cfg(inventory_verus)]
                assert(spec_core_legacy(provisioned, magnetic, gp3, threshold, unprotected)
                    == CoreClassification::NotAssessed(CoreReason::MissingSourceRate));
                return CoreClassification::NotAssessed(CoreReason::MissingSourceRate);
            },
        };
        let gp3_rate = match gp3 {
            Some(rate) => rate,
            None => {
                #[cfg(inventory_verus)]
                assert(spec_core_legacy(provisioned, magnetic, gp3, threshold, unprotected)
                    == CoreClassification::NotAssessed(CoreReason::MissingTargetRate));
                return CoreClassification::NotAssessed(CoreReason::MissingTargetRate);
            },
        };
        #[cfg(inventory_verus)]
        assert(magnetic.is_some() && gp3.is_some());
        if !super::flux_core::rate_admissible(magnetic_rate) {
            #[cfg(inventory_verus)]
            assert(spec_core_legacy(provisioned, magnetic, gp3, threshold, unprotected)
                == CoreClassification::NotAssessed(CoreReason::InvalidRate));
            return CoreClassification::NotAssessed(CoreReason::InvalidRate);
        }
        if !super::flux_core::rate_admissible(gp3_rate) {
            #[cfg(inventory_verus)]
            assert(spec_core_legacy(provisioned, magnetic, gp3, threshold, unprotected)
                == CoreClassification::NotAssessed(CoreReason::InvalidRate));
            return CoreClassification::NotAssessed(CoreReason::InvalidRate);
        }
        if !super::flux_core::quantity_admissible(provisioned) {
            #[cfg(inventory_verus)]
            assert(spec_core_legacy(provisioned, magnetic, gp3, threshold, unprotected)
                == CoreClassification::NotAssessed(CoreReason::InvalidQuantity));
            return CoreClassification::NotAssessed(CoreReason::InvalidQuantity);
        }
        let gap = match super::flux_core::checked_rate_gap(magnetic_rate, gp3_rate) {
            Some(gap) => gap,
            None => {
                #[cfg(inventory_verus)]
                assert(spec_core_legacy(provisioned, magnetic, gp3, threshold, unprotected)
                    == CoreClassification::NotAssessed(CoreReason::ArithmeticOverflow));
                return CoreClassification::NotAssessed(CoreReason::ArithmeticOverflow);
            },
        };
        match super::flux_core::checked_monthly_delta(provisioned, gap) {
            Some(raw) => core_threshold(
                super::flux_core::truncated_micros(raw),
                threshold,
                unprotected,
            ),
            None => {
                #[cfg(inventory_verus)]
                assert(spec_core_legacy(provisioned, magnetic, gp3, threshold, unprotected)
                    == CoreClassification::NotAssessed(CoreReason::ArithmeticOverflow));
                CoreClassification::NotAssessed(CoreReason::ArithmeticOverflow)
            },
        }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == spec_core_oversized(provisioned, filesystem.0, filesystem.1, filesystem.2, complete, rate, threshold, unprotected),
    ))]
    fn core_oversized(
        provisioned: i128,
        filesystem: (Option<i128>, Option<i128>, Option<i128>),
        complete: bool,
        rate: Option<i128>,
        threshold: i128,
        unprotected: bool,
    ) -> CoreClassification {
        let (used, allocation, supported_target) = filesystem;
        #[cfg(inventory_verus)]
        reveal(spec_core_oversized);
        let used_gib = match used {
            Some(present_used) => present_used,
            None => {
                #[cfg(inventory_verus)]
                assert(spec_core_oversized(provisioned, used, allocation, supported_target, complete, rate, threshold, unprotected)
                    == CoreClassification::NotAssessed(CoreReason::MissingUsageObservation));
                return CoreClassification::NotAssessed(CoreReason::MissingUsageObservation);
            },
        };
        let allocation_gib = match allocation {
            Some(present_allocation) => present_allocation,
            None => return CoreClassification::NotAssessed(CoreReason::MissingUsageObservation),
        };
        if !complete {
            #[cfg(inventory_verus)]
            assert(spec_core_oversized(provisioned, used, allocation, supported_target, complete, rate, threshold, unprotected)
                == CoreClassification::NotAssessed(CoreReason::ObservationIncomplete));
            return CoreClassification::NotAssessed(CoreReason::ObservationIncomplete);
        }
        let target_rate = match rate {
            Some(present_rate) => present_rate,
            None => {
                #[cfg(inventory_verus)]
                assert(spec_core_oversized(provisioned, used, allocation, supported_target, complete, rate, threshold, unprotected)
                    == CoreClassification::NotAssessed(CoreReason::MissingTargetRate));
                return CoreClassification::NotAssessed(CoreReason::MissingTargetRate);
            },
        };
        #[cfg(inventory_verus)]
        assert(used.is_some() && rate.is_some());
        if !super::flux_core::rate_admissible(target_rate) {
            #[cfg(inventory_verus)]
            assert(spec_core_oversized(provisioned, used, allocation, supported_target, complete, rate, threshold, unprotected)
                == CoreClassification::NotAssessed(CoreReason::InvalidRate));
            return CoreClassification::NotAssessed(CoreReason::InvalidRate);
        }
        if !super::flux_core::quantity_admissible(provisioned)
            || !super::flux_core::quantity_admissible(used_gib)
            || !super::flux_core::quantity_admissible(allocation_gib)
        {
            #[cfg(inventory_verus)]
            assert(spec_core_oversized(provisioned, used, allocation, supported_target, complete, rate, threshold, unprotected)
                == CoreClassification::NotAssessed(CoreReason::InvalidQuantity));
            return CoreClassification::NotAssessed(CoreReason::InvalidQuantity);
        }
        if provisioned < MIN_FILESYSTEM_VOLUME_GIB {
            return CoreClassification::NotEligible;
        }
        #[cfg(inventory_verus)]
        assert(provisioned >= MIN_FILESYSTEM_VOLUME_GIB && used_gib >= 0 && allocation_gib >= 0);
        if allocation_gib < used_gib
            || (allocation_gib == 0)
            || !super::flux_core::filesystem_utilization_admissible(used_gib, allocation_gib, provisioned)
        {
            return CoreClassification::NotEligible;
        }
        let target = match supported_target {
            Some(target) if target >= used_gib && target <= provisioned && target > 0 => target,
            Some(_) => return CoreClassification::NotAssessed(CoreReason::UnsupportedTargetSize),
            None => return CoreClassification::NotAssessed(CoreReason::MissingSupportedTarget),
        };
        #[cfg(inventory_verus)]
        assert(provisioned >= 0 && target >= 0);
        if target == provisioned {
            #[cfg(inventory_verus)]
            assert(spec_core_oversized(provisioned, used, allocation, supported_target, complete, rate, threshold, unprotected)
                == CoreClassification::NoFinding);
            return CoreClassification::NoFinding;
        }
        let removable = match super::flux_core::oversized_removable(provisioned, target) {
            Some(removable) => removable,
            None => return CoreClassification::NotAssessed(CoreReason::ArithmeticOverflow),
        };
        #[cfg(inventory_verus)]
        assert(removable == if provisioned > target { provisioned - target } else { 0 });
        if removable == 0 {
            #[cfg(inventory_verus)]
            assert(spec_core_oversized(provisioned, used, allocation, supported_target, complete, rate, threshold, unprotected)
                == CoreClassification::NoFinding);
            return CoreClassification::NoFinding;
        }
        match super::flux_core::checked_monthly_delta(removable, target_rate) {
            Some(raw) => core_threshold(
                super::flux_core::truncated_micros(raw),
                threshold,
                unprotected,
            ),
            None => {
                #[cfg(inventory_verus)]
                assert(spec_core_oversized(provisioned, used, allocation, supported_target, complete, rate, threshold, unprotected)
                    == CoreClassification::NotAssessed(CoreReason::ArithmeticOverflow));
                CoreClassification::NotAssessed(CoreReason::ArithmeticOverflow)
            },
        }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == spec_classify_core(
            input.legacy_check,
            input.standard_volume,
            input.gp3_volume,
            input.provisioned,
            input.lookback_hours,
            input.used,
            input.allocation,
            input.supported_target,
            input.documented_performance,
            input.excluded,
            input.exclusions_complete,
            input.complete,
            input.magnetic,
            input.gp3,
            input.threshold,
            input.unprotected,
            input.protection_observed,
        ),
    ))]
    pub(crate) fn classify_core(input: CoreInput) -> CoreClassification {
        let CoreInput {
            legacy_check,
            standard_volume,
            gp3_volume,
            provisioned,
            lookback_hours,
            used,
            allocation,
            supported_target,
            documented_performance,
            excluded,
            exclusions_complete,
            protection_observed,
            complete,
            magnetic,
            gp3,
            threshold,
            unprotected,
        } = input;
        #[cfg(inventory_verus)]
        reveal(spec_classify_core);
        let eligible = super::flux_core::check_volume_admissible(
            legacy_check,
            standard_volume,
            gp3_volume,
        );
        #[cfg(inventory_verus)]
        assert(eligible == ((legacy_check && standard_volume) || (!legacy_check && gp3_volume)));
        if !eligible {
            #[cfg(inventory_verus)]
            assert(spec_classify_core(
                legacy_check,
                standard_volume,
                gp3_volume,
                provisioned,
                lookback_hours,
                used,
                allocation,
                supported_target,
                documented_performance,
                excluded,
                exclusions_complete,
                complete,
                magnetic,
                gp3,
                threshold,
                unprotected,
                protection_observed,
            ) == CoreClassification::NotEligible);
            return CoreClassification::NotEligible;
        }
        if !protection_observed {
            return CoreClassification::NotAssessed(CoreReason::ObservationIncomplete);
        }
        if !(exclusions_complete && !excluded) {
            return if exclusions_complete {
                CoreClassification::NotEligible
            } else {
                CoreClassification::NotAssessed(CoreReason::ExcludedResource)
            };
        }
        if !unprotected {
            return CoreClassification::NotEligible;
        }
        if legacy_check {
            match documented_performance {
                None => return CoreClassification::NotAssessed(CoreReason::ObservationIncomplete),
                Some(false) => return CoreClassification::NotEligible,
                Some(true) => {}
            }
        } else if lookback_hours != REQUIRED_LOOKBACK_HOURS {
            return CoreClassification::NotAssessed(CoreReason::MissingObservationInterval);
        }
        let result = if legacy_check {
            core_legacy(provisioned, magnetic, gp3, threshold, unprotected)
        } else {
            core_oversized(provisioned, (used, allocation, supported_target), complete, gp3, threshold, unprotected)
        };
        #[cfg(inventory_verus)]
        assert(result == spec_classify_core(
            legacy_check,
            standard_volume,
            gp3_volume,
            provisioned,
            lookback_hours,
            used,
            allocation,
            supported_target,
            documented_performance,
            excluded,
            exclusions_complete,
            complete,
            magnetic,
            gp3,
            threshold,
            unprotected,
            protection_observed,
        ));
        result
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CheckId {
    LegacyMagneticRateGap,
    OversizedFilesystem,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl CheckId {
    pub(crate) fn from_rule_id(rule_id: &[u8]) -> Option<Self> {
        [Self::LegacyMagneticRateGap, Self::OversizedFilesystem]
            .into_iter()
            .find(|check| check.as_str().as_bytes() == rule_id)
    }

    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::LegacyMagneticRateGap => "ebs.legacy_magnetic_rate_gap",
            CheckId::OversizedFilesystem => "ebs.oversized_filesystem_guest",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeType {
    Standard,
    Gp2,
    Gp3,
    Io1,
    Io2,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VolumeId(pub i128);

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FilesystemObservation {
    pub used_gib: i128,
    pub allocated_gib: i128,
    pub window_complete: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protection {
    Unprotected,
    DeletionProtected,
    Retained,
    Unobserved,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VolumeEvidence {
    pub volume_id: VolumeId,
    pub volume_type: VolumeType,
    pub provisioned_gib: i128,
    pub guest_filesystem: Option<FilesystemObservation>,
    pub supported_target_gib: Option<i128>,
    pub documented_performance: Option<bool>,
    pub attached: Option<bool>,
    pub mounted: Option<bool>,
    pub in_ami_chain: Option<bool>,
    pub stopped_recovery_asset: Option<bool>,
    pub kubernetes_claim: Option<bool>,
    pub compliance_retention: Option<bool>,
    pub lookback_hours: i128,
    pub protection: Protection,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EbsRates {
    magnetic_per_gib_month_scaled: Option<i128>,
    gp3_per_gib_month_scaled: Option<i128>,
}

#[cfg(inventory_verus)]
verus! {
    pub closed spec fn spec_ebs_magnetic_rate_scaled(rates: EbsRates) -> Option<i128> {
        rates.magnetic_per_gib_month_scaled
    }

    pub closed spec fn spec_ebs_gp3_rate_scaled(rates: EbsRates) -> Option<i128> {
        rates.gp3_per_gib_month_scaled
    }

    pub fn proof_rates_all() -> (rates: EbsRates)
        ensures
            spec_ebs_magnetic_rate_scaled(rates) == Some(100_000i128),
            spec_ebs_gp3_rate_scaled(rates) == Some(80_000i128),
    {
        let rates = EbsRates {
            magnetic_per_gib_month_scaled: Some(100_000i128),
            gp3_per_gib_month_scaled: Some(80_000i128),
        };
        assert(rates.magnetic_per_gib_month_scaled == Some(100_000i128));
        assert(rates.gp3_per_gib_month_scaled == Some(80_000i128));
        reveal(spec_ebs_magnetic_rate_scaled);
        reveal(spec_ebs_gp3_rate_scaled);
        rates
    }

    pub fn proof_rates_without_magnetic() -> (rates: EbsRates)
        ensures
            spec_ebs_magnetic_rate_scaled(rates) == None,
            spec_ebs_gp3_rate_scaled(rates) == Some(80_000i128),
    {
        let rates = EbsRates {
            magnetic_per_gib_month_scaled: None,
            gp3_per_gib_month_scaled: Some(80_000i128),
        };
        assert(rates.magnetic_per_gib_month_scaled == None);
        assert(rates.gp3_per_gib_month_scaled == Some(80_000i128));
        reveal(spec_ebs_magnetic_rate_scaled);
        reveal(spec_ebs_gp3_rate_scaled);
        rates
    }

    pub fn proof_rates_with_values(magnetic: i128, gp3: i128) -> (rates: EbsRates)
        ensures
            spec_ebs_magnetic_rate_scaled(rates) == Some(magnetic),
            spec_ebs_gp3_rate_scaled(rates) == Some(gp3),
    {
        let rates = EbsRates {
            magnetic_per_gib_month_scaled: Some(magnetic),
            gp3_per_gib_month_scaled: Some(gp3),
        };
        assert(rates.magnetic_per_gib_month_scaled == Some(magnetic));
        assert(rates.gp3_per_gib_month_scaled == Some(gp3));
        reveal(spec_ebs_magnetic_rate_scaled);
        reveal(spec_ebs_gp3_rate_scaled);
        rates
    }
}

#[cfg(not(inventory_verus))]
impl EbsRates {
    #[must_use]
    pub fn from_price_index(index: &PriceIndex, region: &Region, at: PriceInstant) -> Self {
        let source = resolve_gib_month_rate_scaled(index, region, at, Currency::USD, "standard");
        let target = resolve_gib_month_rate_scaled(index, region, at, Currency::USD, "gp3");
        Self {
            magnetic_per_gib_month_scaled: source,
            gp3_per_gib_month_scaled: target,
        }
    }

    #[must_use]
    pub fn supports(&self, check: CheckId) -> bool {
        match check {
            CheckId::LegacyMagneticRateGap => {
                self.magnetic_per_gib_month_scaled.is_some()
                    && self.gp3_per_gib_month_scaled.is_some()
            }
            CheckId::OversizedFilesystem => self.gp3_per_gib_month_scaled.is_some(),
        }
    }
}

#[cfg(all(not(inventory_verus), any(test, kani)))]
impl EbsRates {
    #[cfg(any(test, inventory_verus))]
    pub(crate) const fn without_magnetic_rate() -> Self {
        Self {
            magnetic_per_gib_month_scaled: None,
            gp3_per_gib_month_scaled: Some(80_000),
        }
    }

    #[cfg(test)]
    pub(crate) const fn without_gp3_rate() -> Self {
        Self {
            magnetic_per_gib_month_scaled: Some(100_000),
            gp3_per_gib_month_scaled: None,
        }
    }
    #[must_use]
    pub const fn fully_proven() -> Self {
        Self {
            magnetic_per_gib_month_scaled: Some(100_000),
            gp3_per_gib_month_scaled: Some(80_000),
        }
    }

    #[cfg(any(test, inventory_verus))]
    pub(crate) const fn with_rates(magnetic: i128, gp3: i128) -> Self {
        Self {
            magnetic_per_gib_month_scaled: Some(magnetic),
            gp3_per_gib_month_scaled: Some(gp3),
        }
    }
}

#[cfg(not(inventory_verus))]
fn resolve_gib_month_rate_scaled(
    index: &PriceIndex,
    region: &Region,
    at: PriceInstant,
    currency: Currency,
    volume_api_name: &str,
) -> Option<i128> {
    if index.region() != region || index.partition() != Partition::Aws {
        return None;
    }
    let usage_type = match volume_api_name {
        "standard" => "EBS:VolumeUsage",
        "gp3" => "EBS:VolumeUsage.gp3",
        _ => return None,
    };
    let query = OfferQuery {
        region,
        at,
        currency,
        usage_type,
        volume_api_name,
    };
    let mut selected: Option<(&crate::prices::p02::SkuOffer, &str)> = None;
    for offer in index.products() {
        if !select_offer_rate(&mut selected, offer, &query) {
            return None;
        }
    }
    let (offer, dimension_code) = selected?;
    let dimensions = [
        ("regionCode", region.as_str()),
        ("servicecode", "AmazonEC2"),
        ("usagetype", usage_type),
        ("volumeApiName", volume_api_name),
    ];
    let resolved = resolve_rate(
        index,
        RateQuery {
            region,
            sku: offer.sku(),
            dimensions: &dimensions,
            term_type: "OnDemand",
            dimension_code,
            currency,
            at,
            tier: 0,
        },
    )
    .ok()?;
    let rate = resolved.rate().as_rate()?;
    if rate.unit() != Unit::GBMonth || rate.amount().currency() != Currency::USD {
        return None;
    }
    let one_gib_month =
        UsageQuantity::new(Unit::GBMonth, DecimalScaled::from_scaled(10_000_000_000)).ok()?;
    let amount = price_quantity(rate, one_gib_month)
        .ok()?
        .amount()
        .scaled_units();
    (amount >= 0).then_some(amount)
}

#[cfg(not(inventory_verus))]
struct OfferQuery<'a> {
    region: &'a Region,
    at: PriceInstant,
    currency: Currency,
    usage_type: &'a str,
    volume_api_name: &'a str,
}

#[cfg(not(inventory_verus))]
fn select_offer_rate<'a>(
    selected: &mut Option<(&'a crate::prices::p02::SkuOffer, &'a str)>,
    offer: &'a crate::prices::p02::SkuOffer,
    query: &OfferQuery<'_>,
) -> bool {
    match first_gb_month_rate_code(offer, query) {
        OfferRate::Skip => true,
        OfferRate::Abort => false,
        OfferRate::Found(rate_code) => selected.replace((offer, rate_code)).is_none(),
    }
}

#[cfg(not(inventory_verus))]
enum OfferRate<'a> {
    Skip,
    Abort,
    Found(&'a str),
}

#[cfg(not(inventory_verus))]
fn first_gb_month_rate_code<'a>(
    offer: &'a crate::prices::p02::SkuOffer,
    query: &OfferQuery<'_>,
) -> OfferRate<'a> {
    let attributes = offer.dimensions();
    let matches = [
        ("regionCode", query.region.as_str()),
        ("servicecode", "AmazonEC2"),
        ("usagetype", query.usage_type),
        ("volumeApiName", query.volume_api_name),
    ]
    .iter()
    .all(|(key, value)| attributes.iter().any(|(k, v)| k == key && v == value));
    if !matches {
        return OfferRate::Skip;
    }
    let mut rate_code = None;
    for rate in offer.rates() {
        let Some(typed) = rate.as_rate() else {
            continue;
        };
        if rate.term_type() != "OnDemand"
            || typed.unit() != Unit::GBMonth
            || typed.amount().currency() != query.currency
            || !rate.effective_interval().contains_instant(query.at)
        {
            continue;
        }
        if rate.begin_range() != "0" || rate.end_range() != "Inf" {
            continue;
        }
        if rate_code.replace(rate.dimension_code()).is_some() {
            return OfferRate::Abort;
        }
    }
    match rate_code {
        Some(code) => OfferRate::Found(code),
        None => OfferRate::Skip,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidRate,
    MissingSourceRate,
    MissingTargetRate,
    MissingUsageObservation,
    ObservationIncomplete,
    MissingObservationInterval,
    ExcludedResource,
    MissingSupportedTarget,
    UnsupportedTargetSize,
    ArithmeticOverflow,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoFindingReason {
    NoRemovableCapacity,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guidance {
    Actionable,
    Blocked,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced {
        monthly_savings: i128,
        guidance: Guidance,
    },
    BelowThreshold {
        delta: i128,
    },
    NoFinding(NoFindingReason),
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finding {
    pub volume_id: VolumeId,
    pub check_id: CheckId,
    pub classification: Classification,
    pub priced_monthly: Option<i128>,
    pub unpriced_reason: Option<NotAssessedReason>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[must_use]
pub fn guidance_for(protection: Protection) -> Guidance {
    match protection {
        Protection::Unprotected => Guidance::Actionable,
        Protection::DeletionProtected | Protection::Retained | Protection::Unobserved => {
            Guidance::Blocked
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(public_result => ensures
    public_result == match result {
        CoreClassification::Priced(amount, unprotected) => Classification::Priced {
            monthly_savings: amount,
            guidance: if unprotected {
                Guidance::Actionable
            } else {
                Guidance::Blocked
            },
        },
        CoreClassification::BelowThreshold(delta) => Classification::BelowThreshold { delta },
        CoreClassification::NoFinding =>
            Classification::NoFinding(NoFindingReason::NoRemovableCapacity),
        CoreClassification::NotAssessed(reason) => Classification::NotAssessed(match reason {
            CoreReason::MissingObservationInterval =>
                NotAssessedReason::MissingObservationInterval,
            CoreReason::MissingUsageObservation => NotAssessedReason::MissingUsageObservation,
            CoreReason::ExcludedResource => NotAssessedReason::ExcludedResource,
            CoreReason::MissingSupportedTarget => NotAssessedReason::MissingSupportedTarget,
            CoreReason::UnsupportedTargetSize => NotAssessedReason::UnsupportedTargetSize,
            CoreReason::ObservationIncomplete => NotAssessedReason::ObservationIncomplete,
            CoreReason::MissingSourceRate => NotAssessedReason::MissingSourceRate,
            CoreReason::MissingTargetRate => NotAssessedReason::MissingTargetRate,
            CoreReason::InvalidRate => NotAssessedReason::InvalidRate,
            CoreReason::InvalidQuantity => NotAssessedReason::InvalidQuantity,
            CoreReason::ArithmeticOverflow => NotAssessedReason::ArithmeticOverflow,
        }),
        CoreClassification::NotEligible => Classification::NotEligible,
    },
))]
fn public_classification(result: CoreClassification) -> Classification {
    match result {
        CoreClassification::Priced(amount, unprotected) => Classification::Priced {
            monthly_savings: amount,
            guidance: if unprotected {
                Guidance::Actionable
            } else {
                Guidance::Blocked
            },
        },
        CoreClassification::BelowThreshold(delta) => Classification::BelowThreshold { delta },
        CoreClassification::NoFinding => {
            Classification::NoFinding(NoFindingReason::NoRemovableCapacity)
        }
        CoreClassification::NotAssessed(reason) => Classification::NotAssessed(match reason {
            CoreReason::MissingObservationInterval => NotAssessedReason::MissingObservationInterval,
            CoreReason::MissingUsageObservation => NotAssessedReason::MissingUsageObservation,
            CoreReason::MissingSupportedTarget => NotAssessedReason::MissingSupportedTarget,
            CoreReason::UnsupportedTargetSize => NotAssessedReason::UnsupportedTargetSize,
            CoreReason::ExcludedResource => NotAssessedReason::ExcludedResource,
            CoreReason::ObservationIncomplete => NotAssessedReason::ObservationIncomplete,
            CoreReason::MissingSourceRate => NotAssessedReason::MissingSourceRate,
            CoreReason::MissingTargetRate => NotAssessedReason::MissingTargetRate,
            CoreReason::InvalidRate => NotAssessedReason::InvalidRate,
            CoreReason::InvalidQuantity => NotAssessedReason::InvalidQuantity,
            CoreReason::ArithmeticOverflow => NotAssessedReason::ArithmeticOverflow,
        }),
        CoreClassification::NotEligible => Classification::NotEligible,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if delta > 0 {
        Classification::Priced {
            monthly_savings: delta,
            guidance,
        }
    } else {
        Classification::BelowThreshold { delta }
    },
))]
#[must_use]
pub fn threshold_classification(
    delta: i128,
    _threshold: i128,
    guidance: Guidance,
) -> Classification {
    if delta > 0 {
        Classification::Priced {
            monthly_savings: delta,
            guidance,
        }
    } else {
        Classification::BelowThreshold { delta }
    }
}

verified_classification_items! {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == spec_public_classification(spec_classify_core(
            match check {
                CheckId::LegacyMagneticRateGap => true,
                CheckId::OversizedFilesystem => false,
            },
            match vol.volume_type {
                VolumeType::Standard => true,
                _ => false,
            },
            match vol.volume_type {
                VolumeType::Gp3 => true,
                _ => false,
            },
            vol.provisioned_gib,
            vol.lookback_hours,
            match vol.guest_filesystem {
                Some(observation) => Some(observation.used_gib),
                None => None,
            },
            match vol.guest_filesystem {
                Some(observation) => Some(observation.allocated_gib),
                None => None,
            },
            vol.supported_target_gib,
            vol.documented_performance,
            matches!(vol.attached, Some(true))
                || matches!(vol.mounted, Some(true))
                || matches!(vol.in_ami_chain, Some(true))
                || matches!(vol.stopped_recovery_asset, Some(true))
                || matches!(vol.kubernetes_claim, Some(true))
                || matches!(vol.compliance_retention, Some(true)),
            vol.attached.is_some()
                && vol.mounted.is_some()
                && vol.in_ami_chain.is_some()
                && vol.stopped_recovery_asset.is_some()
                && vol.kubernetes_claim.is_some()
                && vol.compliance_retention.is_some(),
            match vol.guest_filesystem {
                Some(observation) => observation.window_complete,
                None => false,
            },
            spec_ebs_magnetic_rate_scaled(rates),
            spec_ebs_gp3_rate_scaled(rates),
            threshold,
            match vol.protection {
                Protection::Unprotected => true,
                _ => false,
            },
            !matches!(vol.protection, Protection::Unobserved),
        )),
    ))]
    #[must_use]
    pub fn classify(
        check: CheckId,
        vol: VolumeEvidence,
        rates: EbsRates,
        threshold: i128,
    ) -> Classification {
        let (guest, allocation, complete) = match vol.guest_filesystem {
            Some(observation) => (
                Some(observation.used_gib),
                Some(observation.allocated_gib),
                observation.window_complete,
            ),
            None => (None, None, false),
        };
    let legacy = match check {
        CheckId::LegacyMagneticRateGap => true,
        CheckId::OversizedFilesystem => false,
    };
    let standard = matches!(vol.volume_type, VolumeType::Standard);
    let gp3_volume = matches!(vol.volume_type, VolumeType::Gp3);
    let unprotected = matches!(vol.protection, Protection::Unprotected);
    let input = CoreInput {
        legacy_check: legacy,
        standard_volume: standard,
        gp3_volume,
        provisioned: vol.provisioned_gib,
        lookback_hours: vol.lookback_hours,
            used: guest,
            allocation,
            complete,
            magnetic: rates.magnetic_per_gib_month_scaled,
        gp3: rates.gp3_per_gib_month_scaled,
        threshold,
        unprotected,
        supported_target: vol.supported_target_gib,
        documented_performance: vol.documented_performance,
        excluded: matches!(vol.attached, Some(true))
            || matches!(vol.mounted, Some(true))
            || matches!(vol.in_ami_chain, Some(true))
            || matches!(vol.stopped_recovery_asset, Some(true))
            || matches!(vol.kubernetes_claim, Some(true))
            || matches!(vol.compliance_retention, Some(true)),
        exclusions_complete: vol.attached.is_some()
            && vol.mounted.is_some()
            && vol.in_ami_chain.is_some()
            && vol.stopped_recovery_asset.is_some()
            && vol.kubernetes_claim.is_some()
            && vol.compliance_retention.is_some(),
        protection_observed: !matches!(vol.protection, Protection::Unobserved),
    };
    let core = classify_core(input);
    let result = public_classification(core);
    #[cfg(inventory_verus)]
    {
        reveal(spec_public_classification);
        assert(input.legacy_check == (match check {
            CheckId::LegacyMagneticRateGap => true,
            CheckId::OversizedFilesystem => false,
        }));
        assert(input.standard_volume == matches!(vol.volume_type, VolumeType::Standard));
        assert(input.gp3_volume == matches!(vol.volume_type, VolumeType::Gp3));
        assert(input.provisioned == vol.provisioned_gib);
        assert(input.lookback_hours == vol.lookback_hours);
        assert(input.used == guest);
        assert(input.allocation == allocation);
        assert(guest == match vol.guest_filesystem {
            Some(observation) => Some(observation.used_gib),
            None => None,
        });
        assert(input.complete == match vol.guest_filesystem {
            Some(observation) => observation.window_complete,
            None => false,
        });
        assert(input.magnetic == rates.magnetic_per_gib_month_scaled);
        assert(input.gp3 == rates.gp3_per_gib_month_scaled);
        assert(input.threshold == threshold);
        assert(input.unprotected == match vol.protection {
            Protection::Unprotected => true,
            _ => false,
        });
        assert(core == spec_classify_core(
            input.legacy_check,
            input.standard_volume,
            input.gp3_volume,
            input.provisioned,
            input.lookback_hours,
            input.used,
            input.allocation,
            input.supported_target,
            input.documented_performance,
            input.excluded,
            input.exclusions_complete,
            input.complete,
            input.magnetic,
            input.gp3,
            input.threshold,
            input.unprotected,
            input.protection_observed,
        ));
        assert(result == spec_public_classification(core));
    }
    result
    }
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn finding_for(
    check: CheckId,
    vol: VolumeEvidence,
    rates: EbsRates,
    threshold: i128,
) -> Finding {
    let classification = classify(check, vol, rates, threshold);
    let (priced_monthly, unpriced_reason) = match classification {
        Classification::Priced {
            monthly_savings, ..
        } => (Some(monthly_savings), None),
        Classification::NotAssessed(reason) => (None, Some(reason)),
        Classification::BelowThreshold { .. }
        | Classification::NoFinding(_)
        | Classification::NotEligible => (None, None),
    };
    Finding {
        volume_id: vol.volume_id,
        check_id: check,
        classification,
        priced_monthly,
        unpriced_reason,
    }
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn evaluate_webs06(
    volumes: &[VolumeEvidence],
    rates: EbsRates,
    threshold: i128,
) -> Vec<Finding> {
    let mut items: Vec<Finding> = Vec::new();
    let mut seen: Vec<(i128, CheckId)> = Vec::new();
    for vol in volumes {
        if has_conflicting_duplicate(volumes, vol) {
            continue;
        }
        push_volume_findings(&mut items, &mut seen, vol, &rates, threshold);
    }
    items
}

#[cfg(not(inventory_verus))]
fn has_conflicting_duplicate(volumes: &[VolumeEvidence], vol: &VolumeEvidence) -> bool {
    volumes
        .iter()
        .any(|candidate| candidate.volume_id == vol.volume_id && candidate != vol)
}

#[cfg(not(inventory_verus))]
fn push_volume_findings(
    items: &mut Vec<Finding>,
    seen: &mut Vec<(i128, CheckId)>,
    vol: &VolumeEvidence,
    rates: &EbsRates,
    threshold: i128,
) {
    for check in [CheckId::LegacyMagneticRateGap, CheckId::OversizedFilesystem] {
        let key = (vol.volume_id.0, check);
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        let finding = finding_for(check, *vol, *rates, threshold);
        if finding.classification != Classification::NotEligible {
            items.push(finding);
        }
    }
}

#[cfg(all(test, not(inventory_verus)))]
mod tests {
    use super::*;

    const THRESHOLD: i128 = 100;

    #[test]
    fn oversized_target_and_evidence_guards_cover_boundary_values() {
        use super::super::flux_core::{
            checked_oversized_target, guest_observation_admissible, source_rate_present,
            target_rate_present,
        };
        assert_eq!(checked_oversized_target(-1), None);
        assert_eq!(checked_oversized_target(0), Some(0));
        assert_eq!(checked_oversized_target(i128::MAX), Some(i128::MAX));
        for present in [false, true] {
            assert_eq!(source_rate_present(present), present);
            assert_eq!(target_rate_present(present), present);
            assert!(!guest_observation_admissible(present, false));
            assert_eq!(guest_observation_admissible(present, true), present);
        }
    }

    fn standard_vol(gib: i128) -> VolumeEvidence {
        VolumeEvidence {
            volume_id: VolumeId(1),
            volume_type: VolumeType::Standard,
            provisioned_gib: gib,
            guest_filesystem: None,
            supported_target_gib: None,
            documented_performance: Some(true),
            attached: Some(false),
            mounted: Some(false),
            in_ami_chain: Some(false),
            stopped_recovery_asset: Some(false),
            kubernetes_claim: Some(false),
            compliance_retention: Some(false),
            lookback_hours: 24,
            protection: Protection::Unprotected,
        }
    }

    fn gp3_vol(gib: i128, used_gib: Option<i128>) -> VolumeEvidence {
        VolumeEvidence {
            volume_id: VolumeId(2),
            volume_type: VolumeType::Gp3,
            provisioned_gib: gib,
            guest_filesystem: used_gib.map(|used| FilesystemObservation {
                used_gib: used,
                allocated_gib: gib,
                window_complete: true,
            }),
            supported_target_gib: used_gib.map(|used| used.max(1)),
            documented_performance: None,
            attached: Some(false),
            mounted: Some(false),
            in_ami_chain: Some(false),
            stopped_recovery_asset: Some(false),
            kubernetes_claim: Some(false),
            compliance_retention: Some(false),
            lookback_hours: REQUIRED_LOOKBACK_HOURS,
            protection: Protection::Unprotected,
        }
    }

    fn rates() -> EbsRates {
        EbsRates::fully_proven()
    }

    #[test]
    fn guidance_maps_protection_to_actionability() {
        assert_eq!(guidance_for(Protection::Unprotected), Guidance::Actionable);
        for protection in [
            Protection::DeletionProtected,
            Protection::Retained,
            Protection::Unobserved,
        ] {
            assert_eq!(guidance_for(protection), Guidance::Blocked);
        }
    }

    #[test]
    fn threshold_classification_uses_positive_delta_only_for_both_guidance_values() {
        for guidance in [Guidance::Actionable, Guidance::Blocked] {
            assert_eq!(
                threshold_classification(9, 10, guidance),
                Classification::Priced {
                    monthly_savings: 9,
                    guidance
                }
            );
            assert_eq!(
                threshold_classification(10, 10, guidance),
                Classification::Priced {
                    monthly_savings: 10,
                    guidance
                }
            );
            assert_eq!(
                threshold_classification(11, 10, guidance),
                Classification::Priced {
                    monthly_savings: 11,
                    guidance
                }
            );
            assert_eq!(
                threshold_classification(0, 0, guidance),
                Classification::BelowThreshold { delta: 0 }
            );
            assert_eq!(
                threshold_classification(-1, 0, guidance),
                Classification::BelowThreshold { delta: -1 }
            );
            assert_eq!(
                threshold_classification(1, -10, guidance),
                Classification::Priced {
                    monthly_savings: 1,
                    guidance
                }
            );
        }
    }
    #[test]
    fn legacy_magnetic_priced_when_gap_meets_threshold() {
        let c = classify(
            CheckId::LegacyMagneticRateGap,
            standard_vol(100),
            rates(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 200,
                guidance: Guidance::Actionable,
            }
        );
    }

    #[test]
    fn legacy_magnetic_savings_scale_with_anything_but_exact_sample_size() {
        for (provisioned, savings) in [(1, 2), (99, 198), (101, 202), (16_384, 32_768)] {
            assert_eq!(
                classify(
                    CheckId::LegacyMagneticRateGap,
                    standard_vol(provisioned),
                    rates(),
                    THRESHOLD
                ),
                Classification::Priced {
                    monthly_savings: savings,
                    guidance: Guidance::Actionable,
                }
            );
        }
        assert_eq!(
            classify(
                CheckId::LegacyMagneticRateGap,
                standard_vol(0),
                rates(),
                THRESHOLD
            ),
            Classification::BelowThreshold { delta: 0 }
        );
    }

    #[test]
    fn legacy_magnetic_boundary_exact_flags() {
        let c = classify(
            CheckId::LegacyMagneticRateGap,
            standard_vol(100),
            rates(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 200,
                guidance: Guidance::Actionable,
            }
        );
    }

    #[test]
    fn legacy_magnetic_positive_delta_ignores_savings_threshold() {
        let c = classify(
            CheckId::LegacyMagneticRateGap,
            standard_vol(100),
            rates(),
            i128::MAX,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 200,
                guidance: Guidance::Actionable,
            }
        );
    }

    #[test]
    fn legacy_magnetic_equal_rates_yield_zero_delta_below_threshold() {
        let r = EbsRates::with_rates(80_000, 80_000);
        let c = classify(
            CheckId::LegacyMagneticRateGap,
            standard_vol(100),
            r,
            THRESHOLD,
        );
        assert_eq!(c, Classification::BelowThreshold { delta: 0 });
    }

    #[test]
    fn legacy_magnetic_missing_source_rate_not_assessed() {
        let r = EbsRates::without_magnetic_rate();
        let c = classify(
            CheckId::LegacyMagneticRateGap,
            standard_vol(100),
            r,
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingSourceRate)
        );
    }

    #[test]
    fn legacy_magnetic_missing_target_rate_not_assessed() {
        let r = EbsRates {
            magnetic_per_gib_month_scaled: Some(100_000),
            gp3_per_gib_month_scaled: None,
        };
        let c = classify(
            CheckId::LegacyMagneticRateGap,
            standard_vol(100),
            r,
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingTargetRate)
        );
    }

    #[test]
    fn legacy_missing_target_takes_priority_over_invalid_source_rate() {
        assert_eq!(
            classify_core(CoreInput {
                legacy_check: true,
                standard_volume: true,
                gp3_volume: false,
                provisioned: 0,
                lookback_hours: 24,
                used: None,
                allocation: None,
                supported_target: None,
                documented_performance: Some(true),
                excluded: false,
                exclusions_complete: true,
                protection_observed: true,
                complete: false,
                magnetic: Some(-1),
                gp3: None,
                threshold: 100,
                unprotected: true,
            }),
            CoreClassification::NotAssessed(CoreReason::MissingTargetRate)
        );
    }

    #[test]
    fn legacy_magnetic_unknown_interval_not_assessed() {
        let mut vol = standard_vol(100);
        vol.documented_performance = None;
        assert_eq!(
            classify(CheckId::LegacyMagneticRateGap, vol, rates(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::ObservationIncomplete)
        );
    }

    #[test]
    fn oversized_requires_an_exact_complete_thirty_day_window() {
        let mut filesystem = gp3_vol(1000, Some(100));
        filesystem.lookback_hours = REQUIRED_LOOKBACK_HOURS - 1;
        assert_eq!(
            classify(CheckId::OversizedFilesystem, filesystem, rates(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
        );
        filesystem.lookback_hours = REQUIRED_LOOKBACK_HOURS + 1;
        assert_eq!(
            classify(CheckId::OversizedFilesystem, filesystem, rates(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
        );
        filesystem.lookback_hours = REQUIRED_LOOKBACK_HOURS;
        assert!(matches!(
            classify(CheckId::OversizedFilesystem, filesystem, rates(), THRESHOLD),
            Classification::Priced { .. }
        ));
    }

    #[test]
    fn legacy_does_not_reject_a_positive_observation_interval_above_the_model_boundary() {
        let mut legacy = standard_vol(100);
        legacy.lookback_hours = 721;
        assert_eq!(
            classify(CheckId::LegacyMagneticRateGap, legacy, rates(), THRESHOLD),
            Classification::Priced {
                monthly_savings: 200,
                guidance: Guidance::Actionable,
            }
        );
    }

    #[test]
    fn oversized_rejects_any_observation_window_other_than_thirty_complete_days() {
        let mut filesystem = gp3_vol(1000, Some(100));
        for lookback in [719, 721] {
            filesystem.lookback_hours = lookback;
            assert_eq!(
                classify(CheckId::OversizedFilesystem, filesystem, rates(), THRESHOLD),
                Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
            );
        }
        filesystem.lookback_hours = REQUIRED_LOOKBACK_HOURS;
        assert!(matches!(
            classify(CheckId::OversizedFilesystem, filesystem, rates(), THRESHOLD),
            Classification::Priced { .. }
        ));
    }

    #[test]
    fn legacy_magnetic_negative_quantity_not_assessed() {
        assert_eq!(
            classify(
                CheckId::LegacyMagneticRateGap,
                standard_vol(-5),
                rates(),
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn legacy_magnetic_negative_rate_not_assessed() {
        let r = EbsRates::with_rates(-10, 80_000);
        assert_eq!(
            classify(
                CheckId::LegacyMagneticRateGap,
                standard_vol(100),
                r,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
    }

    #[test]
    fn legacy_magnetic_overflow_not_assessed_not_panicked() {
        let mut r = EbsRates::with_rates(i128::MAX, 100_000);
        r.gp3_per_gib_month_scaled = Some(80_000);
        assert_eq!(
            classify(
                CheckId::LegacyMagneticRateGap,
                standard_vol(100),
                r,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
    }

    #[test]
    fn non_standard_volume_not_eligible_for_magnetic_check() {
        for volume_type in [
            VolumeType::Gp2,
            VolumeType::Gp3,
            VolumeType::Io1,
            VolumeType::Io2,
        ] {
            let vol = VolumeEvidence {
                volume_type,
                ..standard_vol(100)
            };
            assert_eq!(
                classify(CheckId::LegacyMagneticRateGap, vol, rates(), THRESHOLD),
                Classification::NotEligible
            );
        }
    }

    #[test]
    fn oversized_requires_gp3_even_with_complete_priced_evidence() {
        for volume_type in [
            VolumeType::Standard,
            VolumeType::Gp2,
            VolumeType::Io1,
            VolumeType::Io2,
        ] {
            let vol = VolumeEvidence {
                volume_type,
                ..gp3_vol(1000, Some(100))
            };
            assert_eq!(
                classify(CheckId::OversizedFilesystem, vol, rates(), THRESHOLD),
                Classification::NotEligible
            );
        }
    }

    #[test]
    fn oversized_priced_when_removable_meets_threshold() {
        let c = classify(
            CheckId::OversizedFilesystem,
            gp3_vol(1000, Some(100)),
            rates(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 7200,
                guidance: Guidance::Actionable,
            }
        );
    }

    #[test]
    fn oversized_zero_usage_prices_only_the_proven_supported_target_delta() {
        let c = classify(
            CheckId::OversizedFilesystem,
            gp3_vol(500, Some(0)),
            rates(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 3992,
                guidance: Guidance::Actionable,
            }
        );
    }

    #[test]
    fn oversized_boundary_exact_flags() {
        let c = classify(
            CheckId::OversizedFilesystem,
            gp3_vol(500, Some(0)),
            rates(),
            800,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 3992,
                guidance: Guidance::Actionable,
            }
        );
    }

    #[test]
    fn oversized_positive_savings_ignores_threshold() {
        let c = classify(
            CheckId::OversizedFilesystem,
            gp3_vol(500, Some(0)),
            rates(),
            i128::MAX,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 3992,
                guidance: Guidance::Actionable,
            }
        );
    }

    #[test]
    fn oversized_supported_target_equal_to_provisioned_leaves_no_removable_capacity() {
        let mut volume = gp3_vol(1000, Some(100));
        volume.supported_target_gib = Some(1000);
        let c = classify(CheckId::OversizedFilesystem, volume, rates(), THRESHOLD);
        assert_eq!(
            c,
            Classification::NoFinding(NoFindingReason::NoRemovableCapacity)
        );
    }

    #[test]
    fn oversized_500_gib_boundary_and_twenty_percent_are_eligible() {
        assert!(matches!(
            classify(
                CheckId::OversizedFilesystem,
                gp3_vol(500, Some(100)),
                rates(),
                THRESHOLD
            ),
            Classification::Priced { .. }
        ));
        assert_eq!(
            classify(
                CheckId::OversizedFilesystem,
                gp3_vol(500, Some(101)),
                rates(),
                THRESHOLD
            ),
            Classification::NotEligible
        );
    }

    #[test]
    fn oversized_usage_above_provisioned_is_not_eligible() {
        let c = classify(
            CheckId::OversizedFilesystem,
            gp3_vol(500, Some(501)),
            rates(),
            THRESHOLD,
        );
        assert_eq!(c, Classification::NotEligible);
    }

    #[test]
    fn oversized_filesystem_under_five_hundred_gib_is_not_eligible() {
        assert_eq!(
            classify(
                CheckId::OversizedFilesystem,
                gp3_vol(499, Some(0)),
                rates(),
                THRESHOLD
            ),
            Classification::NotEligible
        );
    }

    #[test]
    fn oversized_filesystem_at_twenty_percent_is_eligible_but_twenty_point_one_is_not() {
        let exactly_twenty_percent = classify(
            CheckId::OversizedFilesystem,
            gp3_vol(1000, Some(200)),
            rates(),
            THRESHOLD,
        );
        assert!(matches!(
            exactly_twenty_percent,
            Classification::Priced { .. }
        ));

        let just_above_twenty_percent = classify(
            CheckId::OversizedFilesystem,
            gp3_vol(1000, Some(201)),
            rates(),
            THRESHOLD,
        );
        assert_eq!(just_above_twenty_percent, Classification::NotEligible);
    }

    #[test]
    fn oversized_missing_guest_observation_not_assessed() {
        let c = classify(
            CheckId::OversizedFilesystem,
            gp3_vol(1000, None),
            rates(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingUsageObservation)
        );
    }

    #[test]
    fn oversized_incomplete_window_not_assessed() {
        let mut vol = gp3_vol(1000, Some(100));
        vol.guest_filesystem = Some(FilesystemObservation {
            used_gib: 100,
            allocated_gib: 1000,
            window_complete: false,
        });
        assert_eq!(
            classify(CheckId::OversizedFilesystem, vol, rates(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::ObservationIncomplete)
        );
    }

    #[test]
    fn oversized_unknown_interval_not_assessed() {
        let mut vol = gp3_vol(1000, Some(100));
        vol.lookback_hours = 0;
        assert_eq!(
            classify(CheckId::OversizedFilesystem, vol, rates(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
        );
    }

    #[test]
    fn oversized_missing_gp3_rate_not_assessed() {
        let r = EbsRates::without_gp3_rate();
        assert_eq!(
            classify(
                CheckId::OversizedFilesystem,
                gp3_vol(1000, Some(100)),
                r,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::MissingTargetRate)
        );
    }

    #[test]
    fn oversized_negative_quantity_not_assessed() {
        assert_eq!(
            classify(
                CheckId::OversizedFilesystem,
                gp3_vol(1000, Some(-1)),
                rates(),
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        assert_eq!(
            classify(
                CheckId::OversizedFilesystem,
                gp3_vol(-1, Some(0)),
                rates(),
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn oversized_overflow_not_assessed_not_panicked() {
        let c = classify(
            CheckId::OversizedFilesystem,
            gp3_vol(1000, Some(i128::MAX)),
            rates(),
            THRESHOLD,
        );
        assert_eq!(c, Classification::NotEligible);
        let mut vol = gp3_vol(1000, Some(0));
        vol.provisioned_gib = i128::MAX;
        let r = EbsRates {
            magnetic_per_gib_month_scaled: Some(100_000),
            gp3_per_gib_month_scaled: Some(i128::MAX),
        };
        assert_eq!(
            classify(CheckId::OversizedFilesystem, vol, r, THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
    }

    #[test]
    fn oversized_supported_target_must_be_explicit_and_exact() {
        let mut volume = gp3_vol(1000, Some(100));
        volume.supported_target_gib = None;
        assert_eq!(
            classify(CheckId::OversizedFilesystem, volume, rates(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::MissingSupportedTarget)
        );
        volume.supported_target_gib = Some(101);
        assert_eq!(
            classify(CheckId::OversizedFilesystem, volume, rates(), THRESHOLD),
            Classification::Priced {
                monthly_savings: 7192,
                guidance: Guidance::Actionable,
            }
        );
    }

    #[test]
    fn each_id_is_isolated_to_its_own_evidence() {
        let magnetic = standard_vol(100);
        assert!(matches!(
            classify(CheckId::LegacyMagneticRateGap, magnetic, rates(), THRESHOLD),
            Classification::Priced {
                monthly_savings: 200,
                ..
            }
        ));
        assert_eq!(
            classify(CheckId::OversizedFilesystem, magnetic, rates(), THRESHOLD),
            Classification::NotEligible
        );
        let oversized = gp3_vol(1000, Some(100));
        assert!(matches!(
            classify(CheckId::OversizedFilesystem, oversized, rates(), THRESHOLD),
            Classification::Priced {
                monthly_savings: 7200,
                ..
            }
        ));
        assert_eq!(
            classify(
                CheckId::LegacyMagneticRateGap,
                oversized,
                rates(),
                THRESHOLD
            ),
            Classification::NotEligible
        );
    }

    #[test]
    fn finding_carries_priced_component_only_when_priced() {
        let priced = finding_for(
            CheckId::LegacyMagneticRateGap,
            standard_vol(100),
            rates(),
            THRESHOLD,
        );
        assert_eq!(priced.check_id, CheckId::LegacyMagneticRateGap);
        assert_eq!(priced.priced_monthly, Some(200));
        assert_eq!(priced.unpriced_reason, None);
        let mut vol = standard_vol(100);
        vol.documented_performance = None;
        let unknown = finding_for(CheckId::LegacyMagneticRateGap, vol, rates(), THRESHOLD);
        assert_eq!(unknown.priced_monthly, None);
        assert_eq!(
            unknown.unpriced_reason,
            Some(NotAssessedReason::ObservationIncomplete)
        );
    }

    #[test]
    fn protection_blocks_cleanup_guidance() {
        for protection in [Protection::DeletionProtected, Protection::Retained] {
            let mut vol = standard_vol(100);
            vol.protection = protection;
            assert_eq!(
                classify(CheckId::LegacyMagneticRateGap, vol, rates(), THRESHOLD),
                Classification::NotEligible
            );
            let mut next_vol = gp3_vol(1000, Some(100));
            next_vol.protection = protection;
            assert_eq!(
                classify(CheckId::OversizedFilesystem, next_vol, rates(), THRESHOLD),
                Classification::NotEligible
            );
        }
        let unobserved = standard_vol(100);
        assert_eq!(
            classify(
                CheckId::LegacyMagneticRateGap,
                VolumeEvidence {
                    protection: Protection::Unobserved,
                    ..unobserved
                },
                rates(),
                THRESHOLD,
            ),
            Classification::NotAssessed(NotAssessedReason::ObservationIncomplete)
        );
    }

    #[test]
    fn every_incomplete_or_positive_exclusion_flag_prevents_a_finding() {
        let baseline = standard_vol(100);
        for volume in [
            VolumeEvidence {
                attached: None,
                ..baseline
            },
            VolumeEvidence {
                mounted: None,
                ..baseline
            },
            VolumeEvidence {
                in_ami_chain: None,
                ..baseline
            },
            VolumeEvidence {
                stopped_recovery_asset: None,
                ..baseline
            },
            VolumeEvidence {
                kubernetes_claim: None,
                ..baseline
            },
            VolumeEvidence {
                compliance_retention: None,
                ..baseline
            },
        ] {
            assert!(matches!(
                classify(CheckId::LegacyMagneticRateGap, volume, rates(), THRESHOLD),
                Classification::NotAssessed(NotAssessedReason::ExcludedResource)
            ));
        }
        for volume in [
            VolumeEvidence {
                attached: Some(true),
                ..baseline
            },
            VolumeEvidence {
                mounted: Some(true),
                ..baseline
            },
            VolumeEvidence {
                in_ami_chain: Some(true),
                ..baseline
            },
            VolumeEvidence {
                stopped_recovery_asset: Some(true),
                ..baseline
            },
            VolumeEvidence {
                kubernetes_claim: Some(true),
                ..baseline
            },
            VolumeEvidence {
                compliance_retention: Some(true),
                ..baseline
            },
        ] {
            assert_eq!(
                classify(CheckId::LegacyMagneticRateGap, volume, rates(), THRESHOLD),
                Classification::NotEligible
            );
        }
    }

    #[test]
    fn duplicate_evidence_yields_one_item_per_subject_and_id() {
        let vol = gp3_vol(1000, Some(100));
        let items = evaluate_webs06(&[vol, vol], rates(), THRESHOLD);
        let oversized: Vec<_> = items
            .iter()
            .filter(|item| item.check_id == CheckId::OversizedFilesystem)
            .collect();
        assert_eq!(oversized.len(), 1);
        assert_eq!(
            oversized.first().map(|item| item.volume_id),
            Some(VolumeId(2))
        );
        let keys: Vec<(i128, CheckId)> = items
            .iter()
            .map(|item| (item.volume_id.0, item.check_id))
            .collect();
        let mut dedup = keys.clone();
        dedup.dedup();
        assert_eq!(keys.len(), dedup.len());
    }

    #[test]
    fn evaluate_emits_nothing_for_conflicting_volume_snapshots() {
        let standard = VolumeEvidence {
            volume_id: VolumeId(3),
            volume_type: VolumeType::Standard,
            provisioned_gib: 100,
            guest_filesystem: None,
            supported_target_gib: None,
            documented_performance: Some(true),
            attached: Some(false),
            mounted: Some(false),
            in_ami_chain: Some(false),
            stopped_recovery_asset: Some(false),
            kubernetes_claim: Some(false),
            compliance_retention: Some(false),
            lookback_hours: 24,
            protection: Protection::Unprotected,
        };
        let gp3 = VolumeEvidence {
            volume_type: VolumeType::Gp3,
            provisioned_gib: 1000,
            guest_filesystem: Some(FilesystemObservation {
                used_gib: 100,
                allocated_gib: 1000,
                window_complete: true,
            }),
            ..standard
        };
        let items = evaluate_webs06(&[standard, gp3], rates(), THRESHOLD);
        assert!(items.is_empty());
    }

    #[test]
    fn evaluate_emits_only_applicable_checks_for_one_volume() {
        let items = evaluate_webs06(&[standard_vol(100)], rates(), THRESHOLD);
        assert_eq!(items.len(), 1);
        assert_eq!(
            items
                .first()
                .map(|item| (item.check_id, item.priced_monthly)),
            Some((CheckId::LegacyMagneticRateGap, Some(200)))
        );
    }

    #[test]
    fn fractional_micro_dollar_rates_are_priced_and_truncated_once() {
        let r = EbsRates::with_rates(10_123_456_789, 8_000_000_000);
        assert_eq!(
            classify(
                CheckId::LegacyMagneticRateGap,
                standard_vol(100),
                r,
                THRESHOLD
            ),
            Classification::Priced {
                monthly_savings: 21_234_567,
                guidance: Guidance::Actionable,
            }
        );
        assert_eq!(
            classify(
                CheckId::OversizedFilesystem,
                gp3_vol(1000, Some(100)),
                EbsRates::with_rates(10_000_000_000, 10_123_456_789),
                THRESHOLD
            ),
            Classification::Priced {
                monthly_savings: 911_111_111,
                guidance: Guidance::Actionable,
            }
        );
        assert_eq!(
            classify(
                CheckId::LegacyMagneticRateGap,
                standard_vol(100),
                EbsRates::with_rates(-1, 8_000_000_000),
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
    }

    #[test]
    fn check_ids_are_stable_literals() {
        assert_eq!(
            CheckId::LegacyMagneticRateGap.as_str(),
            "ebs.legacy_magnetic_rate_gap"
        );
        assert_eq!(
            CheckId::OversizedFilesystem.as_str(),
            "ebs.oversized_filesystem_guest"
        );
    }
}
