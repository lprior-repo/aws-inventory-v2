use super::hourly::UsageHours;
use crate::evidence::view::{AssessmentView, FindingView};
use crate::report::csv::savings::{
    MAX_SAVINGS_RECOMMENDATIONS, SavingsProjectionError as CsvProjectionError,
};
use crate::report::redaction::ShareSafeReport;
use crate::waste::priced_consumer::{
    EncodeError, amount_text, current_finding_ordinal, encode_monthly_usd,
};
use std::fmt::Debug;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum SavingsProjectionError<C: Debug + PartialEq + Eq> {
    #[error("classification cannot be projected as savings: {0:?}")]
    NotPriced(C),
    #[error("savings amount cannot be represented")]
    AmountNotRepresentable,
    #[error("finding is not bound to the current assessment")]
    NotCurrentFinding,
    #[error("finding rule does not match the selected waste check")]
    FindingRuleMismatch,
    #[error("duplicate savings binding in batch")]
    DuplicateBinding,
    #[error("batch contains a row without a priced savings result")]
    BatchRowNotPriced,
    #[error("batch exceeds the savings recommendation limit")]
    TooManyRows,
    #[error("batch exceeds the savings CSV output limit")]
    OutputTooLarge,
    #[error(transparent)]
    Projection(#[from] CsvProjectionError),
}

impl<C: Debug + PartialEq + Eq> From<EncodeError> for SavingsProjectionError<C> {
    fn from(error: EncodeError) -> Self {
        match error {
            EncodeError::Amount => Self::AmountNotRepresentable,
            EncodeError::TooLarge => Self::OutputTooLarge,
            EncodeError::Projection(projection_error) => Self::Projection(projection_error),
        }
    }
}

pub(crate) trait ProjectionPolicy {
    type Check: Copy + PartialEq;
    type Classification: Debug + PartialEq + Eq;
    type Evidence: Copy;
    type Rate: Copy;

    fn finding_rule_id(check: Self::Check) -> &'static [u8];
    fn pre_classify(
        _check: Self::Check,
        _finding: FindingView<'_>,
        _evidence: Self::Evidence,
    ) -> Result<(), SavingsProjectionError<Self::Classification>> {
        Ok(())
    }
    fn classify(
        check: Self::Check,
        evidence: Self::Evidence,
        rate: Self::Rate,
        threshold: i128,
    ) -> Self::Classification;
    fn priced_monthly_savings(
        check: Self::Check,
        classification: Self::Classification,
        finding: FindingView<'_>,
        evidence: Self::Evidence,
    ) -> Result<i128, SavingsProjectionError<Self::Classification>>;
    fn required_quantity_hours(
        check: Self::Check,
        evidence: Self::Evidence,
    ) -> Result<Option<i128>, SavingsProjectionError<Self::Classification>>;
    fn is_bound_to(
        rate: Self::Rate,
        check: Self::Check,
        finding: FindingView<'_>,
        required_quantity_hours: Option<i128>,
        instance_type_digest: Option<[u8; 32]>,
    ) -> bool;
    fn instance_type_digest(evidence: Self::Evidence) -> Option<[u8; 32]>;
    fn missing_rate_binding() -> Self::Classification;
}

macro_rules! ec2_projection_methods {
    () => {
        type Check = super::CheckId;
        type Classification = super::Classification;
        type Evidence = super::WorkloadEvidence;
        type Rate = super::OnDemandRate;

        fn finding_rule_id(check: Self::Check) -> &'static [u8] {
            check.finding_rule_id()
        }

        fn classify(
            check: Self::Check,
            evidence: Self::Evidence,
            rate: Self::Rate,
            threshold: i128,
        ) -> Self::Classification {
            super::classify(check, evidence, rate, threshold)
        }

        fn is_bound_to(
            rate: Self::Rate,
            check: Self::Check,
            finding: $crate::evidence::view::FindingView<'_>,
            required_quantity_hours: Option<i128>,
            instance_type_digest: Option<[u8; 32]>,
        ) -> bool {
            rate.is_bound_to(
                check,
                finding,
                required_quantity_hours,
                instance_type_digest,
            )
        }

        fn instance_type_digest(evidence: Self::Evidence) -> Option<[u8; 32]> {
            evidence.instance_type_digest
        }

        fn missing_rate_binding() -> Self::Classification {
            super::Classification::NotAssessed(super::NotAssessedReason::MissingRateBinding)
        }
    };
}

pub(crate) use ec2_projection_methods;

