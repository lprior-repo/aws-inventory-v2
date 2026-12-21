//! wdynamodb03 — DynamoDB waste checks: autoscaling minimum premium and
//! provisioned vs on-demand billing.
//!
//! Pure, deterministic, table-driven; no I/O. A hygiene flag alone never
//! produces a billing claim. The autoscaling minimum premium requires a
//! measured demand floor and comparable capacity/rate: the priced quantity is
//! the excess capacity-hours `(provisioned_min - demand_floor) * interval`
//! joined to a unit-matched rate, never the full provisioned cost. The
//! provisioned vs on-demand check prices only the proven monthly delta
//! between validated cost estimates over comparable request-unit quantities.
//! Missing required evidence yields [`Classification::NotAssessed`], never a
//! zero or a savings claim; active counterexamples (on-demand billing, demand
//! floor at or above the minimum, on-demand not more expensive) are
//! [`Classification::NotEligible`].
//!
//! Each check ID is isolated: the minimum-premium check only consumes scaling
//! and demand evidence, the billing comparison only consumes monthly cost
//! evidence, and only that ID's evidence and priced component are emitted.
//! Protection or retention suppresses destructive cleanup guidance without
//! altering pricing.
//!
//! Production-facing projection: `recommendations` joins each assessed result
//! to the real evidence `FindingView` for its full resource key, account,
//! source, stable identity and exact observation. `current_recommendations`
//! restricts the join to current (non-historical) sections, so a stale
//! observation can never be re-published after a rejected case. Amounts stay
//! `None` unless the check actually priced the subject with proven quantities
//! and a resolved rate; the existing report::csv::savings consumer gates them
//! behind cost consent.
#[cfg(inventory_verus)]
use vstd::prelude::*;

/// Stable check IDs — one per DynamoDB waste signal.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// Provisioned minimum capacity exceeds the measured demand floor.
    AutoscalingMinimumPremium,
    /// Provisioned billing costs more than validated on-demand estimates.
    ProvisionedVsOnDemand,
}

#[cfg(not(inventory_verus))]
pub const DYNAMODB_TABLE_KIND: &str = "AWS::DynamoDB::Table";

const MONTHLY_HOURS: i128 = 720;

#[cfg(not(inventory_verus))]
mod flux_core;

#[cfg(not(inventory_verus))]
impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::AutoscalingMinimumPremium => "wdynamodb03.autoscaling_minimum_premium",
            CheckId::ProvisionedVsOnDemand => "wdynamodb03.provisioned_vs_on_demand",
        }
    }

    /// The only resource kind eligible for either DynamoDB check.
    pub const fn eligible_kind(&self) -> &'static str {
        DYNAMODB_TABLE_KIND
    }

    /// AWS source and billable unit described by the check.
    pub const fn source_unit(&self) -> (&'static str, &'static str) {
        match self {
            CheckId::AutoscalingMinimumPremium => (
                "DescribeTable+DescribeScalingPolicies+CloudWatch",
                "RCU/WCU-hour",
            ),
            CheckId::ProvisionedVsOnDemand => (
                "DescribeTable+CloudWatch+validated AWS Price List",
                "request-unit/month",
            ),
        }
    }

    pub const fn finding_rule_id(self) -> &'static [u8] {
        match self {
            CheckId::AutoscalingMinimumPremium => b"wdynamodb03.autoscaling_minimum_premium",
            CheckId::ProvisionedVsOnDemand => b"wdynamodb03.provisioned_vs_on_demand",
        }
    }
}

/// AWS-observed billing mode; unknown modes never match either check.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BillingMode {
    Provisioned,
    OnDemand,
    Unknown,
}

/// Proven per-subject evidence. Absent observations are flags, never zeros.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DynamoDbEvidence {
    pub deployed_table: bool,
    pub billing_mode: BillingMode,
    /// An application autoscaling policy was observed on the table.
    pub scaling_policy_observed: bool,
    /// The demand-floor observation interval was available.
    pub interval_observed: bool,
    /// The dependency scope of the observations for this check was resolved.
    pub scope_observed: bool,
    /// Provisioned minimum capacities were observed.
    pub min_capacity_observed: bool,
    /// Measured demand floors were observed.
    pub demand_observed: bool,
    pub interval_hours: i128,
    pub dependency_scope: i128,
    pub read_min_capacity: i128,
    pub write_min_capacity: i128,
    pub read_demand_floor: i128,
    pub write_demand_floor: i128,
    /// Evidence that request volume was observed for the billing comparison.
    pub billing_quantity_observed: bool,
    /// Request volumes used for the provisioned and on-demand cost estimates.
    pub provisioned_request_units: i128,
    pub on_demand_request_units: i128,
    /// Validated unit rates applied to the shared request quantity above.
    pub costs_observed: bool,
    pub provisioned_rate_micros_per_request: i128,
    pub on_demand_rate_micros_per_request: i128,
    /// Proven age in days of the observed state.
    pub age_days: i128,
    /// Protection and retention veto destructive cleanup guidance only.
    pub protected: bool,
    pub retained: bool,
}

