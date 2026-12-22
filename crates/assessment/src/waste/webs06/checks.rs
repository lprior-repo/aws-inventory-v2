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

macro_rules! core_types {
    ($vis:vis) => {
        #[cfg_attr(inventory_verus, verus_verify)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        $vis enum CoreReason {
            MissingObservationInterval,
            MissingUsageObservation,
            ObservationIncomplete,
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
            $vis complete: bool,
            $vis magnetic: Option<i128>,
            $vis gp3: Option<i128>,
            $vis threshold: i128,
            $vis unprotected: bool,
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
        threshold: i128,
        unprotected: bool,
    ) -> CoreClassification {
        if delta > 0 && delta >= threshold {
            CoreClassification::Priced(delta, unprotected)
        } else {
            CoreClassification::BelowThreshold(delta)
        }
    }

    pub open spec fn spec_oversized_target(used_gib: i128) -> Result<i128, CoreReason> {
        let scaled = (used_gib as int) * 115int;
        if scaled > i128::MAX as int || scaled < i128::MIN as int {
            Err(CoreReason::ArithmeticOverflow)
        } else {
            let numerator = scaled + 99int;
            if numerator > i128::MAX as int || numerator < i128::MIN as int {
                Err(CoreReason::ArithmeticOverflow)
            } else {
                let quotient = if numerator < 0int {
                    -((-numerator) / 100int)
                } else {
                    numerator / 100int
                };
                Ok(quotient as i128)
            }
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
                            let delta = (provisioned as int) * gap;
                            if delta > i128::MAX || delta < i128::MIN {
                                CoreClassification::NotAssessed(CoreReason::ArithmeticOverflow)
                            } else {
                                spec_core_threshold(delta as i128, threshold, unprotected)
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
        complete: bool,
        rate: Option<i128>,
        threshold: i128,
        unprotected: bool,
    ) -> CoreClassification {
        match used {
            None => CoreClassification::NotAssessed(CoreReason::MissingUsageObservation),
            Some(u) => match rate {
                None => CoreClassification::NotAssessed(CoreReason::MissingTargetRate),
                Some(r) => {
                    if !complete {
                        CoreClassification::NotAssessed(CoreReason::ObservationIncomplete)
                    } else if r < 0 {
                        CoreClassification::NotAssessed(CoreReason::InvalidRate)
                    } else if provisioned < 0 || u < 0 {
                        CoreClassification::NotAssessed(CoreReason::InvalidQuantity)
                    } else {
                        match spec_oversized_target(u) {
                            Err(_) => CoreClassification::NotAssessed(
                                CoreReason::ArithmeticOverflow,
                            ),
                            Ok(target) => {
                                        let removable = if provisioned > target {
                                            provisioned - target
                                        } else {
                                            0int
                                        };
                                        if removable == 0 {
                                            CoreClassification::NoFinding
                                        } else {
                                            let delta = removable * (r as int);
                                    if delta > i128::MAX || delta < i128::MIN {
                                        CoreClassification::NotAssessed(
                                            CoreReason::ArithmeticOverflow,
                                        )
                                    } else {
                                        spec_core_threshold(delta as i128, threshold, unprotected)
                                    }
                                }
                            },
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
        complete: bool,
        magnetic: Option<i128>,
        gp3: Option<i128>,
        threshold: i128,
        unprotected: bool,
    ) -> CoreClassification {
        if (legacy_check && !standard_volume) || (!legacy_check && !gp3_volume) {
            CoreClassification::NotEligible
        } else if lookback_hours < 1 {
            CoreClassification::NotAssessed(CoreReason::MissingObservationInterval)
        } else if legacy_check {
            spec_core_legacy(provisioned, magnetic, gp3, threshold, unprotected)
        } else {
            spec_core_oversized(provisioned, used, complete, gp3, threshold, unprotected)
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
        result == spec_core_threshold(delta, threshold, unprotected),
    ))]
    fn core_threshold(delta: i128, threshold: i128, unprotected: bool) -> CoreClassification {
        #[cfg(inventory_verus)]
        reveal(spec_core_threshold);
        let reached = super::flux_core::threshold_reached(delta, threshold);
        let result = if reached {
            CoreClassification::Priced(delta, unprotected)
        } else {
            CoreClassification::BelowThreshold(delta)
        };
        #[cfg(inventory_verus)]
        assert(reached == (delta > 0 && delta >= threshold));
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
            Some(delta) => core_threshold(delta, threshold, unprotected),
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
        result == spec_core_oversized(provisioned, used, complete, rate, threshold, unprotected),
    ))]
    fn core_oversized(
        provisioned: i128,
        used: Option<i128>,
        complete: bool,
        rate: Option<i128>,
        threshold: i128,
        unprotected: bool,
    ) -> CoreClassification {
        #[cfg(inventory_verus)]
        reveal(spec_core_oversized);
        let used_gib = match used {
            Some(used) => used,
            None => {
                #[cfg(inventory_verus)]
                assert(spec_core_oversized(provisioned, used, complete, rate, threshold, unprotected)
                    == CoreClassification::NotAssessed(CoreReason::MissingUsageObservation));
                return CoreClassification::NotAssessed(CoreReason::MissingUsageObservation);
            },
        };
        let target_rate = match rate {
            Some(rate) => rate,
            None => {
                #[cfg(inventory_verus)]
                assert(spec_core_oversized(provisioned, used, complete, rate, threshold, unprotected)
                    == CoreClassification::NotAssessed(CoreReason::MissingTargetRate));
                return CoreClassification::NotAssessed(CoreReason::MissingTargetRate);
            },
        };
        #[cfg(inventory_verus)]
        assert(used.is_some() && rate.is_some());
        if !complete {
            #[cfg(inventory_verus)]
            assert(spec_core_oversized(provisioned, used, complete, rate, threshold, unprotected)
                == CoreClassification::NotAssessed(CoreReason::ObservationIncomplete));
            return CoreClassification::NotAssessed(CoreReason::ObservationIncomplete);
        }
        if !super::flux_core::rate_admissible(target_rate) {
            #[cfg(inventory_verus)]
            assert(spec_core_oversized(provisioned, used, complete, rate, threshold, unprotected)
                == CoreClassification::NotAssessed(CoreReason::InvalidRate));
            return CoreClassification::NotAssessed(CoreReason::InvalidRate);
        }
        if !super::flux_core::quantity_admissible(provisioned)
            || !super::flux_core::quantity_admissible(used_gib)
        {
            #[cfg(inventory_verus)]
            assert(spec_core_oversized(provisioned, used, complete, rate, threshold, unprotected)
                == CoreClassification::NotAssessed(CoreReason::InvalidQuantity));
            return CoreClassification::NotAssessed(CoreReason::InvalidQuantity);
        }
        let target = match oversized_target(used_gib) {
            Ok(target) => target,
            Err(_) => return CoreClassification::NotAssessed(CoreReason::ArithmeticOverflow),
        };
        #[cfg(inventory_verus)]
        assert(provisioned >= 0 && target >= 0);
        let removable = match super::flux_core::oversized_removable(provisioned, target) {
            Some(removable) => removable,
            None => return CoreClassification::NotAssessed(CoreReason::ArithmeticOverflow),
        };
        #[cfg(inventory_verus)]
        assert(removable == if provisioned > target { provisioned - target } else { 0 });
        if removable == 0 {
            #[cfg(inventory_verus)]
            assert(spec_core_oversized(provisioned, used, complete, rate, threshold, unprotected)
                == CoreClassification::NoFinding);
            return CoreClassification::NoFinding;
        }
        match super::flux_core::checked_monthly_delta(removable, target_rate) {
            Some(delta) => core_threshold(delta, threshold, unprotected),
            None => {
                #[cfg(inventory_verus)]
                assert(spec_core_oversized(provisioned, used, complete, rate, threshold, unprotected)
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
            input.complete,
            input.magnetic,
            input.gp3,
            input.threshold,
            input.unprotected,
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
                complete,
                magnetic,
                gp3,
                threshold,
                unprotected,
            ) == CoreClassification::NotEligible);
            return CoreClassification::NotEligible;
        }
        let interval_present = super::flux_core::observation_interval_admissible(lookback_hours);
        #[cfg(inventory_verus)]
        assert(interval_present == (lookback_hours >= 1));
        if !interval_present {
            #[cfg(inventory_verus)]
            assert(spec_classify_core(
                legacy_check,
                standard_volume,
                gp3_volume,
                provisioned,
                lookback_hours,
                used,
                complete,
                magnetic,
                gp3,
                threshold,
                unprotected,
            ) == CoreClassification::NotAssessed(CoreReason::MissingObservationInterval));
            return CoreClassification::NotAssessed(CoreReason::MissingObservationInterval);
        }
        let result = if legacy_check {
            core_legacy(provisioned, magnetic, gp3, threshold, unprotected)
        } else {
            core_oversized(provisioned, used, complete, gp3, threshold, unprotected)
        };
        #[cfg(inventory_verus)]
        assert(result == spec_classify_core(
            legacy_check,
            standard_volume,
            gp3_volume,
            provisioned,
            lookback_hours,
            used,
            complete,
            magnetic,
            gp3,
            threshold,
            unprotected,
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

    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::LegacyMagneticRateGap => "webs06.legacy_magnetic_rate_gap",
            CheckId::OversizedFilesystem => "webs06.oversized_filesystem",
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
    pub lookback_hours: i128,
    pub protection: Protection,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EbsRates {
    magnetic_per_gib_month: Option<i128>,
    gp3_per_gib_month: Option<i128>,
}

#[cfg(inventory_verus)]
verus! {
    pub closed spec fn spec_ebs_magnetic_rate(rates: EbsRates) -> Option<i128> {
        rates.magnetic_per_gib_month
    }

    pub closed spec fn spec_ebs_gp3_rate(rates: EbsRates) -> Option<i128> {
        rates.gp3_per_gib_month
    }

    pub fn proof_rates_all() -> (rates: EbsRates)
        ensures
            spec_ebs_magnetic_rate(rates) == Some(100_000i128),
            spec_ebs_gp3_rate(rates) == Some(80_000i128),
    {
        let rates = EbsRates {
            magnetic_per_gib_month: Some(100_000i128),
            gp3_per_gib_month: Some(80_000i128),
        };
        assert(rates.magnetic_per_gib_month == Some(100_000i128));
        assert(rates.gp3_per_gib_month == Some(80_000i128));
        reveal(spec_ebs_magnetic_rate);
        reveal(spec_ebs_gp3_rate);
        rates
    }

    pub fn proof_rates_without_magnetic() -> (rates: EbsRates)
        ensures
            spec_ebs_magnetic_rate(rates) == None,
            spec_ebs_gp3_rate(rates) == Some(80_000i128),
    {
        let rates = EbsRates {
            magnetic_per_gib_month: None,
            gp3_per_gib_month: Some(80_000i128),
        };
        assert(rates.magnetic_per_gib_month == None);
        assert(rates.gp3_per_gib_month == Some(80_000i128));
        reveal(spec_ebs_magnetic_rate);
        reveal(spec_ebs_gp3_rate);
        rates
    }

    pub fn proof_rates_with_values(magnetic: i128, gp3: i128) -> (rates: EbsRates)
        ensures
            spec_ebs_magnetic_rate(rates) == Some(magnetic),
            spec_ebs_gp3_rate(rates) == Some(gp3),
    {
        let rates = EbsRates {
            magnetic_per_gib_month: Some(magnetic),
            gp3_per_gib_month: Some(gp3),
        };
        assert(rates.magnetic_per_gib_month == Some(magnetic));
        assert(rates.gp3_per_gib_month == Some(gp3));
        reveal(spec_ebs_magnetic_rate);
        reveal(spec_ebs_gp3_rate);
        rates
    }
}

#[cfg(not(inventory_verus))]
impl EbsRates {
    pub fn from_price_index(index: &PriceIndex, region: &Region, at: PriceInstant) -> Self {
        let source = resolve_gib_month_rate(index, region, at, Currency::USD, "standard");
        let target = resolve_gib_month_rate(index, region, at, Currency::USD, "gp3");
        Self {
            magnetic_per_gib_month: source,
            gp3_per_gib_month: target,
        }
    }

    pub fn supports(&self, check: CheckId) -> bool {
        match check {
            CheckId::LegacyMagneticRateGap => {
                self.magnetic_per_gib_month.is_some() && self.gp3_per_gib_month.is_some()
            }
            CheckId::OversizedFilesystem => self.gp3_per_gib_month.is_some(),
        }
    }
}

#[cfg(all(not(inventory_verus), any(test, kani)))]
impl EbsRates {
    #[cfg(any(test, inventory_verus))]
    pub(crate) const fn without_magnetic_rate() -> Self {
        Self {
            magnetic_per_gib_month: None,
            gp3_per_gib_month: Some(8),
        }
    }

    #[cfg(test)]
    pub(crate) const fn without_gp3_rate() -> Self {
        Self {
            magnetic_per_gib_month: Some(10),
            gp3_per_gib_month: None,
        }
    }
    pub const fn fully_proven() -> Self {
        Self {
            magnetic_per_gib_month: Some(10),
            gp3_per_gib_month: Some(8),
        }
    }

    #[cfg(any(test, inventory_verus))]
    pub(crate) const fn with_rates(magnetic: i128, gp3: i128) -> Self {
        Self {
            magnetic_per_gib_month: Some(magnetic),
            gp3_per_gib_month: Some(gp3),
        }
    }
}

#[cfg(not(inventory_verus))]
fn resolve_gib_month_rate(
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
    let mut selected: Option<(&crate::prices::p02::SkuOffer, &str)> = None;
    for offer in index.products() {
        let attributes = offer.dimensions();
        let matches = [
            ("regionCode", region.as_str()),
            ("servicecode", "AmazonEC2"),
            ("usagetype", usage_type),
            ("volumeApiName", volume_api_name),
        ]
        .iter()
        .all(|(key, value)| attributes.iter().any(|(k, v)| k == key && v == value));
        if !matches {
            continue;
        }
        let mut rate_code = None;
        for rate in offer.rates() {
            let Some(typed) = rate.as_rate() else {
                continue;
            };
            if rate.term_type() != "OnDemand"
                || typed.unit() != Unit::GBMonth
                || typed.amount().currency() != currency
                || !rate.effective_interval().contains_instant(at)
            {
                continue;
            }
            if rate.begin_range() != "0" || rate.end_range() != "Inf" {
                continue;
            }
            if rate_code.replace(rate.dimension_code()).is_some() {
                return None;
            }
        }
        let Some(rate_code) = rate_code else { continue };
        if selected.replace((offer, rate_code)).is_some() {
            return None;
        }
    }
    let (offer, dimension_code) = selected?;
    let mut dimensions: Vec<(&str, &str)> = Vec::new();
    dimensions
        .try_reserve_exact(offer.dimensions().len())
        .ok()?;
    dimensions.extend(
        offer
            .dimensions()
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str())),
    );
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
    (amount >= 0 && amount % 10_000 == 0).then_some(amount / 10_000)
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

verified_classification_items! {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == spec_oversized_target(used_gib),
    ))]
    fn oversized_target(used_gib: i128) -> Result<i128, CoreReason> {
        let result = super::flux_core::checked_oversized_target(used_gib);
        match result {
            Some(target) => {
                #[cfg(inventory_verus)]
                assert(spec_oversized_target(used_gib) == Ok(target));
                Ok(target)
            }
            None => {
                #[cfg(inventory_verus)]
                assert(spec_oversized_target(used_gib) == Err(CoreReason::ArithmeticOverflow));
                Err(CoreReason::ArithmeticOverflow)
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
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
            CoreReason::MissingUsageObservation =>
                NotAssessedReason::MissingUsageObservation,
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
    result == if delta > 0 && delta >= threshold {
        Classification::Priced {
            monthly_savings: delta,
            guidance: if guidance == Guidance::Actionable {
                Guidance::Actionable
            } else {
                Guidance::Blocked
            },
        }
    } else {
        Classification::BelowThreshold { delta }
    },
))]
pub fn threshold_classification(
    delta: i128,
    threshold: i128,
    guidance: Guidance,
) -> Classification {
    if delta > 0 && delta >= threshold {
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
                Some(observation) => observation.window_complete,
                None => false,
            },
            spec_ebs_magnetic_rate(rates),
            spec_ebs_gp3_rate(rates),
            threshold,
            match vol.protection {
                Protection::Unprotected => true,
                _ => false,
            },
        )),
    ))]
    pub fn classify(
    check: CheckId,
    vol: VolumeEvidence,
    rates: EbsRates,
    threshold: i128,
) -> Classification {
    let (guest, complete) = match vol.guest_filesystem {
        Some(observation) => (Some(observation.used_gib), observation.window_complete),
        None => (None, false),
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
        complete,
        magnetic: rates.magnetic_per_gib_month,
        gp3: rates.gp3_per_gib_month,
        threshold,
        unprotected,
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
        assert(guest == match vol.guest_filesystem {
            Some(observation) => Some(observation.used_gib),
            None => None,
        });
        assert(input.complete == match vol.guest_filesystem {
            Some(observation) => observation.window_complete,
            None => false,
        });
        assert(input.magnetic == rates.magnetic_per_gib_month);
        assert(input.gp3 == rates.gp3_per_gib_month);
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
            input.complete,
            input.magnetic,
            input.gp3,
            input.threshold,
            input.unprotected,
        ));
        assert(result == spec_public_classification(core));
    }
    result
    }
}