macro_rules! ec2_projection_api {
    () => {
        pub type SavingsProjectionError =
            $crate::waste::wec_wml_shared::SavingsProjectionError<super::Classification>;

        struct Policy;

        pub fn project_savings_batch(
            view: &$crate::evidence::view::AssessmentView<'_>,
            safe_report: &$crate::report::redaction::ShareSafeReport<'_>,
            rows: &[(
                super::CheckId,
                $crate::evidence::view::FindingView<'_>,
                super::WorkloadEvidence,
                super::OnDemandRate,
                i128,
            )],
        ) -> Result<String, SavingsProjectionError> {
            $crate::waste::wec_wml_shared::project_savings_batch::<Policy>(view, safe_report, rows)
        }

        pub fn project_savings_row(
            check: super::CheckId,
            view: &$crate::evidence::view::AssessmentView<'_>,
            safe_report: &$crate::report::redaction::ShareSafeReport<'_>,
            finding: $crate::evidence::view::FindingView<'_>,
            evidence: super::WorkloadEvidence,
            rate: super::OnDemandRate,
            threshold: i128,
        ) -> Result<String, SavingsProjectionError> {
            $crate::waste::wec_wml_shared::project_savings_row::<Policy>(
                check,
                view,
                safe_report,
                finding,
                evidence,
                rate,
                threshold,
            )
        }
    };
}

pub(crate) use ec2_projection_api;

fn priced_amount<P: ProjectionPolicy>(
    check: P::Check,
    report_local_id: u32,
    safe_report: &ShareSafeReport<'_>,
    finding: FindingView<'_>,
    evidence: P::Evidence,
    rate: P::Rate,
    threshold: i128,
) -> Result<String, SavingsProjectionError<P::Classification>> {
    if finding.finding().rule_id() != P::finding_rule_id(check) {
        return Err(SavingsProjectionError::FindingRuleMismatch);
    }
    P::pre_classify(check, finding, evidence)?;
    let classification = P::classify(check, evidence, rate, threshold);
    let monthly_savings = P::priced_monthly_savings(check, classification, finding, evidence)?;
    let required_quantity_hours = P::required_quantity_hours(check, evidence)?;
    if !P::is_bound_to(
        rate,
        check,
        finding,
        required_quantity_hours,
        P::instance_type_digest(evidence),
    ) {
        return Err(SavingsProjectionError::NotPriced(P::missing_rate_binding()));
    }
    if finding.resource().kind.as_str() != super::EC2_INSTANCE
        || !safe_report.finding_matches(
            report_local_id,
            finding.finding(),
            finding.resource(),
            finding.rank(),
        )
    {
        return Err(SavingsProjectionError::NotCurrentFinding);
    }
    amount_text(monthly_savings).ok_or(SavingsProjectionError::AmountNotRepresentable)
}

type ProjectionRow<'a, P> = (
    <P as ProjectionPolicy>::Check,
    FindingView<'a>,
    <P as ProjectionPolicy>::Evidence,
    <P as ProjectionPolicy>::Rate,
    i128,
);

pub(crate) fn project_savings_batch<P: ProjectionPolicy>(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    rows: &[ProjectionRow<'_, P>],
) -> Result<String, SavingsProjectionError<P::Classification>> {
    if rows.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(SavingsProjectionError::TooManyRows);
    }
    let mut seen: Vec<(P::Check, [u8; 32])> =
        crate::try_vec_exact(rows.len(), SavingsProjectionError::AmountNotRepresentable)?;
    let mut priced =
        crate::try_vec_exact(rows.len(), SavingsProjectionError::AmountNotRepresentable)?;
    for &(check, finding, evidence, rate, threshold) in rows {
        let ordinal = current_finding_ordinal(view, finding)
            .ok_or(SavingsProjectionError::NotCurrentFinding)?;
        let binding = (check, *finding.resource().digest().as_bytes());
        if seen.contains(&binding) {
            return Err(SavingsProjectionError::DuplicateBinding);
        }
        let amount = priced_amount::<P>(
            check,
            ordinal,
            safe_report,
            finding,
            evidence,
            rate,
            threshold,
        )
        .map_err(|_| SavingsProjectionError::BatchRowNotPriced)?;
        priced.push((finding, Some(amount)));
        seen.push(binding);
    }
    encode_monthly_usd(view, safe_report, &priced).map_err(|error| match error {
        EncodeError::TooLarge => SavingsProjectionError::OutputTooLarge,
        EncodeError::Amount | EncodeError::Projection(_) => {
            SavingsProjectionError::BatchRowNotPriced
        }
    })
}

