//! webs02 — EBS storage-class delta waste checks: `gp2 → gp3` and `io1 → io2`.
//!
//! Pure, deterministic, table-driven; no I/O. Pricing is joined only on proven
//! quantities: resolved per-unit monthly rates are supplied as evidence. Missing
//! required evidence yields [`Classification::NotAssessed`], never a zero, a
//! negative, or a savings claim. A hygiene flag alone never produces a billing
//! claim — the priced component is the computed monthly delta itself.
//!
//! Each check ID is isolated: a volume only ever matches the check whose source
//! class it actually uses, and only its own evidence and priced component are
//! emitted.

#[cfg(inventory_verus)]
use vstd::prelude::*;

// =====================================================================
// Verus-native definitions. Types and the pure core live inside `verus!` so
// Verus derives PartialEq/Eq structurally and reduces concrete equality on the
// witnesses in specs/verus/proofAiwebs02.rs.
// =====================================================================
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

/// All six rates resolved — mirrors cargo `ClassRates::fully_proven`.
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

/// Mirrors cargo `Gp3Baseline::aws_default`: structural inclusions only, excess
/// rates unresolved.
pub open spec fn baseline_default() -> Gp3Baseline {
    Gp3Baseline {
        included_iops: 3000,
        included_throughput_mbps: 125,
        excess_iops_rate_per_unit: None,
        excess_throughput_rate_per_unit: None,
    }
}

/// `None` or a non-negative value.
pub open spec fn opt_nonneg(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

/// Mirrors cargo `validate_quantities`.
pub open spec fn quantities_valid(vol: VolumeEvidence) -> bool {
    vol.provisioned_gib >= 0 && opt_nonneg(vol.provisioned_iops)
        && opt_nonneg(vol.provisioned_throughput_mbps)
}

/// Mirrors the quantity half of cargo `validate_baseline`.
pub open spec fn baseline_quantities_valid(b: Gp3Baseline) -> bool {
    b.included_iops >= 0 && b.included_throughput_mbps >= 0
}

/// Mirrors the rate half of cargo `validate_baseline`.
pub open spec fn baseline_rates_valid(b: Gp3Baseline) -> bool {
    opt_nonneg(b.excess_iops_rate_per_unit) && opt_nonneg(b.excess_throughput_rate_per_unit)
}

/// True when every excess the volume needs above the gp3 baseline has a rate.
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

/// The single threshold decision: a strictly positive delta at or above the
/// threshold flags; anything else does not.
pub open spec fn threshold_classification(delta: int, threshold: int) -> Classification {
    if delta > 0 && delta >= threshold {
        Classification::Priced { monthly_savings: delta }
    } else {
        Classification::BelowThreshold { delta }
    }
}

/// gp2→gp3 monthly delta with excess IOPS/throughput priced above the free baseline.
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

/// io1→io2 monthly delta; the IOPS term is added only when all three are proven.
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

/// One (check, volume) classification, mirroring cargo `classify` ordering exactly:
/// eligibility gate, source rate, target rate, quantity, then the delta+threshold.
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

/// The either-side invariant holds for every delta/threshold pair: a Priced result
/// always has positive savings >= threshold and equals the delta; a
/// BelowThreshold result always has delta < threshold or a non-positive delta.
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

} // verus!

// =====================================================================
// Cargo-native definitions (mirror the verus versions above).
// =====================================================================

/// Stable check IDs — one per storage-class delta.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// gp2 volume where gp3 is cheaper for the proven quantity.
    Gp2ToGp3Delta,
    /// io1 volume where io2 is cheaper for the proven quantity.
    Io1ToIo2Delta,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::Gp2ToGp3Delta => "webs02.gp2_to_gp3_delta",
            CheckId::Io1ToIo2Delta => "webs02.io1_to_io2_delta",
        }
    }
}

/// EBS volume classes this slice distinguishes.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeType {
    Gp2,
    Gp3,
    Io1,
    Io2,
}

