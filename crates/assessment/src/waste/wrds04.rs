mod decision;

#[cfg(not(inventory_verus))]
pub mod consumer;
#[cfg(not(inventory_verus))]
pub use consumer::NoEconomicClaimReason;
#[cfg(not(inventory_verus))]
pub(crate) use decision::RateBinding;

pub use decision::{
    CheckId, Classification, NotAssessedReason, PolicyRule, PolicySlot, SavingsRate,
    WorkloadEvidence, WorkloadKind, classify,
};

#[cfg(not(inventory_verus))]
pub use decision::ObservationAggregation;

pub const OVERSIZED_MINIMUM_THRESHOLD: i128 = PolicySlot::ServerlessMinimum.threshold();
pub const IOPS_HEADROOM_THRESHOLD: i128 = PolicySlot::ProvisionedIops.threshold();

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
    pub(crate) fn from_rds_binding(mut binding: RateBinding, excess_units: i128) -> Option<Self> {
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
                units > 0
                    && units.checked_mul(binding.unit_price) == Some(binding.exact_amount_scaled)
            })
    }
}

pub const fn threshold_for(check: CheckId) -> i128 {
    policy_rule_for(check).threshold
}

pub const fn policy_rule_for(check: CheckId) -> &'static PolicyRule {
    match check {
        CheckId::OversizedServerlessMinimum => &decision::SERVERLESS_POLICY_RULE,
        CheckId::ProvisionedIopsHeadroom => &decision::PROVISIONED_IOPS_POLICY_RULE,
    }
}

#[cfg(test)]
mod tests;

#[cfg(all(test, not(inventory_verus)))]
#[test]
fn consumer_tests_both_rds_checks_project_live_priced_evidence_and_recover() {
    consumer::consumer_tests::both_rds_checks_project_live_priced_evidence_and_recover()
        .expect("public RDS consumer projection scenario");
}
