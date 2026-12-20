//! wrds04 — RDS oversized serverless minimum and provisioned IOPS headroom.
//! The pure decision core lives in `wrds04/decision.rs` and is used unchanged
//! by the unit tests and the Verus root proof.
//!
//! Both checks identify reducible provisioned capacity only when configured
//! capacity exceeds threshold-adjusted observed utilization. A priced component
//! is published only for that unused headroom; otherwise the finding stays
//! hygiene-only and records why savings are not assessed.

mod decision;

#[cfg(not(inventory_verus))]
pub mod consumer;
#[cfg(not(inventory_verus))]
pub(crate) use decision::RateBinding;

pub use decision::{
    CheckId, Classification, MAX_UNITS_PER_LOOKBACK_HOUR, NotAssessedReason, SavingsRate,
    WorkloadEvidence, WorkloadKind, classify,
};

/// Both policies price only configured capacity above twice observed usage.
pub const OVERSIZED_MINIMUM_THRESHOLD: i128 = 2;
pub const IOPS_HEADROOM_THRESHOLD: i128 = 2;

#[cfg(not(inventory_verus))]
fn date_is_current_for_finding(
    finding: crate::evidence::view::FindingView<'_>,
    price_date: crate::prices::p01::PriceDate,
) -> bool {
    let Ok(timestamp_seconds) =
        i64::try_from(finding.finding().envelope().observed_at_ms() / 1_000)
    else {
        return false;
    };
    let Ok(observed) = time::OffsetDateTime::from_unix_timestamp(timestamp_seconds) else {
        return false;
    };
    let Ok(month) = time::Month::try_from(price_date.month()) else {
        return false;
    };
    let Ok(effective) =
        time::Date::from_calendar_date(i32::from(price_date.year()), month, price_date.day())
    else {
        return false;
    };
    effective <= observed.date()
}

#[cfg(not(inventory_verus))]
impl SavingsRate {
    /// Bind the resolved index quote to the exact reducible quantity. The
    /// classifier still performs all threshold and arithmetic decisions.
    pub(crate) fn from_rds_binding(
        mut binding: RateBinding,
        excess_units: i128,
    ) -> Option<Self> {
        if excess_units <= 0 || binding.unit_price <= 0 {
            return None;
        }
        binding.exact_amount_scaled = binding.unit_price.checked_mul(excess_units)?;
        Some(Self {
            usd_micros_per_unit: Some(binding.unit_price),
            binding: Some(binding),
        })
    }

    pub(crate) fn is_bound_to(
        &self,
        check: CheckId,
        finding: crate::evidence::view::FindingView<'_>,
        required_excess_units: Option<i128>,
        sku_digest: Option<[u8; 32]>,
        dimension_digest: Option<[u8; 32]>,
    ) -> bool {
        let Some(binding) = self.binding.as_ref() else {
            return false;
        };
        binding.check == check
            && binding.resource_digest == *finding.resource().digest().as_bytes()
            && finding.finding().subject_key() == finding.resource().id.as_str().as_bytes()
            && binding.stable_id == *finding.stable_id().as_bytes()
            && binding.evidence_reference
                == *finding
                    .finding()
                    .selected_provenance()
                    .evidence_reference()
                    .as_bytes()
            && binding.period == finding.finding().period()
            && binding.region_digest
                == *blake3::hash(finding.resource().region.as_str().as_bytes()).as_bytes()
            && binding.source_region_digest == binding.region_digest
            && binding
                .source_partition
                .accepts_region(finding.resource().region.as_str())
            && binding.effective_date <= binding.source_date
            && date_is_current_for_finding(finding, binding.source_date)
            && date_is_current_for_finding(finding, binding.effective_date)
            && binding.source_sha256 != [0; 32]
            && binding.currency == crate::prices::p01::Currency::USD
            && binding.unit_price == self.usd_micros_per_unit.unwrap_or(-1)
            && finding.finding().rule_id() == check.finding_rule_id()
            && sku_digest == Some(binding.sku_digest)
            && dimension_digest == Some(binding.dimension_digest)
            && required_excess_units.is_some_and(|units| {
                units > 0 && units.checked_mul(binding.unit_price) == Some(binding.exact_amount_scaled)
            })
    }
}