/// Policy knobs: monthly savings gates per check and the retention lookback.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DynamoDbPolicy {
    pub minimum_premium_threshold: i128,
    pub billing_delta_threshold: i128,
    pub retention_days: i128,
}

#[cfg(not(inventory_verus))]
impl DynamoDbPolicy {
    /// Conservative starting policy: 10 USD micros gates and a 30-day
    /// retention lookback for destructive capacity guidance.
    pub const fn default_policy() -> Self {
        Self {
            minimum_premium_threshold: 10,
            billing_delta_threshold: 10,
            retention_days: 30,
        }
    }
}

/// Comparable rate for the evidence unit. Production callers currently have no
/// PriceIndex-backed DynamoDB quote resolver, so the public constructor keeps
/// this unresolved and USD savings remain unpriced. Test and proof fixtures
/// may inject a value only in their own build configurations.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DynamoDbRates {
    rate_per_capacity_hour: Option<i128>,
}

impl DynamoDbRates {
    /// No authoritative DynamoDB capacity-hour quote has been resolved.
    pub const fn unresolved() -> Self {
        Self {
            rate_per_capacity_hour: None,
        }
    }

    pub(crate) const fn rate_per_capacity_hour(self) -> Option<i128> {
        self.rate_per_capacity_hour
    }
}

#[cfg(any(test, kani, inventory_verus))]
impl DynamoDbRates {
    /// Resolved rate fixture; test and proof builds only.
    pub(crate) const fn resolved(rate_per_capacity_hour: i128) -> Self {
        Self {
            rate_per_capacity_hour: Some(rate_per_capacity_hour),
        }
    }
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingDeployment,
    MissingScalingPolicy,
    MissingObservationInterval,
    MissingDependencyScope,
    MissingCapacity,
    MissingDemand,
    MissingComparableQuantity,
    MissingCosts,
    MissingRate,
    InvalidEvidence,
    InvalidBinding,
    ArithmeticOverflow,
}

/// The outcome for one (check, subject) pair.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { monthly_delta: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decision {
    pub check: CheckId,
    pub classification: Classification,
    pub cleanup_guidance: bool,
}

