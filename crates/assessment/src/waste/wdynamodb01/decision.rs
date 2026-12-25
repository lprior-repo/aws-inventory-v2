#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    IdleProvisionedTable,
    UnusedSecondaryIndex,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl CheckId {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result@ == match self {
            CheckId::IdleProvisionedTable => "wdynamodb01.idle_provisioned_table"@,
            CheckId::UnusedSecondaryIndex => "wdynamodb01.unused_secondary_index"@,
        },
    ))]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::IdleProvisionedTable => "wdynamodb01.idle_provisioned_table",
            Self::UnusedSecondaryIndex => "wdynamodb01.unused_secondary_index",
        }
    }

    #[cfg(not(inventory_verus))]
    pub const fn source_unit(&self) -> (&'static str, &'static str) {
        match self {
            Self::IdleProvisionedTable => {
                ("dynamodb:DescribeTable+CloudWatch", "capacity-unit-hour")
            }
            Self::UnusedSecondaryIndex => (
                "dynamodb:DescribeTable+CloudWatch",
                "index-capacity-unit-hour",
            ),
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    Table,
    SecondaryIndex,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BillingMode {
    ProvisionedOnly,
    OnDemand,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DynamoDbEvidence {
    pub resource_kind: ResourceKind,
    pub billing_mode: BillingMode,
    pub observations_available: bool,
    pub lookback_hours: Option<i128>,
    pub observed_read_units: Option<i128>,
    pub table_read_units: Option<i128>,
    pub age_days: i128,
    pub read_capacity_unit_hours: Option<i128>,
    pub write_capacity_unit_hours: Option<i128>,
    pub index_identity: Option<[u8; 32]>,
    pub deployed_resource_digest: Option<[u8; 32]>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DynamoDbPolicy {
    pub idle_read_threshold: i128,
    pub min_lookback_hours: i128,
    pub retention_days: i128,
    pub savings_threshold: i128,
}

#[cfg(not(inventory_verus))]
impl DynamoDbPolicy {
    pub const fn default_policy() -> Self {
        Self {
            idle_read_threshold: 0,
            min_lookback_hours: 336,
            retention_days: 30,
            savings_threshold: 100,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuoteUnit {
    ReadCapacityUnitHours,
    WriteCapacityUnitHours,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuoteCurrency {
    Usd,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RateAuthority {
    pub(super) region_digest: [u8; 32],
    pub(super) read: Option<RateComponentAuthority>,
    pub(super) write: Option<RateComponentAuthority>,
    pub(super) currency: QuoteCurrency,
    pub(super) effective_date: (u16, u8, u8),
    pub(super) source_date: (u16, u8, u8),
    #[cfg(not(any(inventory_verus, flux)))]
    pub(super) source_partition: inventory_fleet_core::Partition,
    pub(super) source_sha256: [u8; 32],
    pub(super) resource_digest: [u8; 32],
    pub(super) stable_id: [u8; 32],
    pub(super) evidence_reference: [u8; 32],
    pub(super) period: u64,
    pub(super) check: CheckId,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RateComponentAuthority {
    pub(super) unit: QuoteUnit,
    pub(super) sku_digest: [u8; 32],
    pub(super) dimension_digest: [u8; 32],
    pub(super) effective_date: (u16, u8, u8),
}

#[cfg(not(any(inventory_verus, flux)))]
impl RateAuthority {
    pub(super) fn matches(
        &self,
        input: &super::DynamoDbInput,
        finding: &crate::evidence::view::FindingView<'_>,
    ) -> bool {
        self.region_digest
            == *blake3::hash(finding.resource().region.as_str().as_bytes()).as_bytes()
            && self.resource_digest == *finding.resource().digest().as_bytes()
            && self.stable_id == *finding.stable_id().as_bytes()
            && self.evidence_reference
                == *finding
                    .finding()
                    .selected_provenance()
                    .evidence_reference()
                    .as_bytes()
            && self.period == finding.finding().period()
            && self.check == input.check
            && self.currency == QuoteCurrency::Usd
            && self.read.is_some() == input.evidence.read_capacity_unit_hours.is_some()
            && self.write.is_some() == input.evidence.write_capacity_unit_hours.is_some()
            && self.read.is_none_or(|rate| {
                rate.unit == QuoteUnit::ReadCapacityUnitHours
                    && rate.sku_digest != [0; 32]
                    && rate.dimension_digest != [0; 32]
            })
            && self.write.is_none_or(|rate| {
                rate.unit == QuoteUnit::WriteCapacityUnitHours
                    && rate.sku_digest != [0; 32]
                    && rate.dimension_digest != [0; 32]
            })
            && self.read.is_none_or(|rate| {
                rate.effective_date <= self.effective_date
                    && rate.effective_date <= self.source_date
                    && rate.sku_digest != [0; 32]
                    && rate.dimension_digest != [0; 32]
            })
            && self.write.is_none_or(|rate| {
                rate.effective_date <= self.effective_date
                    && rate.effective_date <= self.source_date
                    && rate.sku_digest != [0; 32]
                    && rate.dimension_digest != [0; 32]
            })
            && self.source_partition == inventory_fleet_core::Partition::Aws
            && self.region_digest
                == *blake3::hash(finding.resource().region.as_str().as_bytes()).as_bytes()
            && input.binding.resource == *finding.resource()
            && input.binding.stable_id == finding.stable_id()
            && input.binding.evidence_reference.as_bytes() == &self.evidence_reference
            && input.evidence.deployed_resource_digest == Some(self.resource_digest)
            && input
                .evidence
                .read_capacity_unit_hours
                .is_none_or(|quantity| quantity >= 0)
            && input
                .evidence
                .write_capacity_unit_hours
                .is_none_or(|quantity| quantity >= 0)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DynamoDbRates {
    pub(super) read_rate_per_unit_hour: Option<i128>,
    pub(super) write_rate_per_unit_hour: Option<i128>,
    pub(super) authority: Option<RateAuthority>,
}

impl DynamoDbRates {
    pub const fn unpriced() -> Self {
        Self {
            read_rate_per_unit_hour: None,
            write_rate_per_unit_hour: None,
            authority: None,
        }
    }

    pub(super) const fn from_resolved_quote(
        read_rate_per_unit_hour: Option<i128>,
        write_rate_per_unit_hour: Option<i128>,
        authority: RateAuthority,
    ) -> Self {
        Self {
            read_rate_per_unit_hour,
            write_rate_per_unit_hour,
            authority: Some(authority),
        }
    }
}

#[cfg(all(not(inventory_verus), any(test, kani)))]
impl DynamoDbRates {
    #[cfg(not(inventory_verus))]
    pub const fn resolved(rate_per_unit_hour: i128) -> Self {
        Self {
            read_rate_per_unit_hour: Some(rate_per_unit_hour),
            write_rate_per_unit_hour: None,
            authority: None,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidObservation,
    InvalidRate,
    InvalidPolicy,
    InvalidBinding,
    MissingDeployedIdentity,
    MissingObservation,
    MissingLookback,
    MissingTableObservation,
    MissingQuantity,
    MissingRate,
    ArithmeticOverflow,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { monthly_cost: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg(inventory_verus)]
verus! {

pub closed spec fn read_rate(rates: DynamoDbRates) -> Option<i128> {
    rates.read_rate_per_unit_hour
}

pub closed spec fn write_rate(rates: DynamoDbRates) -> Option<i128> {
    rates.write_rate_per_unit_hour
}

proof fn rate_projections_match_fields(rates: DynamoDbRates)
    ensures
        read_rate(rates) == rates.read_rate_per_unit_hour
            && write_rate(rates) == rates.write_rate_per_unit_hour,
{
}

impl DynamoDbRates {
    pub(super) fn from_rates(
        read: Option<i128>,
        write: Option<i128>,
    ) -> (result: DynamoDbRates)
        ensures
            read_rate(result) == read && write_rate(result) == write,
    {
        let result = DynamoDbRates {
            read_rate_per_unit_hour: read,
            write_rate_per_unit_hour: write,
            authority: None,
        };
        proof! {
            assert(read_rate(result) == read && write_rate(result) == write) by {
            }
        }
        result
    }
}

impl DynamoDbRates {
    pub(super) fn resolved(rate_per_unit_hour: i128) -> (result: DynamoDbRates)
        ensures
            read_rate(result) == Some(rate_per_unit_hour)
                && write_rate(result) == None,
    {
        DynamoDbRates::from_rates(Some(rate_per_unit_hour), None)
    }
}


pub open spec fn opt_nonneg(value: Option<i128>) -> bool {
    match value { Some(v) => v >= 0, None => true }
}

pub open spec fn quantities_valid(ev: DynamoDbEvidence) -> bool {
    opt_nonneg(ev.lookback_hours)
        && opt_nonneg(ev.observed_read_units)
        && opt_nonneg(ev.table_read_units)
        && ev.age_days >= 0
        && opt_nonneg(ev.read_capacity_unit_hours)
        && opt_nonneg(ev.write_capacity_unit_hours)
}

pub open spec fn policy_valid(policy: DynamoDbPolicy) -> bool {
    policy.idle_read_threshold >= 0
        && policy.min_lookback_hours >= 0
        && policy.retention_days >= 0
        && policy.savings_threshold >= 0
}

pub open spec fn idle_signal_valid(ev: DynamoDbEvidence, policy: DynamoDbPolicy) -> bool {
    ev.observations_available
        && match ev.lookback_hours {
            Some(hours) => hours >= policy.min_lookback_hours,
            None => false,
        }
        && match ev.observed_read_units {
            Some(reads) => reads <= policy.idle_read_threshold,
            None => false,
        }
}

pub open spec fn threshold_classification_spec(cost: i128, threshold: i128) -> Classification {
    if cost > 0 && cost >= threshold {
        Classification::Priced { monthly_savings: cost }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    }
}

pub open spec fn either_side(cost: i128, threshold: i128) -> bool {
    match threshold_classification_spec(cost, threshold) {
        Classification::Priced { monthly_savings } => {
            monthly_savings == cost && cost > 0 && cost >= threshold
        }
        Classification::BelowThreshold { monthly_cost } => {
            monthly_cost == cost && (cost <= 0 || cost < threshold)
        }
        _ => false,
    }
}

#[verifier::opaque]
pub open spec fn checked_product_spec(quantity: i128, rate: i128) -> Option<i128> {
    quantity.checked_mul(rate)
}

pub open spec fn truncated_micros_spec(raw: int) -> int {
    if raw >= 0int {
        raw / 10_000int
    } else {
        0int - ((0int - (raw + 1int)) / 10_000int)
            - (if (0int - (raw + 1int)) % 10_000int == 9_999int { 1int } else { 0int })
    }
}

pub open spec fn priced_gate_spec(
    ev: DynamoDbEvidence,
    policy: DynamoDbPolicy,
    rates: DynamoDbRates,
    threshold: i128,
) -> Classification {
    if !policy_valid(policy) {
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else if matches!((ev.read_capacity_unit_hours, ev.write_capacity_unit_hours), (None, None)) {
        Classification::NotAssessed(NotAssessedReason::MissingQuantity)
    } else if (match (ev.read_capacity_unit_hours, read_rate(rates)) {
        (Some(_), None) => true,
        _ => false,
    }) || (match (ev.write_capacity_unit_hours, write_rate(rates)) {
        (Some(_), None) => true,
        _ => false,
    })
    {
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    } else if match read_rate(rates) {
        Some(rate) => rate < 0,
        None => false,
    } || match write_rate(rates) {
        Some(rate) => rate < 0,
        None => false,
    } {
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    } else if ev.age_days < policy.retention_days {
        Classification::NotEligible
    } else {
        match capacity_cost_spec(ev, rates) {
            None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            Some(cost) => threshold_classification_spec(cost, threshold),
        }
    }
}

pub open spec fn capacity_cost_spec(ev: DynamoDbEvidence, rates: DynamoDbRates) -> Option<i128> {
    let read_cost = match (ev.read_capacity_unit_hours, read_rate(rates)) {
        (None, None) => Some(0i128),
        (Some(quantity), Some(rate)) => checked_product_spec(quantity, rate),
        _ => None,
    };
    let write_cost = match (ev.write_capacity_unit_hours, write_rate(rates)) {
        (None, None) => Some(0i128),
        (Some(quantity), Some(rate)) => checked_product_spec(quantity, rate),
        _ => None,
    };
    match (read_cost, write_cost) {
        (Some(read), Some(write)) => match read.checked_add(write) {
            Some(raw) => Some(truncated_micros_spec(raw as int) as i128),
            None => None,
        },
        _ => None,
    }
}

pub open spec fn classify_idle_table_spec(
    ev: DynamoDbEvidence,
    policy: DynamoDbPolicy,
    rates: DynamoDbRates,
) -> Classification {
    if match (ev.resource_kind, ev.billing_mode) {
        (ResourceKind::Table, BillingMode::ProvisionedOnly) => false,
        _ => true,
    } {
        Classification::NotEligible
    } else if !ev.observations_available {
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    } else if match ev.lookback_hours {
        Some(_) => false,
        None => true,
    } {
        Classification::NotAssessed(NotAssessedReason::MissingLookback)
    } else if match ev.observed_read_units {
        Some(_) => false,
        None => true,
    } {
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    } else if !policy_valid(policy) {
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else if match ev.lookback_hours {
        Some(hours) => hours < policy.min_lookback_hours,
        None => false,
    } {
        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
    } else if match ev.observed_read_units {
        Some(reads) => reads < 0 || reads > policy.idle_read_threshold,
        None => false,
    } {
        Classification::NotEligible
    } else {
        priced_gate_spec(ev, policy, rates, policy.savings_threshold)
    }
}

pub open spec fn classify_unused_index_spec(
    ev: DynamoDbEvidence,
    policy: DynamoDbPolicy,
    rates: DynamoDbRates,
) -> Classification {
    if match (ev.resource_kind, ev.billing_mode) {
        (ResourceKind::SecondaryIndex, BillingMode::ProvisionedOnly) => false,
        _ => true,
    } {
        Classification::NotEligible
    } else if !ev.observations_available {
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    } else if match ev.lookback_hours {
        Some(_) => false,
        None => true,
    } {
        Classification::NotAssessed(NotAssessedReason::MissingLookback)
    } else if match ev.observed_read_units {
        Some(_) => false,
        None => true,
    } {
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    } else if ev.table_read_units.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingTableObservation)
    } else if !policy_valid(policy) {
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else if match ev.lookback_hours {
        Some(hours) => hours < policy.min_lookback_hours,
        None => false,
    } {
        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
    } else if match ev.observed_read_units {
        Some(reads) => reads < 0 || reads > policy.idle_read_threshold,
        None => false,
    } || match ev.table_read_units {
        Some(reads) => reads <= 0,
        None => false,
    } {
        Classification::NotEligible
    } else {
        priced_gate_spec(ev, policy, rates, policy.savings_threshold)
    }
}

pub open spec fn classify_spec(
    check: CheckId,
    ev: DynamoDbEvidence,
    policy: DynamoDbPolicy,
    rates: DynamoDbRates,
) -> Classification {
    if match ev.deployed_resource_digest {
        Some(_) => false,
        None => true,
    } {
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    } else if !quantities_valid(ev) {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else {
        match check {
            CheckId::IdleProvisionedTable => classify_idle_table_spec(ev, policy, rates),
            CheckId::UnusedSecondaryIndex => classify_unused_index_spec(ev, policy, rates),
        }
    }
}

}

#[cfg_attr(flux, flux::sig(fn(raw: i128) -> i128[if raw >= 0 { raw / 10_000 } else { 0 - ((0 - (raw + 1)) / 10_000) - if ((0 - (raw + 1)) % 10_000 == 9_999) { 1 } else { 0 } }]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result as int == truncated_micros_spec(raw as int)))]
#[allow(clippy::arithmetic_side_effects)]
pub(super) fn truncated_micros(raw: i128) -> i128 {
    if raw < 0 {
        let magnitude_minus_one = 0 - (raw + 1);
        let quotient = magnitude_minus_one / 10_000;
        let round_up = if magnitude_minus_one % 10_000 == 9_999 {
            1
        } else {
            0
        };
        0 - quotient - round_up
    } else {
        raw / 10_000
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_classification_spec(cost, threshold),
))]
pub fn threshold_classification(cost: i128, threshold: i128) -> Classification {
    let result = if cost > 0 && cost >= threshold {
        Classification::Priced {
            monthly_savings: cost,
        }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    };
    #[cfg(inventory_verus)]
    proof! { assert(result == threshold_classification_spec(cost, threshold)) by {
        reveal(threshold_classification_spec);
    } }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == priced_gate_spec(ev, policy, rates, threshold),
))]
fn priced_gate(
    ev: DynamoDbEvidence,
    policy: DynamoDbPolicy,
    rates: DynamoDbRates,
    threshold: i128,
) -> Classification {
    #[cfg(inventory_verus)]
    proof! {
        rate_projections_match_fields(rates);
        assert((ev.read_capacity_unit_hours, rates.read_rate_per_unit_hour)
            == (ev.read_capacity_unit_hours, read_rate(rates)));
        assert((ev.write_capacity_unit_hours, rates.write_rate_per_unit_hour)
            == (ev.write_capacity_unit_hours, write_rate(rates)));
    }
    let result = if !policy_valid_native(policy) {
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else if matches!(
        (ev.read_capacity_unit_hours, ev.write_capacity_unit_hours),
        (None, None)
    ) {
        Classification::NotAssessed(NotAssessedReason::MissingQuantity)
    } else if matches!(
        (ev.read_capacity_unit_hours, rates.read_rate_per_unit_hour),
        (Some(_), None)
    ) || matches!(
        (ev.write_capacity_unit_hours, rates.write_rate_per_unit_hour),
        (Some(_), None)
    ) {
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    } else if matches!(rates.read_rate_per_unit_hour, Some(rate) if rate < 0)
        || matches!(rates.write_rate_per_unit_hour, Some(rate) if rate < 0)
    {
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    } else if ev.age_days < policy.retention_days {
        Classification::NotEligible
    } else {
        let read_cost = match (ev.read_capacity_unit_hours, rates.read_rate_per_unit_hour) {
            (None, None) => Some(0),
            (Some(quantity), Some(rate)) => quantity.checked_mul(rate),
            _ => None,
        };
        let write_cost = match (ev.write_capacity_unit_hours, rates.write_rate_per_unit_hour) {
            (None, None) => Some(0),
            (Some(quantity), Some(rate)) => quantity.checked_mul(rate),
            _ => None,
        };
        match (read_cost, write_cost) {
            (Some(read), Some(write)) => match read.checked_add(write) {
                Some(raw) => threshold_classification(truncated_micros(raw), threshold),
                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            },
            _ => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == priced_gate_spec(ev, policy, rates, threshold)) by {
            rate_projections_match_fields(rates);
            reveal(priced_gate_spec);

            reveal(capacity_cost_spec);
            reveal(checked_product_spec);
            reveal(threshold_classification_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == policy_valid(policy),
))]
fn policy_valid_native(policy: DynamoDbPolicy) -> bool {
    policy.idle_read_threshold >= 0
        && policy.min_lookback_hours >= 0
        && policy.retention_days >= 0
        && policy.savings_threshold >= 0
}

#[cfg_attr(flux, flux::sig(fn(evidence_available: bool, lookback_hours: i128, minimum_lookback_hours: i128, observed_reads: i128, idle_read_threshold: i128) -> bool[evidence_available && lookback_hours >= 0 && minimum_lookback_hours >= 0 && lookback_hours >= minimum_lookback_hours && observed_reads >= 0 && idle_read_threshold >= 0 && observed_reads <= idle_read_threshold]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (evidence_available && lookback_hours >= 0 && minimum_lookback_hours >= 0 && lookback_hours >= minimum_lookback_hours && observed_reads >= 0 && idle_read_threshold >= 0 && observed_reads <= idle_read_threshold),))]
pub(crate) const fn idle_table_candidate_admitted(
    evidence_available: bool,
    lookback_hours: i128,
    minimum_lookback_hours: i128,
    observed_reads: i128,
    idle_read_threshold: i128,
) -> bool {
    evidence_available
        && lookback_hours >= 0
        && minimum_lookback_hours >= 0
        && lookback_hours >= minimum_lookback_hours
        && observed_reads >= 0
        && idle_read_threshold >= 0
        && observed_reads <= idle_read_threshold
}

#[cfg_attr(flux, flux::sig(fn(evidence_available: bool, lookback_hours: i128, minimum_lookback_hours: i128, index_reads: i128, table_reads: i128, idle_read_threshold: i128) -> bool[evidence_available && lookback_hours >= 0 && minimum_lookback_hours >= 0 && lookback_hours >= minimum_lookback_hours && index_reads >= 0 && table_reads >= 0 && idle_read_threshold >= 0 && index_reads <= idle_read_threshold && table_reads != 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (evidence_available && lookback_hours >= 0 && minimum_lookback_hours >= 0 && lookback_hours >= minimum_lookback_hours && index_reads >= 0 && table_reads >= 0 && idle_read_threshold >= 0 && index_reads <= idle_read_threshold && table_reads != 0),))]
pub(crate) const fn unused_index_candidate_admitted(
    evidence_available: bool,
    lookback_hours: i128,
    minimum_lookback_hours: i128,
    index_reads: i128,
    table_reads: i128,
    idle_read_threshold: i128,
) -> bool {
    evidence_available
        && lookback_hours >= 0
        && minimum_lookback_hours >= 0
        && lookback_hours >= minimum_lookback_hours
        && index_reads >= 0
        && table_reads >= 0
        && idle_read_threshold >= 0
        && index_reads <= idle_read_threshold
        && table_reads != 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_idle_table_spec(ev, policy, rates),
))]
fn classify_idle_table(
    ev: DynamoDbEvidence,
    policy: DynamoDbPolicy,
    rates: DynamoDbRates,
) -> Classification {
    match (ev.resource_kind, ev.billing_mode) {
        (ResourceKind::Table, BillingMode::ProvisionedOnly) => {
            let policy_is_valid = policy_valid_native(policy);
            let result = if !ev.observations_available {
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            } else if ev.lookback_hours.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingLookback)
            } else if ev.observed_read_units.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            } else if !policy_is_valid {
                Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
            } else if match ev.lookback_hours {
                Some(hours) => hours < policy.min_lookback_hours,
                None => false,
            } {
                Classification::NotAssessed(NotAssessedReason::InvalidObservation)
            } else if !idle_table_candidate_admitted(
                ev.observations_available
                    && ev.lookback_hours.is_some()
                    && ev.observed_read_units.is_some(),
                ev.lookback_hours.unwrap_or(0),
                policy.min_lookback_hours,
                ev.observed_read_units.unwrap_or(0),
                policy.idle_read_threshold,
            ) {
                Classification::NotEligible
            } else {
                priced_gate(ev, policy, rates, policy.savings_threshold)
            };
            #[cfg(inventory_verus)]
            proof! {
                assert(policy_is_valid == policy_valid(policy));
                rate_projections_match_fields(rates);
                reveal(checked_product_spec);
                assert(result == classify_idle_table_spec(ev, policy, rates));
            }
            result
        }
        _ => {
            #[cfg(inventory_verus)]
            proof! {
                reveal(classify_idle_table_spec);
                assert(Classification::NotEligible == classify_idle_table_spec(ev, policy, rates));
            }
            Classification::NotEligible
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_unused_index_spec(ev, policy, rates),
))]
fn classify_unused_index(
    ev: DynamoDbEvidence,
    policy: DynamoDbPolicy,
    rates: DynamoDbRates,
) -> Classification {
    match (ev.resource_kind, ev.billing_mode) {
        (ResourceKind::SecondaryIndex, BillingMode::ProvisionedOnly) => {
            let policy_is_valid = policy_valid_native(policy);
            let result = if !ev.observations_available {
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            } else if ev.lookback_hours.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingLookback)
            } else if ev.observed_read_units.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            } else if ev.table_read_units.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingTableObservation)
            } else if !policy_is_valid {
                Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
            } else if match ev.lookback_hours {
                Some(hours) => hours < policy.min_lookback_hours,
                None => false,
            } {
                Classification::NotAssessed(NotAssessedReason::InvalidObservation)
            } else if !unused_index_candidate_admitted(
                ev.observations_available
                    && ev.lookback_hours.is_some()
                    && ev.observed_read_units.is_some()
                    && ev.table_read_units.is_some(),
                ev.lookback_hours.unwrap_or(0),
                policy.min_lookback_hours,
                ev.observed_read_units.unwrap_or(0),
                ev.table_read_units.unwrap_or(0),
                policy.idle_read_threshold,
            ) {
                Classification::NotEligible
            } else {
                priced_gate(ev, policy, rates, policy.savings_threshold)
            };
            #[cfg(inventory_verus)]
            proof! {
                assert(policy_is_valid == policy_valid(policy));
                rate_projections_match_fields(rates);
                reveal(checked_product_spec);
                assert(result == classify_unused_index_spec(ev, policy, rates));
            }
            result
        }
        _ => {
            #[cfg(inventory_verus)]
            proof! {
                reveal(classify_unused_index_spec);
                assert(Classification::NotEligible == classify_unused_index_spec(ev, policy, rates));
            }
            Classification::NotEligible
        }
    }
}

#[cfg_attr(flux, flux::sig(fn(value: i128) -> bool[value >= 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (value >= 0),))]
pub(crate) fn quantity_component_admitted(value: i128) -> bool {
    value >= 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == quantities_valid(ev),
))]
fn quantities_valid_native(ev: DynamoDbEvidence) -> bool {
    let result = match ev.lookback_hours {
        Some(amount) => quantity_component_admitted(amount),
        None => true,
    } && match ev.observed_read_units {
        Some(amount) => quantity_component_admitted(amount),
        None => true,
    } && match ev.table_read_units {
        Some(amount) => quantity_component_admitted(amount),
        None => true,
    } && ev.age_days >= 0
        && match ev.read_capacity_unit_hours {
            Some(amount) => quantity_component_admitted(amount),
            None => true,
        }
        && match ev.write_capacity_unit_hours {
            Some(amount) => quantity_component_admitted(amount),
            None => true,
        };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == quantities_valid(ev)) by {
            reveal(quantities_valid);
            reveal(opt_nonneg);
        }
    }
    result
}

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
    #[cfg(inventory_verus)]
    let deployed_identity = ev.deployed_resource_digest.is_some();
    let quantities_are_valid = quantities_valid_native(ev);
    let result = match ev.deployed_resource_digest {
        None => Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity),
        Some(_) => match quantities_are_valid {
            false => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
            true => match check {
                CheckId::IdleProvisionedTable => classify_idle_table(ev, policy, rates),
                CheckId::UnusedSecondaryIndex => classify_unused_index(ev, policy, rates),
            },
        },
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(quantities_are_valid == quantities_valid(ev));
        assert(deployed_identity == ev.deployed_resource_digest.is_some());
        assert(result == classify_spec(check, ev, policy, rates)) by {
            reveal(classify_spec);
            reveal(classify_idle_table_spec);
            reveal(classify_unused_index_spec);
        }
    }
    result
}
