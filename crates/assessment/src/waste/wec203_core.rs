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

    #[cfg_attr(inventory_verus, derive(Structural))]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum CheckId {
        LegacyGenerationPriceGap,
        BurstableCreditPremium,
    }

    #[cfg_attr(inventory_verus, derive(Structural))]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Family {
        GeneralPurpose,
        ComputeOptimized,
        MemoryOptimized,
        Burstable,
        Other,
    }

    #[cfg_attr(inventory_verus, derive(Structural))]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Generation {
        Legacy,
        Current,
        Unknown,
    }

    #[cfg_attr(inventory_verus, derive(Structural))]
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

    #[cfg_attr(inventory_verus, derive(Structural))]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct InstanceProfile {
        pub family: Family,
        pub generation: Generation,
        pub size_code: SizeCode,
    }

    #[cfg_attr(inventory_verus, derive(Structural))]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ReportPeriod {
        Hourly,
        Daily,
        Weekly,
        Monthly,
        Quarterly,
        Annual,
    }

    #[cfg_attr(inventory_verus, derive(Structural))]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Exclusion {
        Protection,
        Retention,
    }

    #[cfg_attr(inventory_verus, derive(Structural))]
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

    #[cfg_attr(inventory_verus, derive(Structural))]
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

    #[cfg_attr(inventory_verus, derive(Structural))]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Remediation {
        UpgradeLegacyInstance,
        ReclaimBurstableCredit,
    }

    #[cfg_attr(inventory_verus, derive(Structural))]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum PricingSource {
        LegacyPriceIndex,
        BilledCreditLedger,
    }

    #[cfg_attr(inventory_verus, derive(Structural))]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum PricingUnit {
        HourlyCost,
        CreditCharge,
    }

    #[cfg_attr(inventory_verus, derive(Structural))]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum SavingsSignal {
        GenerationCostDelta,
        CreditPremium,
    }

    #[cfg_attr(inventory_verus, derive(Structural))]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct CheckSpec {
        pub id: CheckId,
        pub source: PricingSource,
        pub unit: PricingUnit,
        pub signal: SavingsSignal,
        pub default_threshold_scaled: i128,
        pub remediation: Remediation,
    }
    pub const LEGACY_GENERATION_PRICE_GAP_SPEC: CheckSpec = CheckSpec {
        id: CheckId::LegacyGenerationPriceGap,
        source: PricingSource::LegacyPriceIndex,
        unit: PricingUnit::HourlyCost,
        signal: SavingsSignal::GenerationCostDelta,
        default_threshold_scaled: MONEY_SCALE,
        remediation: Remediation::UpgradeLegacyInstance,
    };
    pub const BURSTABLE_CREDIT_PREMIUM_SPEC: CheckSpec = CheckSpec {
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

    #[cfg_attr(inventory_verus, derive(Structural))]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct PolicyConfig {
        pub required_lookback_hours: i128,
        pub savings_threshold_scaled: i128,
    }

    #[cfg_attr(inventory_verus, derive(Structural))]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ObservationWindow {
        pub start_ms: i64,
        pub end_ms: i64,
    }

    #[cfg_attr(inventory_verus, derive(Structural))]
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

    #[cfg_attr(inventory_verus, derive(Structural))]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Assessment {
        pub check_id: CheckId,
        pub classification: Classification,
        pub lookback_hours: Option<i128>,
        pub remediation: Option<Remediation>,
    }

    #[must_use]
    pub fn check_spec(id: CheckId) -> &'static CheckSpec {
        match id {
            CheckId::LegacyGenerationPriceGap => &LEGACY_GENERATION_PRICE_GAP_SPEC,
            CheckId::BurstableCreditPremium => &BURSTABLE_CREDIT_PREMIUM_SPEC,
        }
    }

    #[must_use]
    pub fn registration_entries() -> &'static [CheckSpec; 2] {
        &CHECK_TABLE
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == (Assessment {
        check_id: id,
        classification: Classification::NotAssessed(reason),
        lookback_hours: hours,
        remediation: None,
    }),))]
    fn not_assessed(id: CheckId, reason: NotAssessedReason, hours: Option<i128>) -> Assessment {
        Assessment {
            check_id: id,
            classification: Classification::NotAssessed(reason),
            lookback_hours: hours,
            remediation: None,
        }
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == observation_hours_spec(window),))]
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

    #[cfg_attr(inventory_verus, verifier::when_used_as_spec(eligible_spec))]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == eligible_spec(id, profile),))]
    #[must_use]
    pub fn eligible(id: CheckId, profile: InstanceProfile) -> bool {
        match id {
            CheckId::LegacyGenerationPriceGap => {
                profile.family == Family::GeneralPurpose
                    && profile.generation == Generation::Legacy
            }
            CheckId::BurstableCreditPremium => profile.family == Family::Burstable,
        }
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == (hours >= 0 && hours <= lookback_scaled),))]
    #[cfg_attr(flux, flux::sig(fn(hours: i128[@h], lookback_scaled: i128[@limit]) -> bool{v: v == (h >= 0 && h <= limit)}))]
    #[must_use]
    pub fn quantity_within_scaled_lookback(hours: i128, lookback_scaled: i128) -> bool {
        hours >= 0 && hours <= lookback_scaled
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == valid_quantities_spec(hours, lookback),))]
    fn valid_quantities(
        hours: i128,
        lookback: i128,
    ) -> Result<i128, NotAssessedReason> {
        let lookback_scaled = lookback
            .checked_mul(MONEY_SCALE)
            .ok_or(NotAssessedReason::ArithmeticOverflow)?;
        #[cfg(inventory_verus)]
        proof! {
            reveal(valid_quantities_spec);
            assert(lookback_scaled == ((lookback as int) * (MONEY_SCALE as int)) as i128);
        }
        let within_lookback = quantity_within_scaled_lookback(hours, lookback_scaled);
        #[cfg(inventory_verus)]
        proof! {
            assert(within_lookback == (hours >= 0 && hours <= lookback_scaled));
        }
        if !within_lookback {
            #[cfg(inventory_verus)]
            proof! {
                reveal(valid_quantities_spec);
                assert(hours < 0 || hours > lookback_scaled);
                assert(valid_quantities_spec(hours, lookback) == Err(NotAssessedReason::InvalidQuantity));
            }
            return Err(NotAssessedReason::InvalidQuantity);
        }
        #[cfg(inventory_verus)]
        proof! {
            reveal(valid_quantities_spec);
            assert(hours >= 0 && hours <= lookback_scaled);
            assert(valid_quantities_spec(hours, lookback) == Ok(lookback_scaled));
        }
        Ok(lookback_scaled)
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == target_matches_spec(deployed, target),))]
    fn target_matches(
        deployed: InstanceProfile,
        target: Option<InstanceProfile>,
    ) -> Result<InstanceProfile, NotAssessedReason> {
        let Some(present_target) = target else {
            return Err(NotAssessedReason::MissingTargetType);
        };
        if present_target.family != Family::GeneralPurpose
            || present_target.generation != Generation::Current
            || present_target.size_code != deployed.size_code
        {
            return Err(NotAssessedReason::InvalidTarget);
        }
        Ok(present_target)
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == delta_classification_spec(delta, threshold),))]
    #[cfg_attr(flux, flux::sig(fn(delta: i128[@d], threshold: i128[@t]) -> Classification[if d > 0 && d >= t { 0 } else { 1 }, d]))]
    #[must_use]
    pub fn delta_classification(delta: i128, threshold: i128) -> Classification {
        if super::micros::meets_threshold(delta, threshold) {
            Classification::Priced {
                savings_scaled: delta,
            }
        } else {
            Classification::BelowThreshold {
                delta_scaled: delta,
            }
        }
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == legacy_classification_spec(deployed, target, facts, config, lookback),))]
    fn legacy_classification(
        deployed: InstanceProfile,
        target: Option<InstanceProfile>,
        facts: EvidenceFacts,
        config: PolicyConfig,
        lookback: i128,
    ) -> Classification {
        let _target = match target_matches(deployed, target) {
            Ok(resolved_target) => resolved_target,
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

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == burstable_classification_spec(target, deployed, facts, config, lookback),))]
    #[cfg_attr(flux, flux::sig(fn(target: Option<InstanceProfile>, deployed: InstanceProfile, facts: EvidenceFacts, config: PolicyConfig, lookback: i128) -> Classification[2, 0]))]
    #[must_use]
    pub fn burstable_classification(
        target: Option<InstanceProfile>,
        deployed: InstanceProfile,
        facts: EvidenceFacts,
        config: PolicyConfig,
        lookback: i128,
    ) -> Classification {
        if let Err(reason) = target_matches(deployed, target) {
            return Classification::NotAssessed(reason);
        }
        let Some(hours) = facts.credit_hours_scaled else {
            return Classification::NotAssessed(NotAssessedReason::MissingCreditHours);
        };
        match valid_quantities(hours, lookback) {
            Ok(_) => (),
            Err(reason) => return Classification::NotAssessed(reason),
        }
        let _ = (facts.credit_cost_scaled, config);
        Classification::NotAssessed(NotAssessedReason::MissingCreditCharge)
    }

    #[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_spec))]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(id, deployed, target, facts, config),))]
    #[must_use]
    pub fn classify(
        id: CheckId,
        deployed: InstanceProfile,
        target: Option<InstanceProfile>,
        facts: EvidenceFacts,
        config: PolicyConfig,
    ) -> Assessment {
        let result = if !eligible(id, deployed) {
            Assessment {
                check_id: id,
                classification: Classification::NotEligible,
                lookback_hours: None,
                remediation: None,
            }
        } else if facts.exclusion.is_some() {
            Assessment {
                check_id: id,
                classification: Classification::Excluded,
                lookback_hours: None,
                remediation: None,
            }
        } else if config.required_lookback_hours < 0 || config.savings_threshold_scaled < 0 {
            not_assessed(id, NotAssessedReason::InvalidConfig, None)
        } else {
            match facts.observation {
                None => not_assessed(id, NotAssessedReason::MissingObservation, None),
                Some(window) => match observation_hours(window) {
                    Err(reason) => not_assessed(id, reason, None),
                    Ok(lookback) if lookback < config.required_lookback_hours => {
                        not_assessed(
                            id,
                            NotAssessedReason::ShortObservationWindow,
                            Some(lookback),
                        )
                    }
                    Ok(lookback) => {
                        let classification = match id {
                            CheckId::LegacyGenerationPriceGap => {
                                legacy_classification(deployed, target, facts, config, lookback)
                            }
                            CheckId::BurstableCreditPremium => {
                                burstable_classification(target, deployed, facts, config, lookback)
                            }
                        };
                        let remediation = match classification {
                            Classification::Priced { .. } => Some(match id {
                                CheckId::LegacyGenerationPriceGap => {
                                    Remediation::UpgradeLegacyInstance
                                }
                                CheckId::BurstableCreditPremium => Remediation::ReclaimBurstableCredit,
                            }),
                            Classification::BelowThreshold { .. } | Classification::NotAssessed(_) | Classification::NotEligible | Classification::Excluded => None,
                        };
            Assessment {
                check_id: id,
                classification,
                lookback_hours: Some(lookback),
                remediation,
            }
                    }
                },
            }
        };
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_spec);
            reveal(eligible_spec);
            reveal(observation_hours_spec);
            reveal(legacy_classification_spec);
            reveal(target_matches_spec);
            reveal(valid_quantities_spec);
            reveal(delta_classification_spec);
            reveal(burstable_classification_spec);
            assert(result == classify_spec(id, deployed, target, facts, config));
        }
        result
    }
}