/// Proven per-volume evidence. All quantities are proven; absent means unknown,
/// never zero.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VolumeEvidence {
    pub volume_type: VolumeType,
    /// Provisioned GiB (whole units, scaled 1:1).
    pub provisioned_gib: i128,
    /// Provisioned IOPS when separately proven; `None` when not observed.
    pub provisioned_iops: Option<i128>,
    /// Provisioned throughput MB/s when proven; `None` when not observed.
    pub provisioned_throughput_mbps: Option<i128>,
}

/// Resolved monthly rates, each proven from the price list for the volume's
/// region/term. `None` means the rate was not resolved — that volume is then
/// not-assessed for the affected check rather than priced at a guess.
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
    /// Synthetic fixture: all six rates resolved with placeholder values. Test
    /// and proof builds only; production callers must supply resolved rates.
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

/// gp3 free-baseline inclusions plus the excess rates applied above them.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gp3Baseline {
    /// IOPS included free with gp3 (AWS baseline: 3000).
    pub included_iops: i128,
    /// Throughput MB/s included free with gp3 (AWS baseline: 125).
    pub included_throughput_mbps: i128,
    /// Monthly cost per excess IOPS above the baseline, as resolved from the
    /// price list; `None` when not resolved.
    pub excess_iops_rate_per_unit: Option<i128>,
    /// Monthly cost per excess MB/s above the baseline, as resolved from the
    /// price list; `None` when not resolved.
    pub excess_throughput_rate_per_unit: Option<i128>,
}

#[cfg(not(inventory_verus))]
impl Gp3Baseline {
    /// AWS published gp3 structural inclusions (3000 IOPS, 125 MB/s). The excess
    /// rates vary by Region and are not known here, so they start unresolved:
    /// a volume above the baseline is `MissingExcessRate` until they are set.
    pub const fn aws_default() -> Self {
        Self {
            included_iops: 3000,
            included_throughput_mbps: 125,
            excess_iops_rate_per_unit: None,
            excess_throughput_rate_per_unit: None,
        }
    }

    /// The same inclusions with resolved excess IOPS and throughput rates.
    pub const fn with_excess_rates(self, iops_rate: i128, throughput_rate: i128) -> Self {
        Self {
            excess_iops_rate_per_unit: Some(iops_rate),
            excess_throughput_rate_per_unit: Some(throughput_rate),
            ..self
        }
    }
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    /// A provisioned quantity (GiB, IOPS, throughput) or a baseline inclusion
    /// is negative.
    InvalidQuantity,
    /// A resolved per-unit rate is negative.
    InvalidRate,
    /// The source class per-unit rate was not resolved.
    MissingSourceRate,
    /// The target class per-unit rate was not resolved.
    MissingTargetRate,
    /// An IOPS/throughput excess was needed but its rate was not resolved.
    MissingExcessRate,
    /// A required multiply/add/subtract would overflow i128.
    ArithmeticOverflow,
}

/// The outcome for one (check, volume) pair.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Priced monthly savings from moving to the target class.
    Priced { monthly_savings: i128 },
    /// Delta computed but strictly below the flag threshold.
    BelowThreshold { delta: i128 },
    /// Evidence insufficient — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// Volume type does not match this check's source class.
    NotEligible,
}

/// Monthly gp2→gp3 delta = gp2 storage cost − gp3 storage cost, where gp3 cost
/// adds excess IOPS/throughput priced above the free baseline.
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

/// Monthly io1→io2 delta = io1 cost − io2 cost. Storage component is the
/// per-GiB rate difference; the IOPS component is added only when both IOPS
/// rates and the provisioned IOPS are proven.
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

/// Classify one volume against one check. Returns `NotEligible` when the volume
/// class does not match the check's source, `NotAssessed` when required evidence
/// is missing, otherwise the threshold comparison decides `Priced` vs
/// `BelowThreshold`.
#[cfg(not(inventory_verus))]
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

/// Every provisioned quantity must be non-negative; absent means unknown, not zero.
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

/// Baseline inclusions must be non-negative quantities and any resolved excess
/// rate must be non-negative.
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