#[cfg(inventory_verus)]
verus! {

pub open spec fn threshold_classification_spec(cost: i128, threshold: i128) -> Classification {
    if cost > 0 && cost >= threshold {
        Classification::Priced { monthly_savings: cost }
    } else {
        Classification::BelowThreshold { monthly_delta: cost }
    }
}

pub open spec fn product_fits(a: int, b: int) -> bool {
    a * b >= i128::MIN as int && a * b <= i128::MAX as int
}

pub open spec fn demand_gate_spec(
    ev: DynamoDbEvidence,
    policy: DynamoDbPolicy,
    rates: DynamoDbRates,
) -> Classification
    recommends
        ev.interval_hours >= 0,
        ev.dependency_scope >= 0,
        ev.read_min_capacity >= 0,
        ev.write_min_capacity >= 0,
        ev.read_demand_floor >= 0,
        ev.write_demand_floor >= 0,
        ev.age_days >= 0,
{
    let excess = (if ev.read_min_capacity > ev.read_demand_floor {
        ev.read_min_capacity - ev.read_demand_floor
    } else {
        0int
    }) + (if ev.write_min_capacity > ev.write_demand_floor {
        ev.write_min_capacity - ev.write_demand_floor
    } else {
        0int
    });
    if excess == 0 {
        Classification::NotEligible
    } else if !product_fits(excess, MONTHLY_HOURS as int) || !product_fits(
        excess * MONTHLY_HOURS as int,
        rates.rate_per_capacity_hour().unwrap(0) as int,
    ) {
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    } else {
        let premium = excess * MONTHLY_HOURS as int * rates.rate_per_capacity_hour().unwrap(0) as int;
        if premium <= 0 {
            Classification::NotEligible
        } else if ev.age_days < policy.retention_days {
            Classification::NotEligible
        } else {
            threshold_classification_spec(premium as i128, policy.minimum_premium_threshold)
        }
    }
}

pub open spec fn evidence_shape_valid(ev: DynamoDbEvidence, policy: DynamoDbPolicy) -> bool {
    ev.interval_hours > 0 && ev.dependency_scope > 0 && ev.read_min_capacity >= 0
        && ev.write_min_capacity >= 0 && ev.read_demand_floor >= 0 && ev.write_demand_floor >= 0
        && ev.provisioned_request_units >= 0 && ev.on_demand_request_units >= 0 && ev.age_days >= 0
        && policy.retention_days >= 0 && policy.minimum_premium_threshold >= 0
        && policy.billing_delta_threshold >= 0
}

pub open spec fn classify_premium_spec(
    ev: DynamoDbEvidence,
    policy: DynamoDbPolicy,
    rates: DynamoDbRates,
) -> Classification {
    if !ev.scaling_policy_observed {
        Classification::NotAssessed(NotAssessedReason::MissingScalingPolicy)
    } else if !ev.interval_observed {
        Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
    } else if !ev.scope_observed {
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    } else if !ev.min_capacity_observed {
        Classification::NotAssessed(NotAssessedReason::MissingCapacity)
    } else if !ev.demand_observed {
        Classification::NotAssessed(NotAssessedReason::MissingDemand)
    } else if !evidence_shape_valid(ev, policy) {
        Classification::NotAssessed(NotAssessedReason::InvalidEvidence)
    } else {
        match rates.rate_per_capacity_hour() {
            None => Classification::NotAssessed(NotAssessedReason::MissingRate),
            Some(rate) => {
                if rate < 0 {
                    Classification::NotAssessed(NotAssessedReason::InvalidEvidence)
                } else {
                    demand_gate_spec(ev, policy, rates)
                }
            },
        }
    }
}

pub open spec fn costs_valid(ev: DynamoDbEvidence) -> bool {
    ev.provisioned_rate_micros_per_request >= 0 && ev.on_demand_rate_micros_per_request >= 0
}

pub open spec fn billing_delta_spec(
    ev: DynamoDbEvidence,
    policy: DynamoDbPolicy,
) -> Classification {
    let rate_delta = ev.provisioned_rate_micros_per_request - ev.on_demand_rate_micros_per_request;
    let interval_cost = rate_delta * ev.provisioned_request_units;
    let monthly_numerator = interval_cost * MONTHLY_HOURS as int;
    let delta = monthly_numerator / ev.interval_hours;
    if rate_delta <= 0 {
        Classification::NotEligible
    } else if !product_fits(rate_delta, 1) || !product_fits(interval_cost, 1) || !product_fits(
        monthly_numerator,
        1,
    ) {
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    } else if delta <= 0 {
        Classification::NotEligible
    } else {
        threshold_classification_spec(delta, policy.billing_delta_threshold)
    }
}

pub open spec fn billing_evidence_shape_valid(
    ev: DynamoDbEvidence,
    policy: DynamoDbPolicy,
) -> bool {
    ev.interval_hours > 0 && ev.dependency_scope > 0 && ev.age_days >= 0
        && policy.billing_delta_threshold >= 0
}

pub open spec fn classify_billing_spec(
    ev: DynamoDbEvidence,
    policy: DynamoDbPolicy,
) -> Classification {
    if !ev.interval_observed {
        Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
    } else if !ev.scope_observed {
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    } else if !billing_evidence_shape_valid(ev, policy) {
        Classification::NotAssessed(NotAssessedReason::InvalidEvidence)
    } else if !ev.billing_quantity_observed {
        Classification::NotAssessed(NotAssessedReason::MissingComparableQuantity)
    } else if ev.provisioned_request_units < 0 || ev.on_demand_request_units < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidEvidence)
    } else if ev.provisioned_request_units != ev.on_demand_request_units {
        Classification::NotAssessed(NotAssessedReason::MissingComparableQuantity)
    } else if ev.provisioned_request_units == 0 {
        Classification::NotEligible
    } else if !ev.costs_observed {
        Classification::NotAssessed(NotAssessedReason::MissingCosts)
    } else if !costs_valid(ev) {
        Classification::NotAssessed(NotAssessedReason::InvalidEvidence)
    } else {
        billing_delta_spec(ev, policy)
    }
}

