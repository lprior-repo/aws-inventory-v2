//! wml04 — ML GPU inference headroom and idle async endpoint hygiene.
//! The pure decision core lives in `wml04/decision.rs` and is used unchanged
//! by the native consumer and the Verus root proof. No billing claim is made
//! from a hygiene flag alone: pricing joins only on a proven rate binding for
//! the deployed finding and its evidenced quantity.

mod decision;

#[cfg(not(inventory_verus))]
use decision::RateBinding;
pub use decision::{
    CheckId, Classification, NotAssessedReason, OnDemandRate, POLICY_TABLE, PolicyDescriptor,
    WorkloadEvidence, WorkloadKind, classify, threshold_classification,
};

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
impl OnDemandRate {
    /// Bind a resolved on-demand quote to the exact deployed finding and its
    /// observed quantity. Pricing metadata comes from the validated price
    /// index; no caller-supplied region, SKU, date, source, currency or
    /// amount is trusted. Join pricing only on proven quantities.
    pub fn from_ec2_quote(
        price: crate::prices::p04::Ec2Price<'_>,
        finding: crate::evidence::view::FindingView<'_>,
        instance_type: &str,
        usage_hours: i128,
    ) -> Result<Self, crate::prices::p04::Ec2PriceError> {
        use crate::prices::p01::{Currency, Unit};
        let quantity_scaled = usage_hours
            .checked_mul(10_000_000_000)
            .ok_or(crate::prices::p04::Ec2PriceError::Unpriced)?;
        let Some(resolved_rate) = price.rate().as_rate() else {
            return Err(crate::prices::p04::Ec2PriceError::Unpriced);
        };
        if usage_hours < 0
            || finding.resource().kind.as_str() != "AWS::EC2::Instance"
            || finding.finding().subject_key() != finding.resource().id.as_str().as_bytes()
            || finding.finding().rule_id().is_empty()
            || !price
                .source()
                .partition()
                .accepts_region(finding.resource().region.as_str())
            || price
                .offer()
                .dimensions()
                .iter()
                .filter(|(name, _)| name == "instanceType")
                .count()
                != 1
            || price.source().region() != &finding.resource().region
            || resolved_rate.amount().currency() != Currency::USD
            || resolved_rate.unit() != Unit::Hours
            || price.hours().amount().scaled_units() != quantity_scaled
            || price.rate_date() > price.source().source_date()
            || !date_is_current_for_finding(finding, price.rate_date())
            || !date_is_current_for_finding(finding, price.source().source_date())
        {
            return Err(crate::prices::p04::Ec2PriceError::Unpriced);
        }
        let offer_type = price
            .offer()
            .dimensions()
            .iter()
            .find(|(name, _)| name == "instanceType")
            .map(|(_, value)| value.as_str());
        if offer_type != Some(instance_type) || instance_type.is_empty() {
            return Err(crate::prices::p04::Ec2PriceError::Unpriced);
        }
        let hourly_scaled = resolved_rate.amount().scaled_units();
        let expected_amount = hourly_scaled
            .checked_mul(usage_hours)
            .ok_or(crate::prices::p04::Ec2PriceError::Unpriced)?;
        if hourly_scaled < 0 || price.amount().scaled_units() != expected_amount {
            return Err(crate::prices::p04::Ec2PriceError::Unpriced);
        }
        // 10-place currency units to 6-place USD micros: exact conversion only.
        let hourly_usd_micros = hourly_scaled / 10_000;
        let remainder = hourly_scaled % 10_000;
        if remainder != 0 {
            return Err(crate::prices::p04::Ec2PriceError::Unpriced);
        }
        let binding = RateBinding {
            resource_digest: *finding.resource().digest().as_bytes(),
            stable_id: *finding.stable_id().as_bytes(),
            evidence_reference: *finding
                .finding()
                .selected_provenance()
                .evidence_reference()
                .as_bytes(),
            period: finding.finding().period(),
            region_digest: *blake3::hash(finding.resource().region.as_str().as_bytes()).as_bytes(),
            sku_digest: *blake3::hash(price.offer().sku().as_bytes()).as_bytes(),
            effective_date: price.rate_date(),
            currency: resolved_rate.amount().currency(),
            source_region_digest: *blake3::hash(price.source().region().as_str().as_bytes())
                .as_bytes(),
            source_partition: price.source().partition(),
            source_date: price.source().source_date(),
            source_sha256: *price.source().source_sha256(),
            quantity_scaled: price.hours().amount().scaled_units(),
            instance_type_digest: *blake3::hash(instance_type.as_bytes()).as_bytes(),
            usd_micros_per_hour: hourly_usd_micros,
        };
        Ok(Self {
            usd_micros_per_hour: Some(hourly_usd_micros),
            binding: Some(binding),
        })
    }

    pub(crate) fn is_bound_to(
        &self,
        check: CheckId,
        finding: crate::evidence::view::FindingView<'_>,
        required_quantity_hours: Option<i128>,
        instance_type_digest: Option<[u8; 32]>,
    ) -> bool {
        let Some(binding) = self.binding.as_ref() else {
            return false;
        };
        binding.resource_digest == *finding.resource().digest().as_bytes()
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
            && binding.sku_digest != [0; 32]
            && binding.effective_date.year() >= 1970
            && binding.source_sha256 != [0; 32]
            && binding.instance_type_digest != [0; 32]
            && binding.usd_micros_per_hour == self.usd_micros_per_hour.unwrap_or(-1)
            && binding.currency == crate::prices::p01::Currency::USD
            && finding.finding().rule_id() == check.finding_rule_id()
            && instance_type_digest == Some(binding.instance_type_digest)
            && required_quantity_hours.is_some_and(|hours| {
                hours >= 0 && hours.checked_mul(10_000_000_000) == Some(binding.quantity_scaled)
            })
    }
}

#[cfg(test)]
mod tests;

pub mod consumer;

#[cfg(test)]
mod consumer_tests;
