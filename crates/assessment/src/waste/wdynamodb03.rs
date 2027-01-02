#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "wdynamodb03/flux_core.rs"]
mod flux_core;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    AutoscalingMinimumPremium,
    ProvisionedVsOnDemand,
}

#[cfg(not(inventory_verus))]
labels! { CheckId(self)
    AutoscalingMinimumPremium => "dynamodb.autoscaling_minimum_premium",
    ProvisionedVsOnDemand => "dynamodb.provisioned_vs_on_demand",
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BillingMode {
    Provisioned,
    OnDemand,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuoteSource {
    SyntheticFixture,
    Catalog,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DynamoDbEvidence {
    pub deployed_table: bool,
    pub billing_mode: BillingMode,
    pub scaling_policy_observed: bool,
    pub demand_observed: bool,
    pub trace_observed: bool,
    pub min_capacity_observed: bool,
    pub interval_hours: i128,
    pub min_rcu: i128,
    pub p95_rcu: i128,
    pub service_floor_rcu: i128,
    pub provisioned_request_units: i128,
    pub on_demand_request_units: i128,
    pub provisioned_quote_usd_micros: Option<i128>,
    pub on_demand_quote_usd_micros: Option<i128>,
    pub quote_source: QuoteSource,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DynamoDbRates {
    pub capacity_rate_usd_micros_per_rcu_hour: Option<i128>,
}

#[cfg(not(inventory_verus))]
impl DynamoDbRates {
    #[must_use]
    pub const fn unresolved() -> Self {
        Self {
            capacity_rate_usd_micros_per_rcu_hour: None,
        }
    }

    #[must_use]
    pub const fn resolved(capacity_rate_usd_micros_per_rcu_hour: i128) -> Self {
        Self {
            capacity_rate_usd_micros_per_rcu_hour: Some(capacity_rate_usd_micros_per_rcu_hour),
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingClass {
    Waste,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoFindingReason {
    NoRemovableCapacity,
    NoPositiveSavings,
    NotProvisioned,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingDeployment,
    MissingBillingMode,
    MissingScalingPolicy,
    MissingDemand,
    MissingCapacity,
    MissingObservationInterval,
    MissingRequestTrace,
    MissingComparableTrace,
    MissingQuote,
    InvalidEvidence,
    ArithmeticOverflow,
    InvalidBinding,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disposition {
    Finding(FindingClass),
    NoFinding(NoFindingReason),
    NotAssessed(NotAssessedReason),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EconomicUnit {
    Rcu,
    RequestUnits,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoEconomicClaimReason {
    NoVerifiedOpportunity,
    MissingPriceQuote,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EconomicEffect {
    AvoidableSavings {
        quantity: i128,
        unit: EconomicUnit,
        usd_micros: i128,
        period_days: i128,
        source: QuoteSource,
    },
    NoEconomicClaim(NoEconomicClaimReason),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckResult {
    pub id: CheckId,
    pub disposition: Disposition,
    pub evidence: DynamoDbEvidence,
    pub economic_effect: EconomicEffect,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn no_economic_claim(reason: NoEconomicClaimReason) -> EconomicEffect {
        EconomicEffect::NoEconomicClaim(reason)
    }

    pub open spec fn premium_result_spec(check: CheckId, e: DynamoDbEvidence, rates: DynamoDbRates) -> CheckResult {
        if !e.deployed_table {
            CheckResult {
                id: check,
                disposition: Disposition::NotAssessed(NotAssessedReason::MissingDeployment),
                evidence: e,
                economic_effect: no_economic_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            }
        } else {
            match e.billing_mode {
                BillingMode::Unknown => CheckResult {
                    id: check,
                    disposition: Disposition::NotAssessed(NotAssessedReason::MissingBillingMode),
                    evidence: e,
                    economic_effect: no_economic_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
                },
                BillingMode::OnDemand => CheckResult {
                    id: check,
                    disposition: Disposition::NoFinding(NoFindingReason::NotProvisioned),
                    evidence: e,
                    economic_effect: no_economic_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
                },
                BillingMode::Provisioned => {
                    if !e.scaling_policy_observed {
                        CheckResult {
                            id: check,
                            disposition: Disposition::NotAssessed(NotAssessedReason::MissingScalingPolicy),
                            evidence: e,
                            economic_effect: no_economic_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
                        }
                    } else if !e.demand_observed {
                        CheckResult {
                            id: check,
                            disposition: Disposition::NotAssessed(NotAssessedReason::MissingDemand),
                            evidence: e,
                            economic_effect: no_economic_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
                        }
                    } else if !e.min_capacity_observed {
                        CheckResult {
                            id: check,
                            disposition: Disposition::NotAssessed(NotAssessedReason::MissingCapacity),
                            evidence: e,
                            economic_effect: no_economic_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
                        }
                    } else if e.interval_hours != 720
                        || e.min_rcu < 0
                        || e.p95_rcu < 0
                        || e.service_floor_rcu < 0
                    {
                        CheckResult {
                            id: check,
                            disposition: Disposition::NotAssessed(if e.interval_hours != 720 {
                                NotAssessedReason::MissingObservationInterval
                            } else {
                                NotAssessedReason::InvalidEvidence
                            }),
                            evidence: e,
                            economic_effect: no_economic_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
                        }
                    } else {
                        match flux_core::removable_capacity_spec(e.min_rcu, e.p95_rcu, e.service_floor_rcu) {
                            None => CheckResult {
                                id: check,
                                disposition: Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                                evidence: e,
                                economic_effect: no_economic_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
                            },
                            Some(0) => CheckResult {
                                id: check,
                                disposition: Disposition::NoFinding(NoFindingReason::NoRemovableCapacity),
                                evidence: e,
                                economic_effect: no_economic_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
                            },
                            Some(removable) => match rates.capacity_rate_usd_micros_per_rcu_hour {
                                None => CheckResult {
                                    id: check,
                                    disposition: Disposition::Finding(FindingClass::Waste),
                                    evidence: e,
                                    economic_effect: no_economic_claim(NoEconomicClaimReason::MissingPriceQuote),
                                },
                                Some(rate) if rate <= 0 => CheckResult {
                                    id: check,
                                    disposition: Disposition::Finding(FindingClass::Waste),
                                    evidence: e,
                                    economic_effect: no_economic_claim(NoEconomicClaimReason::MissingPriceQuote),
                                },
                                Some(rate) => match flux_core::monthly_capacity_premium_spec(removable, rate) {
                                    None => CheckResult {
                                        id: check,
                                        disposition: Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                                        evidence: e,
                                        economic_effect: no_economic_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
                                    },
                                    Some(amount) => CheckResult {
                                        id: check,
                                        disposition: Disposition::Finding(FindingClass::Waste),
                                        evidence: e,
                                        economic_effect: EconomicEffect::AvoidableSavings {
                                            quantity: removable,
                                            unit: EconomicUnit::Rcu,
                                            usd_micros: amount,
                                            period_days: 30,
                                            source: QuoteSource::Catalog,
                                        },
                                    },
                                },
                            },
                        }
                    }
                }
            }
        }
    }

    pub open spec fn billing_result_spec(check: CheckId, e: DynamoDbEvidence) -> CheckResult {
        if !e.deployed_table {
            CheckResult {
                id: check,
                disposition: Disposition::NotAssessed(NotAssessedReason::MissingDeployment),
                evidence: e,
                economic_effect: no_economic_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
            }
        } else {
            match e.billing_mode {
                BillingMode::Unknown => CheckResult {
                    id: check,
                    disposition: Disposition::NotAssessed(NotAssessedReason::MissingBillingMode),
                    evidence: e,
                    economic_effect: no_economic_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
                },
                BillingMode::OnDemand => CheckResult {
                    id: check,
                    disposition: Disposition::NoFinding(NoFindingReason::NoPositiveSavings),
                    evidence: e,
                    economic_effect: no_economic_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
                },
                BillingMode::Provisioned => {
                    if !e.trace_observed || e.interval_hours != 720 {
                        CheckResult {
                            id: check,
                            disposition: Disposition::NotAssessed(NotAssessedReason::MissingRequestTrace),
                            evidence: e,
                            economic_effect: no_economic_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
                        }
                    } else if e.provisioned_request_units < 0
                        || e.on_demand_request_units < 0
                    {
                        CheckResult {
                            id: check,
                            disposition: Disposition::NotAssessed(NotAssessedReason::InvalidEvidence),
                            evidence: e,
                            economic_effect: no_economic_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
                        }
                    } else if e.provisioned_request_units != e.on_demand_request_units {
                        CheckResult {
                            id: check,
                            disposition: Disposition::NotAssessed(NotAssessedReason::MissingComparableTrace),
                            evidence: e,
                            economic_effect: no_economic_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
                        }
                    } else {
                        match (e.provisioned_quote_usd_micros, e.on_demand_quote_usd_micros) {
                            (Some(provisioned), Some(on_demand))
                                if provisioned >= 0 && on_demand >= 0 =>
                            {
                                let delta = provisioned as int - on_demand as int;
                                if delta <= 0 {
                                    CheckResult {
                                        id: check,
                                        disposition: Disposition::NoFinding(NoFindingReason::NoPositiveSavings),
                                        evidence: e,
                                        economic_effect: no_economic_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
                                    }
                                } else {
                                    CheckResult {
                                        id: check,
                                        disposition: Disposition::Finding(FindingClass::Waste),
                                        evidence: e,
                                        economic_effect: EconomicEffect::AvoidableSavings {
                                            quantity: e.provisioned_request_units,
                                            unit: EconomicUnit::RequestUnits,
                                            usd_micros: delta as i128,
                                            period_days: 30,
                                            source: e.quote_source,
                                        },
                                    }
                                }
                            }
                            (Some(provisioned), Some(on_demand))
                                if provisioned < 0 || on_demand < 0 =>
                            {
                                CheckResult {
                                    id: check,
                                    disposition: Disposition::NotAssessed(NotAssessedReason::InvalidEvidence),
                                    evidence: e,
                                    economic_effect: no_economic_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
                                }
                            }
                            _ => CheckResult {
                                id: check,
                                disposition: Disposition::NotAssessed(NotAssessedReason::MissingQuote),
                                evidence: e,
                                economic_effect: no_economic_claim(NoEconomicClaimReason::NoVerifiedOpportunity),
                            },
                        }
                    }
                }
            }
        }
    }

}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result.id == check, result.evidence == evidence,))]
fn not_assessed(
    check: CheckId,
    evidence: DynamoDbEvidence,
    reason: NotAssessedReason,
) -> CheckResult {
    CheckResult {
        id: check,
        disposition: Disposition::NotAssessed(reason),
        evidence,
        economic_effect: EconomicEffect::NoEconomicClaim(
            NoEconomicClaimReason::NoVerifiedOpportunity,
        ),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result.id == check, result.evidence == evidence,))]
fn no_finding(check: CheckId, evidence: DynamoDbEvidence, reason: NoFindingReason) -> CheckResult {
    CheckResult {
        id: check,
        disposition: Disposition::NoFinding(reason),
        evidence,
        economic_effect: EconomicEffect::NoEconomicClaim(
            NoEconomicClaimReason::NoVerifiedOpportunity,
        ),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result.id == check, result.evidence == evidence,))]
fn avoidable(
    check: CheckId,
    evidence: DynamoDbEvidence,
    quantity: i128,
    unit: EconomicUnit,
    usd_micros: i128,
    source: QuoteSource,
) -> CheckResult {
    CheckResult {
        id: check,
        disposition: Disposition::Finding(FindingClass::Waste),
        evidence,
        economic_effect: EconomicEffect::AvoidableSavings {
            quantity,
            unit,
            usd_micros,
            period_days: 30,
            source,
        },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result.id == check, result.evidence == evidence,))]
fn waste_without_price(
    check: CheckId,
    evidence: DynamoDbEvidence,
    reason: NoEconomicClaimReason,
) -> CheckResult {
    CheckResult {
        id: check,
        disposition: Disposition::Finding(FindingClass::Waste),
        evidence,
        economic_effect: EconomicEffect::NoEconomicClaim(reason),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result.id == check, result.evidence == evidence,))]
fn evaluate_premium(
    check: CheckId,
    evidence: DynamoDbEvidence,
    rates: DynamoDbRates,
) -> CheckResult {
    if !evidence.scaling_policy_observed {
        not_assessed(check, evidence, NotAssessedReason::MissingScalingPolicy)
    } else if !evidence.demand_observed {
        not_assessed(check, evidence, NotAssessedReason::MissingDemand)
    } else if !evidence.min_capacity_observed {
        not_assessed(check, evidence, NotAssessedReason::MissingCapacity)
    } else if evidence.interval_hours != 720
        || evidence.min_rcu < 0
        || evidence.p95_rcu < 0
        || evidence.service_floor_rcu < 0
    {
        not_assessed(
            check,
            evidence,
            if evidence.interval_hours != 720 {
                NotAssessedReason::MissingObservationInterval
            } else {
                NotAssessedReason::InvalidEvidence
            },
        )
    } else {
        match flux_core::removable_capacity(
            evidence.min_rcu,
            evidence.p95_rcu,
            evidence.service_floor_rcu,
        ) {
            None => not_assessed(check, evidence, NotAssessedReason::ArithmeticOverflow),
            Some(0) => no_finding(check, evidence, NoFindingReason::NoRemovableCapacity),
            Some(removable) => match rates.capacity_rate_usd_micros_per_rcu_hour {
                None => {
                    waste_without_price(check, evidence, NoEconomicClaimReason::MissingPriceQuote)
                }
                Some(rate) if rate <= 0 => {
                    waste_without_price(check, evidence, NoEconomicClaimReason::MissingPriceQuote)
                }
                Some(rate) => match flux_core::monthly_capacity_premium(removable, rate) {
                    None => not_assessed(check, evidence, NotAssessedReason::ArithmeticOverflow),
                    Some(amount) => avoidable(
                        check,
                        evidence,
                        removable,
                        EconomicUnit::Rcu,
                        amount,
                        QuoteSource::Catalog,
                    ),
                },
            },
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result.id == check, result.evidence == evidence,))]
fn evaluate_billing(check: CheckId, evidence: DynamoDbEvidence) -> CheckResult {
    if !evidence.trace_observed || evidence.interval_hours != 720 {
        not_assessed(check, evidence, NotAssessedReason::MissingRequestTrace)
    } else if evidence.provisioned_request_units < 0 || evidence.on_demand_request_units < 0 {
        not_assessed(check, evidence, NotAssessedReason::InvalidEvidence)
    } else if evidence.provisioned_request_units != evidence.on_demand_request_units {
        not_assessed(check, evidence, NotAssessedReason::MissingComparableTrace)
    } else {
        match (
            evidence.provisioned_quote_usd_micros,
            evidence.on_demand_quote_usd_micros,
        ) {
            (Some(provisioned), Some(on_demand)) if provisioned >= 0 && on_demand >= 0 => {
                let Some(delta) = provisioned.checked_sub(on_demand) else {
                    return not_assessed(check, evidence, NotAssessedReason::ArithmeticOverflow);
                };
                if delta <= 0 {
                    no_finding(check, evidence, NoFindingReason::NoPositiveSavings)
                } else {
                    avoidable(
                        check,
                        evidence,
                        evidence.provisioned_request_units,
                        EconomicUnit::RequestUnits,
                        delta,
                        evidence.quote_source,
                    )
                }
            }
            (Some(provisioned), Some(on_demand)) if provisioned < 0 || on_demand < 0 => {
                not_assessed(check, evidence, NotAssessedReason::InvalidEvidence)
            }
            _ => not_assessed(check, evidence, NotAssessedReason::MissingQuote),
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.id == check,
    result.evidence == evidence,
))]
#[must_use]
pub fn evaluate(check: CheckId, evidence: DynamoDbEvidence, rates: DynamoDbRates) -> CheckResult {
    let result = if !evidence.deployed_table {
        not_assessed(check, evidence, NotAssessedReason::MissingDeployment)
    } else {
        match evidence.billing_mode {
            BillingMode::Unknown => {
                not_assessed(check, evidence, NotAssessedReason::MissingBillingMode)
            }
            BillingMode::OnDemand => match check {
                CheckId::AutoscalingMinimumPremium => {
                    no_finding(check, evidence, NoFindingReason::NotProvisioned)
                }
                CheckId::ProvisionedVsOnDemand => {
                    no_finding(check, evidence, NoFindingReason::NoPositiveSavings)
                }
            },
            BillingMode::Provisioned => match check {
                CheckId::AutoscalingMinimumPremium => evaluate_premium(check, evidence, rates),
                CheckId::ProvisionedVsOnDemand => evaluate_billing(check, evidence),
            },
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result.id == check);
        assert(result.evidence == evidence);
        assert(result.disposition is Finding || result.disposition is NoFinding || result.disposition is NotAssessed);
    }
    result
}

#[cfg(not(inventory_verus))]
pub mod consumer;
#[cfg(not(inventory_verus))]
pub use consumer::*;

#[cfg(test)]
mod tests {
    include!("wdynamodb03/tests.rs");
}

#[cfg(all(test, not(inventory_verus)))]
mod consumer_tests;