pub open spec fn classify_spec(
    check: CheckId,
    ev: DynamoDbEvidence,
    policy: DynamoDbPolicy,
    rates: DynamoDbRates,
) -> Classification {
    if !ev.deployed_table {
        Classification::NotAssessed(NotAssessedReason::MissingDeployment)
    } else if ev.billing_mode != BillingMode::Provisioned {
        Classification::NotEligible
    } else {
        match check {
            CheckId::AutoscalingMinimumPremium => classify_premium_spec(ev, policy, rates),
            CheckId::ProvisionedVsOnDemand => classify_billing_spec(ev, policy),
        }
    }
}

} // verus!
/// Classify one subject against one check. The premium is the demand-bounded
/// excess priced at a comparable rate, never the full provisioned cost.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, ev, policy, rates),
))]
pub fn classify(
    check: CheckId,
    ev: DynamoDbEvidence,
    policy: DynamoDbPolicy,
    rates: DynamoDbRates,
) -> Classification {
    let result = if !ev.deployed_table {
        Classification::NotAssessed(NotAssessedReason::MissingDeployment)
    } else if ev.billing_mode != BillingMode::Provisioned {
        Classification::NotEligible
    } else {
        match check {
            CheckId::AutoscalingMinimumPremium => classify_premium(ev, policy, rates),
            CheckId::ProvisionedVsOnDemand => classify_billing(ev, policy),
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == classify_spec(check, ev, policy, rates)) by {
            reveal(classify_spec);
            reveal(classify_premium_spec);
            reveal(classify_billing_spec);
            reveal(demand_gate_spec);
            reveal(billing_delta_spec);
            reveal(billing_evidence_shape_valid);
            reveal(threshold_classification_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (cost > 0 && cost >= threshold),
))]
#[cfg_attr(flux, flux::sig(fn(cost: i128, threshold: i128) -> bool[v: v == (cost > 0 && cost >= threshold)]))]
fn threshold_classification_reached(cost: i128, threshold: i128) -> bool {
    #[cfg(inventory_verus)]
    {
        cost > 0 && cost >= threshold
    }
    #[cfg(not(inventory_verus))]
    {
        flux_core::threshold_reached(cost, threshold)
    }
}

fn excess_units(ev: &DynamoDbEvidence) -> Option<i128> {
    #[cfg(inventory_verus)]
    {
        let read = if ev.read_min_capacity > ev.read_demand_floor {
            ev.read_min_capacity - ev.read_demand_floor
        } else {
            0
        };
        let write = if ev.write_min_capacity > ev.write_demand_floor {
            ev.write_min_capacity - ev.write_demand_floor
        } else {
            0
        };
        read.checked_add(write)
    }
    #[cfg(not(inventory_verus))]
    {
        flux_core::excess_capacity_units(
            ev.read_min_capacity,
            ev.read_demand_floor,
            ev.write_min_capacity,
            ev.write_demand_floor,
        )
    }
}

fn classify_premium(
    ev: DynamoDbEvidence,
    policy: DynamoDbPolicy,
    rates: DynamoDbRates,
) -> Classification {
    if !ev.scaling_policy_observed {
        return Classification::NotAssessed(NotAssessedReason::MissingScalingPolicy);
    }
    if !ev.interval_observed {
        return Classification::NotAssessed(NotAssessedReason::MissingObservationInterval);
    }
    if !ev.scope_observed {
        return Classification::NotAssessed(NotAssessedReason::MissingDependencyScope);
    }
    if !ev.min_capacity_observed {
        return Classification::NotAssessed(NotAssessedReason::MissingCapacity);
    }
    if !ev.demand_observed {
        return Classification::NotAssessed(NotAssessedReason::MissingDemand);
    }
    if !evidence_shape_valid(&ev, &policy) {
        return Classification::NotAssessed(NotAssessedReason::InvalidEvidence);
    }
    let Some(rate) = rates.rate_per_capacity_hour() else {
        return Classification::NotAssessed(NotAssessedReason::MissingRate);
    };
    if rate < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidEvidence);
    }
    let Some(excess) = excess_units(&ev) else {
        return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    };
    if excess == 0 {
        return Classification::NotEligible;
    }
    // Savings are projected to a fixed 30-day month, not reported for an
    // arbitrary observation-window duration.
    #[cfg(inventory_verus)]
    let premium = {
        let Some(monthly_units) = excess.checked_mul(MONTHLY_HOURS) else {
            return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
        };
        let Some(premium) = monthly_units.checked_mul(rate) else {
            return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
        };
        premium
    };
    #[cfg(not(inventory_verus))]
    let Some(premium) = flux_core::monthly_capacity_premium(excess, rate) else {
        return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    };
    if premium <= 0 {
        return Classification::NotEligible;
    }
    if ev.age_days < policy.retention_days {
        return Classification::NotEligible;
    }
    threshold_classification(premium, policy.minimum_premium_threshold)
}