#[cfg(not(inventory_verus))]
#[must_use]
pub const fn report_period_matches_window(
    period: ReportPeriod,
    lookback_hours: Option<i128>,
) -> bool {
    matches!((period, lookback_hours), (ReportPeriod::Monthly, Some(720)))
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn report_period_matches_window_spec(
        period: ReportPeriod,
        lookback_hours: Option<i128>,
    ) -> bool {
        match (period, lookback_hours) {
            (ReportPeriod::Monthly, Some(720)) => true,
            _ => false,
        }
    }

    pub open spec fn eligible_spec(id: CheckId, profile: InstanceProfile) -> bool {
        match id {
            CheckId::LegacyGenerationPriceGap => {
                profile.family == Family::GeneralPurpose
                    && profile.generation == Generation::Legacy
            }
            CheckId::BurstableCreditPremium => profile.family == Family::Burstable,
        }
    }

    pub open spec fn target_matches_spec(
        deployed: InstanceProfile,
        target: Option<InstanceProfile>,
    ) -> Result<InstanceProfile, NotAssessedReason> {
        match target {
            None => Err(NotAssessedReason::MissingTargetType),
            Some(target) => {
                if target.family == Family::GeneralPurpose
                    && target.generation == Generation::Current
                    && target.size_code == deployed.size_code
                { Ok(target) } else { Err(NotAssessedReason::InvalidTarget) }
            }
        }
    }

    pub open spec fn observation_hours_spec(
        window: ObservationWindow,
    ) -> Result<i128, NotAssessedReason> {
        let duration = window.end_ms as int - window.start_ms as int;
        if window.end_ms < window.start_ms || duration % (MILLIS_PER_HOUR as int) != 0 {
            Err(NotAssessedReason::InvalidObservation)
        } else {
            Ok((duration / (MILLIS_PER_HOUR as int)) as i128)
        }
    }

        pub open spec fn valid_quantities_spec(hours: i128, lookback: i128) -> Result<i128, NotAssessedReason> {
        let lookback_scaled = (lookback as int) * (MONEY_SCALE as int);
        if lookback_scaled > i128::MAX as int || lookback_scaled < i128::MIN as int {
            Err(NotAssessedReason::ArithmeticOverflow)
        } else if hours < 0 || hours > lookback_scaled as i128 {
            Err(NotAssessedReason::InvalidQuantity)
        } else {
            Ok(lookback_scaled as i128)
        }
    }

    pub open spec fn delta_classification_spec(delta: i128, threshold: i128) -> Classification {
        if delta > 0 && delta >= threshold {
            Classification::Priced { savings_scaled: delta }
        } else {
            Classification::BelowThreshold { delta_scaled: delta }
        }
    }

    pub open spec fn legacy_classification_spec(
        deployed: InstanceProfile,
        target: Option<InstanceProfile>,
        facts: EvidenceFacts,
        config: PolicyConfig,
        lookback: i128,
    ) -> Classification {
        match target_matches_spec(deployed, target) {
            Err(reason) => Classification::NotAssessed(reason),
            Ok(_) => match facts.billed_hours_scaled {
                None => Classification::NotAssessed(NotAssessedReason::MissingBilledHours),
                Some(hours) => match valid_quantities_spec(hours, lookback) {
                    Err(_) => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                    Ok(_) => match (facts.legacy_cost_scaled, facts.target_cost_scaled) {
                        (None, _) => Classification::NotAssessed(NotAssessedReason::MissingSourcePrice),
                        (_, None) => Classification::NotAssessed(NotAssessedReason::MissingTargetPrice),
                        (Some(source), Some(destination)) => {
                            if source < 0 || destination < 0 || (hours == 0 && (source != 0 || destination != 0)) {
                                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                            } else {
                                let delta = source as int - destination as int;
                                if delta > i128::MAX as int || delta < i128::MIN as int {
                                    Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                                } else {
                                    delta_classification_spec(delta as i128, config.savings_threshold_scaled)
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    pub open spec fn classify_spec(
        id: CheckId,
        deployed: InstanceProfile,
        target: Option<InstanceProfile>,
        facts: EvidenceFacts,
        config: PolicyConfig,
    ) -> Assessment {
        if !eligible_spec(id, deployed) {
            Assessment { check_id: id, classification: Classification::NotEligible, lookback_hours: None, remediation: None }
        } else if facts.exclusion.is_some() {
            Assessment { check_id: id, classification: Classification::Excluded, lookback_hours: None, remediation: None }
        } else if config.required_lookback_hours < 0 || config.savings_threshold_scaled < 0 {
            Assessment { check_id: id, classification: Classification::NotAssessed(NotAssessedReason::InvalidConfig), lookback_hours: None, remediation: None }
        } else {
            match facts.observation {
                None => Assessment { check_id: id, classification: Classification::NotAssessed(NotAssessedReason::MissingObservation), lookback_hours: None, remediation: None },
                Some(window) => match observation_hours_spec(window) {
                    Err(reason) => Assessment { check_id: id, classification: Classification::NotAssessed(reason), lookback_hours: None, remediation: None },
                    Ok(lookback) => {
                        if lookback < config.required_lookback_hours {
                            Assessment { check_id: id, classification: Classification::NotAssessed(NotAssessedReason::ShortObservationWindow), lookback_hours: Some(lookback), remediation: None }
                        } else {
                            let classification = match id {
                                CheckId::LegacyGenerationPriceGap => legacy_classification_spec(deployed, target, facts, config, lookback),
                                CheckId::BurstableCreditPremium => burstable_classification_spec(target, deployed, facts, config, lookback),
                            };
                            let remediation = match (id, classification) {
                                (_, Classification::Priced { .. }) => Some(match id {
                                    CheckId::LegacyGenerationPriceGap => Remediation::UpgradeLegacyInstance,
                                    CheckId::BurstableCreditPremium => Remediation::ReclaimBurstableCredit,
                                }),
                                _ => None,
                            };
                            Assessment { check_id: id, classification, lookback_hours: Some(lookback), remediation }
                        }
                    }
                }
            }
        }
    }

    pub open spec fn burstable_classification_spec(
        target: Option<InstanceProfile>,
        deployed: InstanceProfile,
        facts: EvidenceFacts,
        _config: PolicyConfig,
        lookback: i128,
    ) -> Classification {
        match target_matches_spec(deployed, target) {
            Err(reason) => Classification::NotAssessed(reason),
            Ok(_) => match facts.credit_hours_scaled {
                None => Classification::NotAssessed(NotAssessedReason::MissingCreditHours),
                Some(hours) => match valid_quantities_spec(hours, lookback) {
                    Err(reason) => Classification::NotAssessed(reason),
                    Ok(_) => Classification::NotAssessed(NotAssessedReason::MissingCreditCharge),
                },
            },
        }
    }

    pub open spec fn profile_for_parts_spec(family_token: &str, size: &str) -> Option<InstanceProfile> {
        let size_code = if size@ == "nano"@ { Some(SizeCode::Nano) }
            else if size@ == "micro"@ { Some(SizeCode::Micro) }
            else if size@ == "small"@ { Some(SizeCode::Small) }
            else if size@ == "medium"@ { Some(SizeCode::Medium) }
            else if size@ == "large"@ { Some(SizeCode::Large) }
            else if size@ == "xlarge"@ { Some(SizeCode::Xlarge) }
            else if size@ == "2xlarge"@ { Some(SizeCode::X2large) }
            else if size@ == "3xlarge"@ { Some(SizeCode::X3large) }
            else if size@ == "4xlarge"@ { Some(SizeCode::X4large) }
            else if size@ == "5xlarge"@ { Some(SizeCode::X5large) }
            else if size@ == "6xlarge"@ { Some(SizeCode::X6large) }
            else if size@ == "8xlarge"@ { Some(SizeCode::X8large) }
            else if size@ == "9xlarge"@ { Some(SizeCode::X9large) }
            else if size@ == "10xlarge"@ { Some(SizeCode::X10large) }
            else if size@ == "12xlarge"@ { Some(SizeCode::X12large) }
            else if size@ == "16xlarge"@ { Some(SizeCode::X16large) }
            else if size@ == "18xlarge"@ { Some(SizeCode::X18large) }
            else if size@ == "24xlarge"@ { Some(SizeCode::X24large) }
            else if size@ == "32xlarge"@ { Some(SizeCode::X32large) }
            else if size@ == "48xlarge"@ { Some(SizeCode::X48large) }
            else if size@ == "56xlarge"@ { Some(SizeCode::X56large) }
            else if size@ == "112xlarge"@ { Some(SizeCode::X112large) }
            else if size@ == "metal"@ { Some(SizeCode::Metal) }
            else { None };
        let family_generation: Option<(Family, Generation)> = if family_token@ == "m1"@ || family_token@ == "m2"@
            || family_token@ == "m3"@ || family_token@ == "c1"@ || family_token@ == "c3"@
            || family_token@ == "r3"@ || family_token@ == "r4"@
        {
            let family = if family_token@ == "c1"@ || family_token@ == "c3"@ {
                Family::ComputeOptimized
            } else if family_token@ == "r3"@ || family_token@ == "r4"@ {
                Family::MemoryOptimized
            } else { Family::GeneralPurpose };
            Some((family, Generation::Legacy))
        } else if family_token@ == "m4"@ || family_token@ == "m5"@ || family_token@ == "m6g"@
            || family_token@ == "m7g"@ || family_token@ == "m8g"@ || family_token@ == "c4"@
            || family_token@ == "c5"@ || family_token@ == "r5"@
        {
            let family = if family_token@ == "c4"@ || family_token@ == "c5"@ {
                Family::ComputeOptimized
            } else if family_token@ == "r5"@ { Family::MemoryOptimized }
            else { Family::GeneralPurpose };
            Some((family, Generation::Current))
        } else if family_token@ == "t1"@ || family_token@ == "t2"@ || family_token@ == "t3"@
            || family_token@ == "t3a"@ || family_token@ == "t4g"@
        {
            Some((Family::Burstable, Generation::Current))
        } else { None };
        match (family_generation, size_code) {
            (Some((family, generation)), Some(size_code)) => {
                Some(InstanceProfile { family, generation, size_code })
            }
            _ => None,
        }
    }
}

#[cfg_attr(inventory_verus, verifier::when_used_as_spec(profile_for_parts_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == profile_for_parts_spec(family_token, size),))]
#[must_use]
pub fn profile_for_parts(family_token: &str, size: &str) -> Option<InstanceProfile> {
    #[cfg(inventory_verus)]
    proof! { reveal(profile_for_parts_spec); }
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
        #[cfg(inventory_verus)]
        proof! { assert(profile_for_parts_spec(family_token, size) == None); }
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
        #[cfg(inventory_verus)]
        proof! { assert(profile_for_parts_spec(family_token, size) == None); }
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
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LegacyGenerationPriceGap => "legacy-generation-price-gap",
            Self::BurstableCreditPremium => "burstable-credit-premium",
        }
    }
}

#[cfg(not(inventory_verus))]
impl Remediation {
    #[must_use]
    pub const fn guidance(self) -> &'static str {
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
impl Classification {
    #[must_use]
    pub fn savings_scaled(self) -> Option<i128> {
        match self {
            Self::Priced { savings_scaled } => Some(savings_scaled),
            Self::BelowThreshold { .. }
            | Self::NotAssessed(_)
            | Self::NotEligible
            | Self::Excluded => None,
        }
    }
}

#[cfg(not(inventory_verus))]
impl Assessment {
    #[must_use]
    pub fn savings_scaled(self) -> Option<i128> {
        self.classification.savings_scaled()
    }

    #[must_use]
    pub fn is_priced(self) -> bool {
        self.savings_scaled().is_some()
    }
}