/// The single threshold decision: a strictly positive delta at or above the
/// threshold flags; anything else (below threshold, zero or negative) does
/// not, so a non-positive threshold can never turn a zero or a loss into a
/// savings claim.
#[cfg(not(inventory_verus))]
pub fn threshold_classification(delta: i128, threshold: i128) -> Classification {
    if delta > 0 && delta >= threshold {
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

    /// The AWS inclusions with placeholder excess rates resolved.
    fn priced_baseline() -> Gp3Baseline {
        Gp3Baseline::aws_default().with_excess_rates(1, 1)
    }

    // ---- gp2 -> gp3 happy path ----

    #[test]
    fn gp2_to_gp3_priced_when_delta_meets_threshold() {
        // 100 GiB gp2 @10 = 1000; gp3 @8 = 800; delta = 200 >= 100.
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
        // 100 GiB gp2 @10 = 1000. gp3 @8 = 800 + excess IOPS (4000-3000)*1 = 1000 => 1800.
        // delta = 1000 - 1800 = -800 < 100 => BelowThreshold (gp3 costs more here).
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
        // 100 GiB gp2 @10 = 1000. gp3 @8 = 800 + excess tp (200-125)*1 = 75 => 875.
        // delta = 125 >= 100 => Priced.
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

    // ---- threshold exactness on both sides ----

    #[test]
    fn threshold_exact_equality_flags() {
        // delta exactly == threshold => Priced. gp2 @10, gp3 @8, 50 GiB => delta 100.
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
        // delta 98 < 100 => BelowThreshold. gp2 @10, gp3 @8, 49 GiB => delta 98.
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
        // delta 202 >= 201 => Priced. gp2 @10, gp3 @8, 101 GiB => delta 202.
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

    // ---- eligibility isolation ----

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

    // ---- io1 -> io2 ----

    #[test]
    fn io1_to_io2_priced_storage_only() {
        // 100 GiB io1 @12 = 1200; io2 @9 = 900; no iops => delta 300 >= 100.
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
        // storage delta 300; iops rates differ to show the term matters.
        // io1 iops rate 2, io2 rate 1, iops 5000 => iops delta 5000. total 5300.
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
        // provisioned iops present but io1 iops rate missing => NotAssessed.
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

    // ---- not-assessed gating (adverse cases) ----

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

    // ---- no double counting: one check yields one classification ----

    #[test]
    fn each_check_is_independent_and_single() {
        let vol = gp2_vol(100);
        let a = classify(CheckId::Gp2ToGp3Delta, vol, rates(), baseline(), THRESHOLD);
        let b = classify(CheckId::Io1ToIo2Delta, vol, rates(), baseline(), THRESHOLD);
        // gp2 volume: gp2 check prices it, io1 check says not eligible. Exactly one priced.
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
        // gp2 @8 gp3 @8 => delta 0 < 100 => BelowThreshold, not Priced.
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

    // ---- audit: negative inputs, threshold sign, unresolved excess rates ----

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
        // A negative gp3 rate would otherwise invent gp2 -> gp3 savings.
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
        let r = ClassRates {
            io2_per_gib_month: Some(-9),
            ..rates()
        };
        assert_eq!(
            classify(
                CheckId::Io1ToIo2Delta,
                io1_vol(100, None),
                r,
                baseline(),
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
        let r = ClassRates {
            io2_iops_rate_per_unit: Some(-1),
            ..rates()
        };
        assert_eq!(
            classify(
                CheckId::Io1ToIo2Delta,
                io1_vol(100, Some(1000)),
                r,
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
        let b = Gp3Baseline::aws_default().with_excess_rates(-1, 1);
        assert_eq!(
            classify(CheckId::Gp2ToGp3Delta, gp2_vol(100), rates(), b, THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
    }

    #[test]
    fn non_positive_threshold_never_prices_zero_or_loss() {
        // delta 0 with threshold 0, and delta -200 with threshold -1000.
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
        // At or under the free baseline no excess rate is needed.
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