pub(crate) fn project_savings_row<P: ProjectionPolicy>(
    check: P::Check,
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    finding: FindingView<'_>,
    evidence: P::Evidence,
    rate: P::Rate,
    threshold: i128,
) -> Result<String, SavingsProjectionError<P::Classification>> {
    let ordinal =
        current_finding_ordinal(view, finding).ok_or(SavingsProjectionError::NotCurrentFinding)?;
    let amount = priced_amount::<P>(
        check,
        ordinal,
        safe_report,
        finding,
        evidence,
        rate,
        threshold,
    )?;
    Ok(encode_monthly_usd(
        view,
        safe_report,
        &[(finding, Some(amount))],
    )?)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RateBinding {
    resource_digest: [u8; 32],
    stable_id: [u8; 32],
    evidence_reference: [u8; 32],
    period: u64,
    region_digest: [u8; 32],
    sku_digest: [u8; 32],
    effective_date: crate::prices::p01::PriceDate,
    currency: crate::prices::p01::Currency,
    source_region_digest: [u8; 32],
    source_partition: inventory_fleet_core::Partition,
    source_date: crate::prices::p01::PriceDate,
    source_sha256: [u8; 32],
    quantity_scaled: i128,
    instance_type_digest: [u8; 32],
    pub(super) usd_scaled_per_hour: i128,
}

impl RateBinding {
    pub(super) fn from_ec2_quote(
        price: crate::prices::p04::Ec2Price<'_>,
        finding: crate::evidence::view::FindingView<'_>,
        instance_type: &str,
        usage_hours: i128,
    ) -> Result<Self, crate::prices::p04::Ec2PriceError> {
        use crate::prices::p01::{Currency, Unit};
        let quantity_scaled = UsageHours::new(usage_hours)
            .and_then(UsageHours::scaled)
            .ok_or(crate::prices::p04::Ec2PriceError::Unpriced)?;
        let Some(resolved_rate) = price.rate().as_rate() else {
            return Err(crate::prices::p04::Ec2PriceError::Unpriced);
        };
        if finding.resource().kind.as_str() != super::EC2_INSTANCE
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
            || !super::priced_consumer::date_is_current_for_finding(finding, price.rate_date())
            || !super::priced_consumer::date_is_current_for_finding(
                finding,
                price.source().source_date(),
            )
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
        Ok(Self {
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
            usd_scaled_per_hour: hourly_scaled,
        })
    }

    pub(super) fn is_bound_to(
        &self,
        rule_id: &[u8],
        hourly: Option<i128>,
        finding: crate::evidence::view::FindingView<'_>,
        required_quantity_hours: Option<i128>,
        instance_type_digest: Option<[u8; 32]>,
    ) -> bool {
        self.resource_digest == *finding.resource().digest().as_bytes()
            && finding.finding().subject_key() == finding.resource().id.as_str().as_bytes()
            && self.stable_id == *finding.stable_id().as_bytes()
            && self.evidence_reference
                == *finding
                    .finding()
                    .selected_provenance()
                    .evidence_reference()
                    .as_bytes()
            && self.period == finding.finding().period()
            && self.region_digest
                == *blake3::hash(finding.resource().region.as_str().as_bytes()).as_bytes()
            && self.source_region_digest == self.region_digest
            && self
                .source_partition
                .accepts_region(finding.resource().region.as_str())
            && self.effective_date <= self.source_date
            && super::priced_consumer::date_is_current_for_finding(finding, self.source_date)
            && super::priced_consumer::date_is_current_for_finding(finding, self.effective_date)
            && self.sku_digest != [0; 32]
            && self.effective_date.year() >= 1970
            && self.source_sha256 != [0; 32]
            && self.instance_type_digest != [0; 32]
            && Some(self.usd_scaled_per_hour) == hourly
            && self.currency == crate::prices::p01::Currency::USD
            && finding.finding().rule_id() == rule_id
            && instance_type_digest == Some(self.instance_type_digest)
            && required_quantity_hours
                .and_then(UsageHours::new)
                .and_then(UsageHours::scaled)
                == Some(self.quantity_scaled)
    }
}

macro_rules! impl_ec2_rate_binding {
    () => {
        impl OnDemandRate {
            pub fn from_ec2_quote(
                price: crate::prices::p04::Ec2Price<'_>,
                finding: crate::evidence::view::FindingView<'_>,
                instance_type: &str,
                usage_hours: i128,
            ) -> Result<Self, crate::prices::p04::Ec2PriceError> {
                let binding =
                    RateBinding::from_ec2_quote(price, finding, instance_type, usage_hours)?;
                Ok(Self {
                    usd_scaled_per_hour: Some(binding.usd_scaled_per_hour),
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
                self.binding.as_ref().is_some_and(|binding| {
                    binding.is_bound_to(
                        check.finding_rule_id(),
                        self.usd_scaled_per_hour,
                        finding,
                        required_quantity_hours,
                        instance_type_digest,
                    )
                })
            }
        }
    };
}

pub(crate) use impl_ec2_rate_binding;
