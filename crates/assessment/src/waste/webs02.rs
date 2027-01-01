#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    Gp2ToGp3Delta,
    Io1ToIo2Delta,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeType {
    Gp2,
    Gp3,
    Io1,
    Io2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VolumeEvidence {
    pub volume_type: VolumeType,
    pub provisioned_gib: i128,
    pub provisioned_iops: Option<i128>,
    pub provisioned_throughput_mbps: Option<i128>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClassRates {
    pub gp2_per_gib_month: Option<i128>,
    pub gp3_per_gib_month: Option<i128>,
    pub io1_per_gib_month: Option<i128>,
    pub io2_per_gib_month: Option<i128>,
    pub io1_iops_rate_per_unit: Option<i128>,
    pub io2_iops_rate_per_unit: Option<i128>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gp3Baseline {
    pub included_iops: i128,
    pub included_throughput_mbps: i128,
    pub excess_iops_rate_per_unit: Option<i128>,
    pub excess_throughput_rate_per_unit: Option<i128>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidRate,
    MissingSourceRate,
    MissingTargetRate,
    MissingExcessRate,
    ArithmeticOverflow,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: int },
    BelowThreshold { delta: int },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

pub open spec fn rates_all() -> ClassRates {
    ClassRates {
        gp2_per_gib_month: Some(10),
        gp3_per_gib_month: Some(8),
        io1_per_gib_month: Some(12),
        io2_per_gib_month: Some(9),
        io1_iops_rate_per_unit: Some(1),
        io2_iops_rate_per_unit: Some(1),
    }
}

pub open spec fn baseline_default() -> Gp3Baseline {
    Gp3Baseline {
        included_iops: 3000,
        included_throughput_mbps: 125,
        excess_iops_rate_per_unit: None,
        excess_throughput_rate_per_unit: None,
    }
}

pub open spec fn opt_nonneg(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

pub open spec fn quantities_valid(vol: VolumeEvidence) -> bool {
    vol.provisioned_gib >= 0 && opt_nonneg(vol.provisioned_iops)
        && opt_nonneg(vol.provisioned_throughput_mbps)
}

pub open spec fn baseline_quantities_valid(b: Gp3Baseline) -> bool {
    b.included_iops >= 0 && b.included_throughput_mbps >= 0
}

pub open spec fn baseline_rates_valid(b: Gp3Baseline) -> bool {
    opt_nonneg(b.excess_iops_rate_per_unit) && opt_nonneg(b.excess_throughput_rate_per_unit)
}

pub open spec fn gp2_excess_rates_proven(vol: VolumeEvidence, b: Gp3Baseline) -> bool {
    let iops_ok = match vol.provisioned_iops {
        Some(i) if i > b.included_iops => match b.excess_iops_rate_per_unit {
            Some(_) => true,
            None => false,
        },
        _ => true,
    };
    let tp_ok = match vol.provisioned_throughput_mbps {
        Some(t) if t > b.included_throughput_mbps => match b.excess_throughput_rate_per_unit {
            Some(_) => true,
            None => false,
        },
        _ => true,
    };
    iops_ok && tp_ok
}

pub open spec fn threshold_classification(delta: int, threshold: int) -> Classification {
    if delta > 0 && delta >= threshold {
        Classification::Priced { monthly_savings: delta }
    } else {
        Classification::BelowThreshold { delta }
    }
}

pub open spec fn gp2_delta(vol: VolumeEvidence, g2: i128, g3: i128, b: Gp3Baseline) -> int {
    let excess_iops = match (vol.provisioned_iops, b.excess_iops_rate_per_unit) {
        (Some(i), Some(r)) if i > b.included_iops => (i - b.included_iops) * r,
        _ => 0,
    };
    let excess_tp = match (vol.provisioned_throughput_mbps, b.excess_throughput_rate_per_unit) {
        (Some(t), Some(r)) if t > b.included_throughput_mbps => {
            (t - b.included_throughput_mbps) * r
        }
        _ => 0,
    };
    vol.provisioned_gib * g2 - (vol.provisioned_gib * g3 + excess_iops + excess_tp)
}

pub open spec fn io1_delta(
    vol: VolumeEvidence,
    r1: i128,
    r2: i128,
    iops_r1: Option<i128>,
    iops_r2: Option<i128>,
) -> int {
    let storage = vol.provisioned_gib * r1 - vol.provisioned_gib * r2;
    match (vol.provisioned_iops, iops_r1, iops_r2) {
        (Some(iops), Some(a), Some(b)) => storage + iops * a - iops * b,
        (None, _, _) => storage,
        _ => storage,
    }
}

pub open spec fn classify(
    check: CheckId,
    vol: VolumeEvidence,
    rates: ClassRates,
    baseline: Gp3Baseline,
    threshold: int,
) -> Classification {
    match check {
        CheckId::Gp2ToGp3Delta => {
            if vol.volume_type != VolumeType::Gp2 {
                Classification::NotEligible
            } else {
                match (rates.gp2_per_gib_month, rates.gp3_per_gib_month) {
                    (None, _) => Classification::NotAssessed(NotAssessedReason::MissingSourceRate),
                    (Some(_), None) => {
                        Classification::NotAssessed(NotAssessedReason::MissingTargetRate)
                    }
                    (Some(g2), Some(g3)) => {
                        if !quantities_valid(vol) {
                            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                        } else if g2 < 0 || g3 < 0 {
                            Classification::NotAssessed(NotAssessedReason::InvalidRate)
                        } else if !baseline_quantities_valid(baseline) {
                            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                        } else if !baseline_rates_valid(baseline) {
                            Classification::NotAssessed(NotAssessedReason::InvalidRate)
                        } else if !gp2_excess_rates_proven(vol, baseline) {
                            Classification::NotAssessed(NotAssessedReason::MissingExcessRate)
                        } else {
                            threshold_classification(gp2_delta(vol, g2, g3, baseline), threshold)
                        }
                    }
                }
            }
        }
        CheckId::Io1ToIo2Delta => {
            if vol.volume_type != VolumeType::Io1 {
                Classification::NotEligible
            } else {
                match (rates.io1_per_gib_month, rates.io2_per_gib_month) {
                    (None, _) => Classification::NotAssessed(NotAssessedReason::MissingSourceRate),
                    (Some(_), None) => {
                        Classification::NotAssessed(NotAssessedReason::MissingTargetRate)
                    }
                    (Some(r1), Some(r2)) => {
                        if !quantities_valid(vol) {
                            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                        } else if r1 < 0 || r2 < 0 || !opt_nonneg(rates.io1_iops_rate_per_unit)
                            || !opt_nonneg(rates.io2_iops_rate_per_unit)
                        {
                            Classification::NotAssessed(NotAssessedReason::InvalidRate)
                        } else {
                            match (
                                vol.provisioned_iops,
                                rates.io1_iops_rate_per_unit,
                                rates.io2_iops_rate_per_unit,
                            ) {
                                (Some(iops), Some(a), Some(b)) => {
                                    threshold_classification(
                                        io1_delta(vol, r1, r2, Some(a), Some(b)),
                                        threshold,
                                    )
                                }
                                (Some(_), None, _)
                                | (Some(_), _, None) => {
                                    Classification::NotAssessed(NotAssessedReason::MissingExcessRate)
                                }
                                (None, _, _) => {
                                    threshold_classification(
                                        io1_delta(vol, r1, r2, None, None),
                                        threshold,
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

pub open spec fn either_side(delta: int, threshold: int) -> bool {
    match threshold_classification(delta, threshold) {
        Classification::Priced { monthly_savings } => {
            monthly_savings == delta && delta > 0 && delta >= threshold
        }
        Classification::BelowThreshold { delta: d } => {
            d == delta && (delta <= 0 || delta < threshold)
        }
        _ => false,
    }
}

}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    Gp2ToGp3Delta,
    Io1ToIo2Delta,
}

#[cfg(not(inventory_verus))]
labels! { CheckId(&self)
    Gp2ToGp3Delta => "webs02.gp2_to_gp3_delta",
    Io1ToIo2Delta => "webs02.io1_to_io2_delta",
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeType {
    Gp2,
    Gp3,
    Io1,
    Io2,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VolumeEvidence {
    pub volume_type: VolumeType,
    pub provisioned_gib: i128,
    pub provisioned_iops: Option<i128>,
    pub provisioned_throughput_mbps: Option<i128>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClassRates {
    pub gp2_per_gib_month: Option<i128>,
    pub gp3_per_gib_month: Option<i128>,
    pub io1_per_gib_month: Option<i128>,
    pub io2_per_gib_month: Option<i128>,
    pub io1_iops_rate_per_unit: Option<i128>,
    pub io2_iops_rate_per_unit: Option<i128>,
}

#[cfg(all(not(inventory_verus), any(test, kani)))]
impl ClassRates {
    #[must_use]
    pub const fn fully_proven() -> Self {
        Self {
            gp2_per_gib_month: Some(10),
            gp3_per_gib_month: Some(8),
            io1_per_gib_month: Some(12),
            io2_per_gib_month: Some(9),
            io1_iops_rate_per_unit: Some(1),
            io2_iops_rate_per_unit: Some(1),
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gp3Baseline {
    pub included_iops: i128,
    pub included_throughput_mbps: i128,
    pub excess_iops_rate_per_unit: Option<i128>,
    pub excess_throughput_rate_per_unit: Option<i128>,
}

#[cfg(not(inventory_verus))]
impl Gp3Baseline {
    #[must_use]
    pub const fn aws_default() -> Self {
        Self {
            included_iops: 3000,
            included_throughput_mbps: 125,
            excess_iops_rate_per_unit: None,
            excess_throughput_rate_per_unit: None,
        }
    }

    #[must_use]
    pub const fn with_excess_rates(self, iops_rate: i128, throughput_rate: i128) -> Self {
        Self {
            excess_iops_rate_per_unit: Some(iops_rate),
            excess_throughput_rate_per_unit: Some(throughput_rate),
            ..self
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidRate,
    MissingSourceRate,
    MissingTargetRate,
    MissingExcessRate,
    ArithmeticOverflow,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { delta: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg(not(inventory_verus))]
#[allow(clippy::collapsible_if)]
pub fn gp2_to_gp3_delta(
    vol: VolumeEvidence,
    gp2_rate: i128,
    gp3_rate: i128,
    baseline: Gp3Baseline,
) -> Result<i128, NotAssessedReason> {
    validate_quantities(vol)?;
    if gp2_rate < 0 || gp3_rate < 0 {
        return Err(NotAssessedReason::InvalidRate);
    }
    validate_baseline(baseline)?;
    let gp2_monthly = vol
        .provisioned_gib
        .checked_mul(gp2_rate)
        .ok_or(NotAssessedReason::ArithmeticOverflow)?;
    let mut gp3_monthly = vol
        .provisioned_gib
        .checked_mul(gp3_rate)
        .ok_or(NotAssessedReason::ArithmeticOverflow)?;

    if let Some(iops) = vol.provisioned_iops {
        if iops > baseline.included_iops {
            let excess = iops
                .checked_sub(baseline.included_iops)
                .ok_or(NotAssessedReason::ArithmeticOverflow)?;
            let rate = baseline
                .excess_iops_rate_per_unit
                .ok_or(NotAssessedReason::MissingExcessRate)?;
            let cost = excess
                .checked_mul(rate)
                .ok_or(NotAssessedReason::ArithmeticOverflow)?;
            gp3_monthly = gp3_monthly
                .checked_add(cost)
                .ok_or(NotAssessedReason::ArithmeticOverflow)?;
        }
    }
    if let Some(tp) = vol.provisioned_throughput_mbps {
        if tp > baseline.included_throughput_mbps {
            let excess = tp
                .checked_sub(baseline.included_throughput_mbps)
                .ok_or(NotAssessedReason::ArithmeticOverflow)?;
            let rate = baseline
                .excess_throughput_rate_per_unit
                .ok_or(NotAssessedReason::MissingExcessRate)?;
            let cost = excess
                .checked_mul(rate)
                .ok_or(NotAssessedReason::ArithmeticOverflow)?;
            gp3_monthly = gp3_monthly
                .checked_add(cost)
                .ok_or(NotAssessedReason::ArithmeticOverflow)?;
        }
    }
    gp2_monthly
        .checked_sub(gp3_monthly)
        .ok_or(NotAssessedReason::ArithmeticOverflow)
}

#[cfg(not(inventory_verus))]
pub fn io1_to_io2_delta(
    vol: VolumeEvidence,
    io1_rate: i128,
    io2_rate: i128,
    io1_iops_rate: Option<i128>,
    io2_iops_rate: Option<i128>,
) -> Result<i128, NotAssessedReason> {
    validate_quantities(vol)?;
    if io1_rate < 0
        || io2_rate < 0
        || io1_iops_rate.is_some_and(|rate| rate < 0)
        || io2_iops_rate.is_some_and(|rate| rate < 0)
    {
        return Err(NotAssessedReason::InvalidRate);
    }
    let io1_total = io1_rate
        .checked_mul(vol.provisioned_gib)
        .ok_or(NotAssessedReason::ArithmeticOverflow)?;
    let io2_total = io2_rate
        .checked_mul(vol.provisioned_gib)
        .ok_or(NotAssessedReason::ArithmeticOverflow)?;
    let storage_delta = io1_total
        .checked_sub(io2_total)
        .ok_or(NotAssessedReason::ArithmeticOverflow)?;

    match (vol.provisioned_iops, io1_iops_rate, io2_iops_rate) {
        (Some(iops), Some(r1), Some(r2)) => {
            let io1_iops_cost = r1
                .checked_mul(iops)
                .ok_or(NotAssessedReason::ArithmeticOverflow)?;
            let io2_iops_cost = r2
                .checked_mul(iops)
                .ok_or(NotAssessedReason::ArithmeticOverflow)?;
            let iops_delta = io1_iops_cost
                .checked_sub(io2_iops_cost)
                .ok_or(NotAssessedReason::ArithmeticOverflow)?;
            storage_delta
                .checked_add(iops_delta)
                .ok_or(NotAssessedReason::ArithmeticOverflow)
        }
        (Some(_), None, _) | (Some(_), _, None) => Err(NotAssessedReason::MissingExcessRate),
        (None, _, _) => Ok(storage_delta),
    }
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn classify(
    check: CheckId,
    vol: VolumeEvidence,
    rates: ClassRates,
    baseline: Gp3Baseline,
    threshold: i128,
) -> Classification {
    let eligible = match check {
        CheckId::Gp2ToGp3Delta => vol.volume_type == VolumeType::Gp2,
        CheckId::Io1ToIo2Delta => vol.volume_type == VolumeType::Io1,
    };
    if !eligible {
        return Classification::NotEligible;
    }
    match check {
        CheckId::Gp2ToGp3Delta => classify_gp2_to_gp3(vol, rates, baseline, threshold),
        CheckId::Io1ToIo2Delta => classify_io1_to_io2(vol, rates, threshold),
    }
}

#[cfg(not(inventory_verus))]
fn classify_gp2_to_gp3(
    vol: VolumeEvidence,
    rates: ClassRates,
    baseline: Gp3Baseline,
    threshold: i128,
) -> Classification {
    let gp2_rate = match rates.gp2_per_gib_month {
        Some(r) => r,
        None => return Classification::NotAssessed(NotAssessedReason::MissingSourceRate),
    };
    let gp3_rate = match rates.gp3_per_gib_month {
        Some(r) => r,
        None => return Classification::NotAssessed(NotAssessedReason::MissingTargetRate),
    };
    match gp2_to_gp3_delta(vol, gp2_rate, gp3_rate, baseline) {
        Ok(delta) => threshold_classification(delta, threshold),
        Err(reason) => Classification::NotAssessed(reason),
    }
}

#[cfg(not(inventory_verus))]
fn classify_io1_to_io2(vol: VolumeEvidence, rates: ClassRates, threshold: i128) -> Classification {
    let io1_rate = match rates.io1_per_gib_month {
        Some(r) => r,
        None => return Classification::NotAssessed(NotAssessedReason::MissingSourceRate),
    };
    let io2_rate = match rates.io2_per_gib_month {
        Some(r) => r,
        None => return Classification::NotAssessed(NotAssessedReason::MissingTargetRate),
    };
    match io1_to_io2_delta(
        vol,
        io1_rate,
        io2_rate,
        rates.io1_iops_rate_per_unit,
        rates.io2_iops_rate_per_unit,
    ) {
        Ok(delta) => threshold_classification(delta, threshold),
        Err(reason) => Classification::NotAssessed(reason),
    }
}

#[cfg(not(inventory_verus))]
fn validate_quantities(vol: VolumeEvidence) -> Result<(), NotAssessedReason> {
    if vol.provisioned_gib < 0
        || vol.provisioned_iops.is_some_and(|iops| iops < 0)
        || vol.provisioned_throughput_mbps.is_some_and(|tp| tp < 0)
    {
        return Err(NotAssessedReason::InvalidQuantity);
    }
    Ok(())
}

#[cfg(not(inventory_verus))]
fn validate_baseline(baseline: Gp3Baseline) -> Result<(), NotAssessedReason> {
    if baseline.included_iops < 0 || baseline.included_throughput_mbps < 0 {
        return Err(NotAssessedReason::InvalidQuantity);
    }
    if baseline
        .excess_iops_rate_per_unit
        .is_some_and(|rate| rate < 0)
        || baseline
            .excess_throughput_rate_per_unit
            .is_some_and(|rate| rate < 0)
    {
        return Err(NotAssessedReason::InvalidRate);
    }
    Ok(())
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn threshold_classification(delta: i128, threshold: i128) -> Classification {
    if super::micros::meets_threshold(delta, threshold) {
        Classification::Priced {
            monthly_savings: delta,
        }
    } else {
        Classification::BelowThreshold { delta }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const THRESHOLD: i128 = 100;

    fn gp2_vol(gib: i128) -> VolumeEvidence {
        VolumeEvidence {
            volume_type: VolumeType::Gp2,
            provisioned_gib: gib,
            provisioned_iops: None,
            provisioned_throughput_mbps: None,
        }
    }

    fn io1_vol(gib: i128, iops: Option<i128>) -> VolumeEvidence {
        VolumeEvidence {
            volume_type: VolumeType::Io1,
            provisioned_gib: gib,
            provisioned_iops: iops,
            provisioned_throughput_mbps: None,
        }
    }

    fn rates() -> ClassRates {
        ClassRates {
            gp2_per_gib_month: Some(10),
            gp3_per_gib_month: Some(8),
            io1_per_gib_month: Some(12),
            io2_per_gib_month: Some(9),
            io1_iops_rate_per_unit: Some(1),
            io2_iops_rate_per_unit: Some(1),
        }
    }

    fn baseline() -> Gp3Baseline {
        Gp3Baseline::aws_default()
    }

    fn priced_baseline() -> Gp3Baseline {
        Gp3Baseline::aws_default().with_excess_rates(1, 1)
    }

    #[test]
    fn gp2_to_gp3_priced_when_delta_meets_threshold() {
        let c = classify(
            CheckId::Gp2ToGp3Delta,
            gp2_vol(100),
            rates(),
            baseline(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 200
            }
        );
    }

    #[test]
    fn gp2_to_gp3_excess_iops_reduces_savings() {
        let vol = VolumeEvidence {
            provisioned_iops: Some(4000),
            ..gp2_vol(100)
        };
        let c = classify(
            CheckId::Gp2ToGp3Delta,
            vol,
            rates(),
            priced_baseline(),
            THRESHOLD,
        );
        assert_eq!(c, Classification::BelowThreshold { delta: -800 });
    }

    #[test]
    fn gp2_to_gp3_excess_throughput_reduces_savings() {
        let vol = VolumeEvidence {
            provisioned_throughput_mbps: Some(200),
            ..gp2_vol(100)
        };
        let c = classify(
            CheckId::Gp2ToGp3Delta,
            vol,
            rates(),
            priced_baseline(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 125
            }
        );
    }

    #[test]
    fn threshold_exact_equality_flags() {
        let c = classify(
            CheckId::Gp2ToGp3Delta,
            gp2_vol(50),
            rates(),
            baseline(),
            100,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 100
            }
        );
    }

    #[test]
    fn threshold_one_below_does_not_flag() {
        let c = classify(
            CheckId::Gp2ToGp3Delta,
            gp2_vol(49),
            rates(),
            baseline(),
            100,
        );
        assert_eq!(c, Classification::BelowThreshold { delta: 98 });
    }

    #[test]
    fn threshold_one_above_flags() {
        let c = classify(
            CheckId::Gp2ToGp3Delta,
            gp2_vol(101),
            rates(),
            baseline(),
            201,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 202
            }
        );
    }

    #[test]
    fn gp3_volume_is_not_eligible_for_gp2_check() {
        let vol = VolumeEvidence {
            volume_type: VolumeType::Gp3,
            ..gp2_vol(100)
        };
        assert_eq!(
            classify(CheckId::Gp2ToGp3Delta, vol, rates(), baseline(), THRESHOLD),
            Classification::NotEligible
        );
    }

    #[test]
    fn io1_volume_is_not_eligible_for_gp2_check() {
        let vol = io1_vol(100, None);
        assert_eq!(
            classify(CheckId::Gp2ToGp3Delta, vol, rates(), baseline(), THRESHOLD),
            Classification::NotEligible
        );
    }

    #[test]
    fn gp2_volume_is_not_eligible_for_io1_check() {
        assert_eq!(
            classify(
                CheckId::Io1ToIo2Delta,
                gp2_vol(100),
                rates(),
                baseline(),
                THRESHOLD
            ),
            Classification::NotEligible
        );
    }

    #[test]
    fn io1_to_io2_priced_storage_only() {
        let c = classify(
            CheckId::Io1ToIo2Delta,
            io1_vol(100, None),
            rates(),
            baseline(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 300
            }
        );
    }

    #[test]
    fn io1_to_io2_includes_iops_delta_when_proven() {
        let mut r = rates();
        r.io1_iops_rate_per_unit = Some(2);
        r.io2_iops_rate_per_unit = Some(1);
        let c = classify(
            CheckId::Io1ToIo2Delta,
            io1_vol(100, Some(5000)),
            r,
            baseline(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 5300
            }
        );
    }

    #[test]
    fn io1_to_io2_missing_iops_rate_is_not_assessed() {
        let mut r = rates();
        r.io1_iops_rate_per_unit = None;
        let c = classify(
            CheckId::Io1ToIo2Delta,
            io1_vol(100, Some(5000)),
            r,
            baseline(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingExcessRate)
        );
    }

    #[test]
    fn missing_source_rate_is_not_assessed() {
        let mut r = rates();
        r.gp2_per_gib_month = None;
        let c = classify(
            CheckId::Gp2ToGp3Delta,
            gp2_vol(100),
            r,
            baseline(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingSourceRate)
        );
    }

    #[test]
    fn missing_target_rate_is_not_assessed() {
        let mut r = rates();
        r.gp3_per_gib_month = None;
        let c = classify(
            CheckId::Gp2ToGp3Delta,
            gp2_vol(100),
            r,
            baseline(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingTargetRate)
        );
    }

    #[test]
    fn negative_quantity_is_not_assessed() {
        let c = classify(
            CheckId::Gp2ToGp3Delta,
            gp2_vol(-5),
            rates(),
            baseline(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn overflow_is_not_assessed_not_panicked() {
        let c = classify(
            CheckId::Gp2ToGp3Delta,
            gp2_vol(i128::MAX),
            ClassRates {
                gp2_per_gib_month: Some(i128::MAX),
                gp3_per_gib_month: Some(1),
                ..rates()
            },
            baseline(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
    }

    #[test]
    fn each_check_is_independent_and_single() {
        let vol = gp2_vol(100);
        let a = classify(CheckId::Gp2ToGp3Delta, vol, rates(), baseline(), THRESHOLD);
        let b = classify(CheckId::Io1ToIo2Delta, vol, rates(), baseline(), THRESHOLD);
        assert_eq!(
            a,
            Classification::Priced {
                monthly_savings: 200
            }
        );
        assert_eq!(b, Classification::NotEligible);
    }

    #[test]
    fn zero_delta_below_positive_threshold() {
        let r = ClassRates {
            gp2_per_gib_month: Some(8),
            gp3_per_gib_month: Some(8),
            ..rates()
        };
        let c = classify(
            CheckId::Gp2ToGp3Delta,
            gp2_vol(100),
            r,
            baseline(),
            THRESHOLD,
        );
        assert_eq!(c, Classification::BelowThreshold { delta: 0 });
    }

    #[test]
    fn check_id_strings_are_stable() {
        assert_eq!(CheckId::Gp2ToGp3Delta.as_str(), "webs02.gp2_to_gp3_delta");
        assert_eq!(CheckId::Io1ToIo2Delta.as_str(), "webs02.io1_to_io2_delta");
    }

    #[test]
    fn negative_iops_is_invalid_quantity_for_both_checks() {
        let io1 = io1_vol(100, Some(-1000));
        assert_eq!(
            classify(CheckId::Io1ToIo2Delta, io1, rates(), baseline(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        let gp2 = VolumeEvidence {
            provisioned_iops: Some(-1),
            ..gp2_vol(100)
        };
        assert_eq!(
            classify(CheckId::Gp2ToGp3Delta, gp2, rates(), baseline(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn negative_throughput_is_invalid_quantity() {
        let gp2 = VolumeEvidence {
            provisioned_throughput_mbps: Some(-1),
            ..gp2_vol(100)
        };
        assert_eq!(
            classify(CheckId::Gp2ToGp3Delta, gp2, rates(), baseline(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn negative_rates_are_invalid_rate_not_savings() {
        let r = ClassRates {
            gp3_per_gib_month: Some(-8),
            ..rates()
        };
        assert_eq!(
            classify(
                CheckId::Gp2ToGp3Delta,
                gp2_vol(100),
                r,
                baseline(),
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
        let next_r = ClassRates {
            io2_per_gib_month: Some(-9),
            ..rates()
        };
        assert_eq!(
            classify(
                CheckId::Io1ToIo2Delta,
                io1_vol(100, None),
                next_r,
                baseline(),
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
        let pending_rate = ClassRates {
            io2_iops_rate_per_unit: Some(-1),
            ..rates()
        };
        assert_eq!(
            classify(
                CheckId::Io1ToIo2Delta,
                io1_vol(100, Some(1000)),
                pending_rate,
                baseline(),
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
    }

    #[test]
    fn negative_baseline_fields_are_rejected() {
        let b = Gp3Baseline {
            included_iops: -1,
            ..priced_baseline()
        };
        assert_eq!(
            classify(CheckId::Gp2ToGp3Delta, gp2_vol(100), rates(), b, THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        let next_b = Gp3Baseline::aws_default().with_excess_rates(-1, 1);
        assert_eq!(
            classify(
                CheckId::Gp2ToGp3Delta,
                gp2_vol(100),
                rates(),
                next_b,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
    }

    #[test]
    fn non_positive_threshold_never_prices_zero_or_loss() {
        let same = ClassRates {
            gp2_per_gib_month: Some(8),
            gp3_per_gib_month: Some(8),
            ..rates()
        };
        assert_eq!(
            classify(CheckId::Gp2ToGp3Delta, gp2_vol(100), same, baseline(), 0),
            Classification::BelowThreshold { delta: 0 }
        );
        let loss = ClassRates {
            gp2_per_gib_month: Some(8),
            gp3_per_gib_month: Some(10),
            ..rates()
        };
        assert_eq!(
            classify(
                CheckId::Gp2ToGp3Delta,
                gp2_vol(100),
                loss,
                baseline(),
                -1000
            ),
            Classification::BelowThreshold { delta: -200 }
        );
        assert_eq!(
            threshold_classification(1, 0),
            Classification::Priced { monthly_savings: 1 }
        );
    }

    #[test]
    fn unresolved_excess_rate_is_missing_excess_rate() {
        let iops = VolumeEvidence {
            provisioned_iops: Some(4000),
            ..gp2_vol(100)
        };
        assert_eq!(
            classify(CheckId::Gp2ToGp3Delta, iops, rates(), baseline(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::MissingExcessRate)
        );
        let tp = VolumeEvidence {
            provisioned_throughput_mbps: Some(200),
            ..gp2_vol(100)
        };
        assert_eq!(
            classify(CheckId::Gp2ToGp3Delta, tp, rates(), baseline(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::MissingExcessRate)
        );
        let at_baseline = VolumeEvidence {
            provisioned_iops: Some(3000),
            provisioned_throughput_mbps: Some(125),
            ..gp2_vol(100)
        };
        assert_eq!(
            classify(
                CheckId::Gp2ToGp3Delta,
                at_baseline,
                rates(),
                baseline(),
                THRESHOLD
            ),
            Classification::Priced {
                monthly_savings: 200
            }
        );
    }
}

#[cfg(kani)]
mod kani_proofs;