/// Serverless: observed average ACU cannot exceed the hourly ACU ceiling per
/// lookback hour. Provisioned IOPS: peak IOPS is bounded by the same policy
/// interval bound shared with the decision core.
pub const fn utilization_interval_bound(lookback_hours: i128) -> Option<i128> {
    lookback_hours.checked_mul(MAX_UNITS_PER_LOOKBACK_HOUR)
}

/// Static policy description for one check, mirroring the wrds01 policy
/// table shape: what is eligible, which sources feed it, what the signal is,
/// what blocks it, and what the guidance says.
pub struct PolicyRule {
    pub check: CheckId,
    pub eligible_kind: &'static str,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub signal: &'static str,
    pub threshold: i128,
    pub lookback_hours: i128,
    pub exclusion: &'static str,
    pub remediation: &'static str,
}

pub const POLICY_RULES: [PolicyRule; 2] = [
    PolicyRule {
        check: CheckId::OversizedServerlessMinimum,
        eligible_kind: "AWS::RDS::DBCluster",
        aws_source: "rds:DescribeDBClusters+cloudwatch:GetMetricData",
        units: "ACU-Hr",
        signal: "configured minimum ACU exceeds twice observed average ACU",
        threshold: OVERSIZED_MINIMUM_THRESHOLD,
        lookback_hours: 744,
        exclusion: "protection or retention duty observed for the cluster",
        remediation: "lower the Aurora Serverless minimum ACU capacity toward twice observed utilization",
    },
    PolicyRule {
        check: CheckId::ProvisionedIopsHeadroom,
        eligible_kind: "AWS::RDS::DBInstance",
        aws_source: "rds:DescribeDBInstances+cloudwatch:GetMetricData",
        units: "IOPS-Mo",
        signal: "provisioned IOPS exceeds twice observed peak IOPS",
        threshold: IOPS_HEADROOM_THRESHOLD,
        lookback_hours: 744,
        exclusion: "protection or retention duty observed for the instance",
        remediation: "reduce provisioned IOPS toward twice observed peak utilization",
    },
];

/// The decision core receives the table threshold as an input so classification
/// stays pure and independently provable.
pub const fn threshold_for(check: CheckId) -> i128 {
    policy_rule_for(check).threshold
}

pub const fn policy_rule_for(check: CheckId) -> &'static PolicyRule {
    match check {
        CheckId::OversizedServerlessMinimum => &POLICY_RULES[0],
        CheckId::ProvisionedIopsHeadroom => &POLICY_RULES[1],
    }
}

#[cfg(test)]
mod tests;

#[cfg(all(test, not(inventory_verus)))]
mod consumer_tests {
    use super::consumer::consumer_tests;

    #[test]
    fn both_rds_checks_project_live_priced_evidence_and_recover() -> Result<(), Box<dyn std::error::Error>> {
        consumer_tests::live_pricing_and_recovery()
    }

    #[test]
    fn unavailable_and_protected_evidence_never_publish_cost() -> Result<(), Box<dyn std::error::Error>> {
        consumer_tests::unavailable_and_protected_are_rejected()
    }

    #[test]
    fn same_day_price_cutover_uses_observation_time() -> Result<(), Box<dyn std::error::Error>> {
        consumer_tests::same_day_price_cutover_uses_observation_time()
    }

    #[test]
    fn mismatched_product_dimensions_cannot_price_deployed_resource() -> Result<(), Box<dyn std::error::Error>> {
        consumer_tests::mismatched_product_dimensions_cannot_price_deployed_resource()
    }

    #[test]
    fn stale_observation_cannot_price_current_counterexample() -> Result<(), Box<dyn std::error::Error>> {
        consumer_tests::stale_observation_cannot_price_current_counterexample()
    }

    #[test]
    fn foreign_findings_are_rejected() -> Result<(), Box<dyn std::error::Error>> {
        consumer_tests::foreign_findings_are_rejected()
    }

    #[test]
    fn exact_thresholds_and_duplicate_evidence_are_bounded() -> Result<(), Box<dyn std::error::Error>> {
        consumer_tests::threshold_and_duplicate_evidence_are_bounded()
    }
}