#[cfg(not(inventory_verus))]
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
pub fn evaluate_webs06(
    volumes: &[VolumeEvidence],
    rates: EbsRates,
    threshold: i128,
) -> Vec<Finding> {
    let mut items: Vec<Finding> = Vec::new();
    let mut seen: Vec<(i128, CheckId)> = Vec::new();
    for vol in volumes {
        if volumes
            .iter()
            .any(|candidate| candidate.volume_id == vol.volume_id && candidate != vol)
        {
            continue;
        }
        for check in [CheckId::LegacyMagneticRateGap, CheckId::OversizedFilesystem] {
            let key = (vol.volume_id.0, check);
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            let finding = finding_for(check, *vol, rates, threshold);
            if finding.classification != Classification::NotEligible {
                items.push(finding);
            }
        }
    }
    items
}

#[cfg(all(test, not(inventory_verus)))]
mod tests {
    use super::*;

    const THRESHOLD: i128 = 100;

    fn standard_vol(gib: i128) -> VolumeEvidence {
        VolumeEvidence {
            volume_id: VolumeId(1),
            volume_type: VolumeType::Standard,
            provisioned_gib: gib,
            guest_filesystem: None,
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
                window_complete: true,
            }),
            lookback_hours: 24,
            protection: Protection::Unprotected,
        }
    }

    fn rates() -> EbsRates {
        EbsRates::fully_proven()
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
    fn legacy_magnetic_boundary_exact_flags() {
        let c = classify(
            CheckId::LegacyMagneticRateGap,
            standard_vol(50),
            rates(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 100,
                guidance: Guidance::Actionable,
            }
        );
    }

    #[test]
    fn legacy_magnetic_one_below_threshold_does_not_flag() {
        let c = classify(
            CheckId::LegacyMagneticRateGap,
            standard_vol(49),
            rates(),
            THRESHOLD,
        );
        assert_eq!(c, Classification::BelowThreshold { delta: 98 });
    }

    #[test]
    fn legacy_magnetic_equal_rates_yield_zero_delta_below_threshold() {
        let r = EbsRates::with_rates(8, 8);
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
            magnetic_per_gib_month: Some(10),
            gp3_per_gib_month: None,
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
        vol.lookback_hours = 0;
        assert_eq!(
            classify(CheckId::LegacyMagneticRateGap, vol, rates(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
        );
    }

    #[test]
    fn positive_lookback_above_model_boundary_is_assessed() {
        let mut legacy = standard_vol(100);
        legacy.lookback_hours = 721;
        assert_eq!(
            classify(CheckId::LegacyMagneticRateGap, legacy, rates(), THRESHOLD),
            Classification::Priced {
                monthly_savings: 200,
                guidance: Guidance::Actionable,
            }
        );

        let mut filesystem = gp3_vol(1000, Some(100));
        filesystem.lookback_hours = 721;
        assert_eq!(
            classify(CheckId::OversizedFilesystem, filesystem, rates(), THRESHOLD),
            Classification::Priced {
                monthly_savings: 7080,
                guidance: Guidance::Actionable,
            }
        );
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
        let r = EbsRates::with_rates(-10, 8);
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
        let r = EbsRates::with_rates(i128::MAX, 0);
        assert_eq!(
            classify(
                CheckId::LegacyMagneticRateGap,
                standard_vol(2),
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
                monthly_savings: 7080,
                guidance: Guidance::Actionable,
            }
        );
    }

    #[test]
    fn oversized_zero_usage_removes_all_provisioned() {
        let c = classify(
            CheckId::OversizedFilesystem,
            gp3_vol(100, Some(0)),
            rates(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 800,
                guidance: Guidance::Actionable,
            }
        );
    }

    #[test]
    fn oversized_boundary_exact_flags() {
        let c = classify(
            CheckId::OversizedFilesystem,
            gp3_vol(100, Some(0)),
            rates(),
            800,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 800,
                guidance: Guidance::Actionable,
            }
        );
    }

    #[test]
    fn oversized_one_below_threshold_does_not_flag() {
        let c = classify(
            CheckId::OversizedFilesystem,
            gp3_vol(100, Some(0)),
            rates(),
            801,
        );
        assert_eq!(c, Classification::BelowThreshold { delta: 800 });
    }

    #[test]
    fn oversized_usage_at_headroom_leaves_no_removable_capacity() {
        let c = classify(
            CheckId::OversizedFilesystem,
            gp3_vol(115, Some(100)),
            rates(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NoFinding(NoFindingReason::NoRemovableCapacity)
        );
    }

    #[test]
    fn oversized_usage_above_provisioned_is_no_finding() {
        let c = classify(
            CheckId::OversizedFilesystem,
            gp3_vol(100, Some(500)),
            rates(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NoFinding(NoFindingReason::NoRemovableCapacity)
        );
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
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
        let mut vol = gp3_vol(1000, Some(0));
        vol.provisioned_gib = i128::MAX;
        let r = EbsRates {
            magnetic_per_gib_month: Some(10),
            gp3_per_gib_month: Some(i128::MAX),
        };
        assert_eq!(
            classify(CheckId::OversizedFilesystem, vol, r, THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
    }

    #[test]
    fn oversized_target_ceil_is_exact() {
        assert_eq!(oversized_target(0), Ok(0));
        assert_eq!(oversized_target(20), Ok(23));
        assert_eq!(oversized_target(100), Ok(115));
        assert_eq!(oversized_target(101), Ok(117));
        assert_eq!(oversized_target(1), Ok(2));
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
                monthly_savings: 7080,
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
        vol.lookback_hours = 0;
        let unknown = finding_for(CheckId::LegacyMagneticRateGap, vol, rates(), THRESHOLD);
        assert_eq!(unknown.priced_monthly, None);
        assert_eq!(
            unknown.unpriced_reason,
            Some(NotAssessedReason::MissingObservationInterval)
        );
    }

    #[test]
    fn protection_blocks_cleanup_guidance() {
        for protection in [
            Protection::DeletionProtected,
            Protection::Retained,
            Protection::Unobserved,
        ] {
            let mut vol = standard_vol(100);
            vol.protection = protection;
            assert_eq!(
                classify(CheckId::LegacyMagneticRateGap, vol, rates(), THRESHOLD),
                Classification::Priced {
                    monthly_savings: 200,
                    guidance: Guidance::Blocked,
                }
            );
            let mut vol = gp3_vol(1000, Some(100));
            vol.protection = protection;
            assert_eq!(
                classify(CheckId::OversizedFilesystem, vol, rates(), THRESHOLD),
                Classification::Priced {
                    monthly_savings: 7080,
                    guidance: Guidance::Blocked,
                }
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
            lookback_hours: 24,
            protection: Protection::Unprotected,
        };
        let gp3 = VolumeEvidence {
            volume_type: VolumeType::Gp3,
            provisioned_gib: 1000,
            guest_filesystem: Some(FilesystemObservation {
                used_gib: 100,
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
    fn check_ids_are_stable_literals() {
        assert_eq!(
            CheckId::LegacyMagneticRateGap.as_str(),
            "webs06.legacy_magnetic_rate_gap"
        );
        assert_eq!(
            CheckId::OversizedFilesystem.as_str(),
            "webs06.oversized_filesystem"
        );
    }
}
