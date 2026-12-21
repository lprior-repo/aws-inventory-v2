//! Pure policy decisions for the two EC2 savings checks.
//!
//! This module deliberately contains no AWS, currency, or report types.  The
//! production adapter proves the quantities and currency before calling it;
//! the Verus proof includes this exact file.

#[cfg(inventory_verus)]
use vstd::prelude::*;

macro_rules! wec203_core {
    ($($item:item)*) => {
        #[cfg(inventory_verus)]
        verus! { $($item)* }
        $(
            #[cfg(not(inventory_verus))]
            $item
        )*
    };
}

wec203_core! {
    pub const MONEY_SCALE: i128 = 10_000_000_000;
    pub const MILLIS_PER_HOUR: i128 = 3_600_000;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum CheckId {
        LegacyGenerationPriceGap,
        BurstableCreditPremium,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Family {
        GeneralPurpose,
        ComputeOptimized,
        MemoryOptimized,
        Burstable,
        Other,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Generation {
        Legacy,
        Current,
        Unknown,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum SizeCode {
        Nano,
        Micro,
        Small,
        Medium,
        Large,
        Xlarge,
        X2large,
        X3large,
        X4large,
        X5large,
        X6large,
        X8large,
        X9large,
        X10large,
        X12large,
        X16large,
        X18large,
        X24large,
        X32large,
        X48large,
        X56large,
        X112large,
        Metal,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct InstanceProfile {
        pub family: Family,
        pub generation: Generation,
        /// Classification of the full validated size token.
        pub size_code: SizeCode,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ReportPeriod {
        Hourly,
        Daily,
        Weekly,
        Monthly,
        Quarterly,
        Annual,
    }

    /// The only report period established by the policy's fixed 720-hour
    /// observation window.
    #[cfg_attr(inventory_verus, verus_verify(dual_spec, open))]
    #[cfg_attr(
        inventory_verus,
        verus_spec(returns report_period_matches_window_spec(period, lookback_hours),)
    )]
    pub fn report_period_matches_window(
        period: ReportPeriod,
        lookback_hours: Option<i128>,
    ) -> bool {
        period == ReportPeriod::Monthly && lookback_hours == Some(720)
    }

    #[cfg(inventory_verus)]
    pub open spec fn report_period_matches_window_spec(
        period: ReportPeriod,
        lookback_hours: Option<i128>,
    ) -> bool {
        period == ReportPeriod::Monthly && lookback_hours == Some(720)
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Exclusion {
        Protection,
        Retention,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum NotAssessedReason {
        MissingObservation,
        InvalidObservation,
        ShortObservationWindow,
        InvalidConfig,
        MissingBilledHours,
        MissingCreditHours,
        MissingSourcePrice,
        MissingTargetPrice,
        MissingTargetType,
        MissingCreditCharge,
        InvalidTarget,
        InvalidUnit,
        InvalidQuantity,
        ArithmeticOverflow,
    }

    #[cfg_attr(flux, flux::refined_by(kind: int, amount: int))]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Classification {
        #[cfg_attr(flux, flux::variant((i128[@amount]) -> Classification[0, amount]))]
        Priced { savings_scaled: i128 },
        #[cfg_attr(flux, flux::variant((i128[@amount]) -> Classification[1, amount]))]
        BelowThreshold { delta_scaled: i128 },
        #[cfg_attr(flux, flux::variant((NotAssessedReason) -> Classification[2, 0]))]
        NotAssessed(NotAssessedReason),
        #[cfg_attr(flux, flux::variant(Classification[3, 0]))]
        NotEligible,
        #[cfg_attr(flux, flux::variant(Classification[4, 0]))]
        Excluded,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Remediation {
        UpgradeLegacyInstance,
        ReclaimBurstableCredit,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum PricingSource {
        LegacyPriceIndex,
        BilledCreditLedger,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum PricingUnit {
        HourlyCost,
        CreditCharge,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum SavingsSignal {
        GenerationCostDelta,
        CreditPremium,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct CheckSpec {
        pub id: CheckId,
        pub source: PricingSource,
        pub unit: PricingUnit,
        pub signal: SavingsSignal,
        pub default_threshold_scaled: i128,
        pub remediation: Remediation,
    }

    const LEGACY_GENERATION_PRICE_GAP_SPEC: CheckSpec = CheckSpec {
        id: CheckId::LegacyGenerationPriceGap,
        source: PricingSource::LegacyPriceIndex,
        unit: PricingUnit::HourlyCost,
        signal: SavingsSignal::GenerationCostDelta,
        default_threshold_scaled: MONEY_SCALE,
        remediation: Remediation::UpgradeLegacyInstance,
    };

    const BURSTABLE_CREDIT_PREMIUM_SPEC: CheckSpec = CheckSpec {
        id: CheckId::BurstableCreditPremium,
        source: PricingSource::BilledCreditLedger,
        unit: PricingUnit::CreditCharge,
        signal: SavingsSignal::CreditPremium,
        default_threshold_scaled: MONEY_SCALE,
        remediation: Remediation::ReclaimBurstableCredit,
    };

    pub const CHECK_TABLE: [CheckSpec; 2] = [
        LEGACY_GENERATION_PRICE_GAP_SPEC,
        BURSTABLE_CREDIT_PREMIUM_SPEC,
    ];

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct PolicyConfig {
        pub required_lookback_hours: i128,
        pub savings_threshold_scaled: i128,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ObservationWindow {
        pub start_ms: i64,
        pub end_ms: i64,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct EvidenceFacts {
        pub observation: Option<ObservationWindow>,
        pub billed_hours_scaled: Option<i128>,
        pub legacy_cost_scaled: Option<i128>,
        pub target_cost_scaled: Option<i128>,
        pub credit_hours_scaled: Option<i128>,
        pub credit_cost_scaled: Option<i128>,
        pub exclusion: Option<Exclusion>,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Assessment {
        pub check_id: CheckId,
        pub classification: Classification,
        pub lookback_hours: Option<i128>,
        pub remediation: Option<Remediation>,
    }

    pub fn check_spec(id: CheckId) -> &'static CheckSpec {
        match id {
            CheckId::LegacyGenerationPriceGap => &LEGACY_GENERATION_PRICE_GAP_SPEC,
            CheckId::BurstableCreditPremium => &BURSTABLE_CREDIT_PREMIUM_SPEC,
        }
    }

    pub fn registration_entries() -> &'static [CheckSpec; 2] {
        &CHECK_TABLE
    }

    fn not_assessed(id: CheckId, reason: NotAssessedReason, hours: Option<i128>) -> Assessment {
        Assessment {
            check_id: id,
            classification: Classification::NotAssessed(reason),
            lookback_hours: hours,
            remediation: None,
        }
    }

    fn observation_hours(window: ObservationWindow) -> Result<i128, NotAssessedReason> {
        if window.end_ms < window.start_ms {
            return Err(NotAssessedReason::InvalidObservation);
        }
        let duration = i128::from(window.end_ms)
            .checked_sub(i128::from(window.start_ms))
            .ok_or(NotAssessedReason::ArithmeticOverflow)?;
        if duration % MILLIS_PER_HOUR != 0 {
            return Err(NotAssessedReason::InvalidObservation);
        }
        duration
            .checked_div(MILLIS_PER_HOUR)
            .ok_or(NotAssessedReason::ArithmeticOverflow)
    }

    pub fn eligible(id: CheckId, profile: InstanceProfile) -> bool {
        match id {
            CheckId::LegacyGenerationPriceGap => {
                profile.family == Family::GeneralPurpose
                    && profile.generation == Generation::Legacy
            }
            CheckId::BurstableCreditPremium => profile.family == Family::Burstable,
        }
    }

    #[cfg_attr(flux, flux::sig(fn(hours: i128, lookback_scaled: i128) -> bool{v: v == (hours >= 0 && hours <= lookback_scaled)}))]
    pub fn quantity_within_scaled_lookback(hours: i128, lookback_scaled: i128) -> bool {
        hours >= 0 && hours <= lookback_scaled
    }

    fn valid_quantities(
        hours: i128,
        lookback: i128,
    ) -> Result<i128, NotAssessedReason> {
        let lookback_scaled = lookback
            .checked_mul(MONEY_SCALE)
            .ok_or(NotAssessedReason::ArithmeticOverflow)?;
        if !quantity_within_scaled_lookback(hours, lookback_scaled) {
            return Err(NotAssessedReason::InvalidQuantity);
        }
        Ok(lookback_scaled)
    }

    fn target_matches(
        deployed: InstanceProfile,
        target: Option<InstanceProfile>,
    ) -> Result<InstanceProfile, NotAssessedReason> {
        let Some(target) = target else {
            return Err(NotAssessedReason::MissingTargetType);
        };
        if target.family != Family::GeneralPurpose
            || target.generation != Generation::Current
            || target.size_code != deployed.size_code
        {
            return Err(NotAssessedReason::InvalidTarget);
        }
        Ok(target)
    }

    #[cfg_attr(flux, flux::sig(fn(delta: i128, threshold: i128) -> Classification[
        if delta > 0 && delta >= threshold { 0, delta } else { 1, delta }
    ]))]
    pub fn delta_classification(delta: i128, threshold: i128) -> Classification {
        if delta > 0 && delta >= threshold {
            Classification::Priced {
                savings_scaled: delta,
            }
        } else {
            Classification::BelowThreshold {
                delta_scaled: delta,
            }
        }
    }


    fn legacy_classification(
        deployed: InstanceProfile,
        target: Option<InstanceProfile>,
        facts: EvidenceFacts,
        config: PolicyConfig,
        lookback: i128,
    ) -> Classification {
        let _target = match target_matches(deployed, target) {
            Ok(target) => target,
            Err(reason) => return Classification::NotAssessed(reason),
        };
        let Some(hours) = facts.billed_hours_scaled else {
            return Classification::NotAssessed(NotAssessedReason::MissingBilledHours);
        };
        if valid_quantities(hours, lookback).is_err() {
            return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
        }
        let Some(source) = facts.legacy_cost_scaled else {
            return Classification::NotAssessed(NotAssessedReason::MissingSourcePrice);
        };
        let Some(destination) = facts.target_cost_scaled else {
            return Classification::NotAssessed(NotAssessedReason::MissingTargetPrice);
        };
        if source < 0 || destination < 0 {
            return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
        }
        if hours == 0 && (source != 0 || destination != 0) {
            return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
        }
        let Some(delta) = source.checked_sub(destination) else {
            return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
        };
        delta_classification(delta, config.savings_threshold_scaled)
    }

    // No EvidenceFacts shape carries an authoritative surplus-credit record
    // bound to the deployed subject and window, so every input remains unpriced.
    #[cfg_attr(flux, flux::sig(fn(facts: EvidenceFacts, config: PolicyConfig, lookback: i128) -> Classification[2, 0]))]
    pub fn burstable_classification(
        _facts: EvidenceFacts,
        _config: PolicyConfig,
        _lookback: i128,
    ) -> Classification {
        Classification::NotAssessed(NotAssessedReason::MissingCreditCharge)
    }

    pub fn classify(
        id: CheckId,
        deployed: InstanceProfile,
        target: Option<InstanceProfile>,
        facts: EvidenceFacts,
        config: PolicyConfig,
    ) -> Assessment {
        if !eligible(id, deployed) {
            return Assessment {
                check_id: id,
                classification: Classification::NotEligible,
                lookback_hours: None,
                remediation: None,
            };
        }
        if facts.exclusion.is_some() {
            return Assessment {
                check_id: id,
                classification: Classification::Excluded,
                lookback_hours: None,
                remediation: None,
            };
        }
        if config.required_lookback_hours < 0 || config.savings_threshold_scaled < 0 {
            return not_assessed(
                id,
                NotAssessedReason::InvalidConfig,
                None,
            );
        }
        let Some(window) = facts.observation else {
            return not_assessed(
                id,
                NotAssessedReason::MissingObservation,
                None,
            );
        };
        let lookback = match observation_hours(window) {
            Ok(hours) => hours,
            Err(reason) => {
                return not_assessed(id, reason, None);
            }
        };
        if lookback < config.required_lookback_hours {
            return not_assessed(
                id,
                NotAssessedReason::ShortObservationWindow,
                Some(lookback),
            );
        }
        let classification = match id {
            CheckId::LegacyGenerationPriceGap => {
                legacy_classification(deployed, target, facts, config, lookback)
            }
            CheckId::BurstableCreditPremium => burstable_classification(facts, config, lookback),
        };
        let remediation = match classification {
            Classification::Priced { .. } => Some(check_spec(id).remediation),
            _ => None,
        };
        Assessment {
            check_id: id,
            classification,
            lookback_hours: Some(lookback),
            remediation,
        }
    }
}

/// Map the family and size tokens shared by the production adapter and proofs.
/// Keeping this as one executable avoids a second, divergent specification model.
#[cfg_attr(inventory_verus, verus_verify(dual_spec, open))]
#[cfg_attr(inventory_verus, verus_spec(returns profile_for_parts(family_token, size),))]
pub fn profile_for_parts(family_token: &str, size: &str) -> Option<InstanceProfile> {
    let size_code = if size == "nano" {
        SizeCode::Nano
    } else if size == "micro" {
        SizeCode::Micro
    } else if size == "small" {
        SizeCode::Small
    } else if size == "medium" {
        SizeCode::Medium
    } else if size == "large" {
        SizeCode::Large
    } else if size == "xlarge" {
        SizeCode::Xlarge
    } else if size == "2xlarge" {
        SizeCode::X2large
    } else if size == "3xlarge" {
        SizeCode::X3large
    } else if size == "4xlarge" {
        SizeCode::X4large
    } else if size == "5xlarge" {
        SizeCode::X5large
    } else if size == "6xlarge" {
        SizeCode::X6large
    } else if size == "8xlarge" {
        SizeCode::X8large
    } else if size == "9xlarge" {
        SizeCode::X9large
    } else if size == "10xlarge" {
        SizeCode::X10large
    } else if size == "12xlarge" {
        SizeCode::X12large
    } else if size == "16xlarge" {
        SizeCode::X16large
    } else if size == "18xlarge" {
        SizeCode::X18large
    } else if size == "24xlarge" {
        SizeCode::X24large
    } else if size == "32xlarge" {
        SizeCode::X32large
    } else if size == "48xlarge" {
        SizeCode::X48large
    } else if size == "56xlarge" {
        SizeCode::X56large
    } else if size == "112xlarge" {
        SizeCode::X112large
    } else if size == "metal" {
        SizeCode::Metal
    } else {
        return None;
    };
    let (family, generation) = if family_token == "m1"
        || family_token == "m2"
        || family_token == "m3"
        || family_token == "c1"
        || family_token == "c3"
        || family_token == "r3"
        || family_token == "r4"
    {
        let family = if family_token == "c1" || family_token == "c3" {
            Family::ComputeOptimized
        } else if family_token == "r3" || family_token == "r4" {
            Family::MemoryOptimized
        } else {
            Family::GeneralPurpose
        };
        (family, Generation::Legacy)
    } else if family_token == "m4"
        || family_token == "m5"
        || family_token == "m6g"
        || family_token == "m7g"
        || family_token == "m8g"
        || family_token == "c4"
        || family_token == "c5"
        || family_token == "r5"
    {
        let family = if family_token == "c4" || family_token == "c5" {
            Family::ComputeOptimized
        } else if family_token == "r5" {
            Family::MemoryOptimized
        } else {
            Family::GeneralPurpose
        };
        (family, Generation::Current)
    } else if family_token == "t1"
        || family_token == "t2"
        || family_token == "t3"
        || family_token == "t3a"
        || family_token == "t4g"
    {
        (Family::Burstable, Generation::Current)
    } else {
        return None;
    };
    Some(InstanceProfile {
        family,
        generation,
        size_code,
    })
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LegacyGenerationPriceGap => "legacy-generation-price-gap",
            Self::BurstableCreditPremium => "burstable-credit-premium",
        }
    }
}

#[cfg(not(inventory_verus))]
impl Remediation {
    pub fn guidance(self) -> &'static str {
        match self {
            Self::UpgradeLegacyInstance => {
                "Compare the legacy instance with the same-size current generation; review the price delta before changing capacity."
            }
            Self::ReclaimBurstableCredit => {
                "Review unused burstable credit charges and reclaim or right-size the instance after confirming billed credit hours."
            }
        }
    }
}

#[cfg(not(inventory_verus))]
impl Assessment {
    pub fn savings_scaled(self) -> Option<i128> {
        match self.classification {
            Classification::Priced { savings_scaled } => Some(savings_scaled),
            _ => None,
        }
    }

    pub fn is_priced(self) -> bool {
        self.savings_scaled().is_some()
    }
}