fn classify_billing(ev: DynamoDbEvidence, policy: DynamoDbPolicy) -> Classification {
    if !ev.interval_observed {
        return Classification::NotAssessed(NotAssessedReason::MissingObservationInterval);
    }
    if !ev.scope_observed {
        return Classification::NotAssessed(NotAssessedReason::MissingDependencyScope);
    }
    if !billing_evidence_shape_valid(&ev, &policy) {
        return Classification::NotAssessed(NotAssessedReason::InvalidEvidence);
    }
    if !ev.billing_quantity_observed {
        return Classification::NotAssessed(NotAssessedReason::MissingComparableQuantity);
    }
    if ev.provisioned_request_units < 0 || ev.on_demand_request_units < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidEvidence);
    }
    if ev.provisioned_request_units != ev.on_demand_request_units {
        return Classification::NotAssessed(NotAssessedReason::MissingComparableQuantity);
    }
    if ev.provisioned_request_units == 0 {
        return Classification::NotEligible;
    }
    if !ev.costs_observed {
        return Classification::NotAssessed(NotAssessedReason::MissingCosts);
    }
    if ev.provisioned_rate_micros_per_request < 0 || ev.on_demand_rate_micros_per_request < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidEvidence);
    }
    #[cfg(inventory_verus)]
    let rate_delta = ev
        .provisioned_rate_micros_per_request
        .checked_sub(ev.on_demand_rate_micros_per_request);
    #[cfg(not(inventory_verus))]
    let rate_delta = flux_core::rate_delta(
        ev.provisioned_rate_micros_per_request,
        ev.on_demand_rate_micros_per_request,
    );
    let Some(rate_delta) = rate_delta else {
        return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    };
    if rate_delta <= 0 {
        return Classification::NotEligible;
    }
    #[cfg(inventory_verus)]
    let interval_cost = rate_delta.checked_mul(ev.provisioned_request_units);
    #[cfg(not(inventory_verus))]
    let interval_cost = flux_core::billing_interval_cost(rate_delta, ev.provisioned_request_units);
    let Some(interval_cost) = interval_cost else {
        return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    };
    #[cfg(inventory_verus)]
    let monthly_delta = interval_cost
        .checked_mul(MONTHLY_HOURS)
        .map(|monthly_numerator| monthly_numerator / ev.interval_hours);
    #[cfg(not(inventory_verus))]
    let monthly_delta = flux_core::monthly_billing_delta(interval_cost, ev.interval_hours);
    let Some(monthly_delta) = monthly_delta else {
        return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    };
    // Integer micros are rounded down conservatively when extrapolation is fractional.
    if monthly_delta <= 0 {
        return Classification::NotEligible;
    }
    threshold_classification(monthly_delta, policy.billing_delta_threshold)
}

#[cfg(not(inventory_verus))]
fn billing_evidence_shape_valid(ev: &DynamoDbEvidence, policy: &DynamoDbPolicy) -> bool {
    flux_core::billing_shape_valid(
        ev.interval_hours,
        ev.dependency_scope,
        ev.age_days,
        policy.billing_delta_threshold,
    )
}

#[cfg(not(inventory_verus))]
fn evidence_shape_valid(ev: &DynamoDbEvidence, policy: &DynamoDbPolicy) -> bool {
    flux_core::premium_shape_valid(
        ev.interval_hours,
        ev.dependency_scope,
        ev.read_min_capacity,
        ev.write_min_capacity,
        ev.read_demand_floor,
        ev.write_demand_floor,
        ev.provisioned_request_units,
        ev.on_demand_request_units,
        ev.age_days,
        policy.retention_days,
        policy.minimum_premium_threshold,
        policy.billing_delta_threshold,
    )
}

/// Deterministic pure threshold decision; the caller has proven positivity.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_classification_spec(cost, threshold),
))]
pub fn threshold_classification(cost: i128, threshold: i128) -> Classification {
    let result = if threshold_classification_reached(cost, threshold) {
        Classification::Priced {
            monthly_savings: cost,
        }
    } else {
        Classification::BelowThreshold {
            monthly_delta: cost,
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == threshold_classification_spec(cost, threshold)) by {
            reveal(threshold_classification_spec);
        }
    }
    result
}

/// Cleanup guidance for a classified subject. A priced result carries
/// destructive guidance only when the table is neither protected nor under a
/// retention hold; pricing itself is never altered by those flags.
#[cfg_attr(inventory_verus, verus_verify)]
pub fn decide(check: CheckId, ev: DynamoDbEvidence, classification: Classification) -> Decision {
    Decision {
        check,
        classification,
        cleanup_guidance: matches!(classification, Classification::Priced { .. })
            && !ev.protected
            && !ev.retained,
    }
}

include!("wdynamodb03/savings.rs");

#[cfg(test)]
mod tests {
    include!("wdynamodb03/tests.rs");
}
