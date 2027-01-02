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

pub(crate) struct RateRequirements {
    quantity_hours: Option<i128>,
    instance_type_digest: Option<[u8; 32]>,
}

pub(crate) struct ProjectionInput<'a, P: ProjectionPolicy> {
    pub(crate) check: P::Check,
    pub(crate) finding: FindingView<'a>,
    pub(crate) evidence: P::Evidence,
    pub(crate) rate: P::Rate,
    pub(crate) threshold: i128,
}

impl<'a, P: ProjectionPolicy> From<&ProjectionRow<'a, P>> for ProjectionInput<'a, P> {
    fn from(row: &ProjectionRow<'a, P>) -> Self {
        let (check, finding, evidence, rate, threshold) = *row;
        Self {
            check,
            finding,
            evidence,
            rate,
            threshold,
        }
    }
}

pub(crate) trait ProjectionPolicy: Sized {
    type Check: Copy + PartialEq;
    type Classification: Debug + PartialEq + Eq;
    type Evidence: Copy;
    type Rate: Copy;

    fn finding_rule_id(check: Self::Check) -> &'static [u8];
    fn pre_classify(
        _input: &ProjectionInput<'_, Self>,
    ) -> Result<(), SavingsProjectionError<Self::Classification>> {
        Ok(())
    }
    fn classify(input: &ProjectionInput<'_, Self>) -> Self::Classification;
    fn priced_monthly_savings(
        input: &ProjectionInput<'_, Self>,
        classification: Self::Classification,
    ) -> Result<i128, SavingsProjectionError<Self::Classification>>;
    fn required_quantity_hours(
        input: &ProjectionInput<'_, Self>,
    ) -> Result<Option<i128>, SavingsProjectionError<Self::Classification>>;
    fn is_bound_to(input: &ProjectionInput<'_, Self>, requirements: &RateRequirements) -> bool;
    fn instance_type_digest(evidence: &Self::Evidence) -> Option<[u8; 32]>;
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
            input: &$crate::waste::wec_wml_shared::ProjectionInput<'_, Self>,
        ) -> Self::Classification {
            super::classify(input.check, input.evidence, input.rate, input.threshold)
        }

        fn is_bound_to(
            input: &$crate::waste::wec_wml_shared::ProjectionInput<'_, Self>,
            requirements: &$crate::waste::wec_wml_shared::RateRequirements,
        ) -> bool {
            input
                .rate
                .is_bound_to(input.check, &input.finding, requirements)
        }

        fn instance_type_digest(evidence: &Self::Evidence) -> Option<[u8; 32]> {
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
            view: &$crate::evidence::view::AssessmentView<'_>,
            safe_report: &$crate::report::redaction::ShareSafeReport<'_>,
            row: &(
                super::CheckId,
                $crate::evidence::view::FindingView<'_>,
                super::WorkloadEvidence,
                super::OnDemandRate,
                i128,
            ),
        ) -> Result<String, SavingsProjectionError> {
            $crate::waste::wec_wml_shared::project_savings_row::<Policy>(view, safe_report, row)
        }
    };
}

pub(crate) use ec2_projection_api;

fn priced_amount<P: ProjectionPolicy>(
    report_local_id: u32,
    safe_report: &ShareSafeReport<'_>,
    row: &ProjectionRow<'_, P>,
) -> Result<String, SavingsProjectionError<P::Classification>> {
    let input = ProjectionInput::from(row);
    if input.finding.finding().rule_id() != P::finding_rule_id(input.check) {
        return Err(SavingsProjectionError::FindingRuleMismatch);
    }
    P::pre_classify(&input)?;
    let classification = P::classify(&input);
    let monthly_savings = P::priced_monthly_savings(&input, classification)?;
    let requirements = RateRequirements {
        quantity_hours: P::required_quantity_hours(&input)?,
        instance_type_digest: P::instance_type_digest(&input.evidence),
    };
    if !P::is_bound_to(&input, &requirements) {
        return Err(SavingsProjectionError::NotPriced(P::missing_rate_binding()));
    }
    if input.finding.resource().kind.as_str() != super::EC2_INSTANCE
        || !safe_report.finding_matches(
            report_local_id,
            input.finding.finding(),
            input.finding.resource(),
            input.finding.rank(),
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
    for row in rows {
        let (check, finding, ..) = *row;
        let ordinal = current_finding_ordinal(view, finding)
            .ok_or(SavingsProjectionError::NotCurrentFinding)?;
        let binding = (check, *finding.resource().digest().as_bytes());
        if seen.contains(&binding) {
            return Err(SavingsProjectionError::DuplicateBinding);
        }
        let amount = priced_amount::<P>(ordinal, safe_report, row)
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
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    row: &ProjectionRow<'_, P>,
) -> Result<String, SavingsProjectionError<P::Classification>> {
    let finding = row.1;
    let ordinal =
        current_finding_ordinal(view, finding).ok_or(SavingsProjectionError::NotCurrentFinding)?;
    let amount = priced_amount::<P>(ordinal, safe_report, row)?;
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
    fn matches_subject(
        price: &crate::prices::p04::Ec2Price<'_>,
        finding: &FindingView<'_>,
    ) -> bool {
        finding.resource().kind.as_str() == super::EC2_INSTANCE
            && finding.finding().subject_key() == finding.resource().id.as_str().as_bytes()
            && !finding.finding().rule_id().is_empty()
            && price
                .source()
                .partition()
                .accepts_region(finding.resource().region.as_str())
            && price.source().region() == &finding.resource().region
    }

    fn matches_instance_type(
        price: &crate::prices::p04::Ec2Price<'_>,
        instance_type: &str,
    ) -> bool {
        let offer = price.offer();
        let mut types = offer
            .dimensions()
            .iter()
            .filter(|(name, _)| name == "instanceType")
            .map(|(_, value)| value.as_str());
        !instance_type.is_empty() && types.next() == Some(instance_type) && types.next().is_none()
    }

    pub(super) fn from_ec2_quote(
        price: &crate::prices::p04::Ec2Price<'_>,
        finding: &crate::evidence::view::FindingView<'_>,
        instance_type: &str,
        usage_hours: i128,
    ) -> Result<Self, crate::prices::p04::Ec2PriceError> {
        let validated = Self::validated_quote(price, finding, instance_type, usage_hours)?;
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
            currency: validated.currency,
            source_region_digest: *blake3::hash(price.source().region().as_str().as_bytes())
                .as_bytes(),
            source_partition: price.source().partition(),
            source_date: price.source().source_date(),
            source_sha256: *price.source().source_sha256(),
            quantity_scaled: validated.quantity_scaled,
            instance_type_digest: *blake3::hash(instance_type.as_bytes()).as_bytes(),
            usd_scaled_per_hour: validated.hourly_scaled,
        })
    }

    fn validated_quote(
        price: &crate::prices::p04::Ec2Price<'_>,
        finding: &FindingView<'_>,
        instance_type: &str,
        usage_hours: i128,
    ) -> Result<ValidatedQuote, crate::prices::p04::Ec2PriceError> {
        use crate::prices::p01::{Currency, Unit};
        let quantity_scaled = UsageHours::new(usage_hours)
            .and_then(UsageHours::scaled)
            .ok_or(crate::prices::p04::Ec2PriceError::Unpriced)?;
        let Some(resolved_rate) = price.rate().as_rate() else {
            return Err(crate::prices::p04::Ec2PriceError::Unpriced);
        };
        if !Self::matches_subject(price, finding)
            || !Self::matches_instance_type(price, instance_type)
            || resolved_rate.amount().currency() != Currency::USD
            || resolved_rate.unit() != Unit::Hours
            || price.hours().amount().scaled_units() != quantity_scaled
            || price.rate_date() > price.source().source_date()
            || !super::priced_consumer::date_is_current_for_finding(*finding, price.rate_date())
            || !super::priced_consumer::date_is_current_for_finding(
                *finding,
                price.source().source_date(),
            )
        {
            return Err(crate::prices::p04::Ec2PriceError::Unpriced);
        }
        let hourly_scaled = resolved_rate.amount().scaled_units();
        let expected_amount = hourly_scaled
            .checked_mul(usage_hours)
            .ok_or(crate::prices::p04::Ec2PriceError::Unpriced)?;
        if hourly_scaled < 0 || price.amount().scaled_units() != expected_amount {
            return Err(crate::prices::p04::Ec2PriceError::Unpriced);
        }
        Ok(ValidatedQuote {
            currency: resolved_rate.amount().currency(),
            quantity_scaled,
            hourly_scaled,
        })
    }

    pub(super) fn is_bound_to(
        &self,
        rule_id: &[u8],
        hourly: Option<&i128>,
        finding: &crate::evidence::view::FindingView<'_>,
        requirements: &RateRequirements,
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
            && super::priced_consumer::date_is_current_for_finding(*finding, self.source_date)
            && super::priced_consumer::date_is_current_for_finding(*finding, self.effective_date)
            && self.sku_digest != [0; 32]
            && self.effective_date.year() >= 1970
            && self.source_sha256 != [0; 32]
            && self.instance_type_digest != [0; 32]
            && Some(&self.usd_scaled_per_hour) == hourly
            && self.currency == crate::prices::p01::Currency::USD
            && finding.finding().rule_id() == rule_id
            && requirements.instance_type_digest == Some(self.instance_type_digest)
            && requirements
                .quantity_hours
                .and_then(UsageHours::new)
                .and_then(UsageHours::scaled)
                == Some(self.quantity_scaled)
    }
}

#[derive(Clone, Copy)]
struct ValidatedQuote {
    currency: crate::prices::p01::Currency,
    quantity_scaled: i128,
    hourly_scaled: i128,
}

macro_rules! impl_ec2_rate_binding {
    () => {
        impl OnDemandRate {
            pub fn from_ec2_quote(
                price: &crate::prices::p04::Ec2Price<'_>,
                finding: &crate::evidence::view::FindingView<'_>,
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
                finding: &$crate::evidence::view::FindingView<'_>,
                requirements: &$crate::waste::wec_wml_shared::RateRequirements,
            ) -> bool {
                self.binding.as_ref().is_some_and(|binding| {
                    binding.is_bound_to(
                        check.finding_rule_id(),
                        self.usd_scaled_per_hour.as_ref(),
                        finding,
                        requirements,
                    )
                })
            }
        }
    };
}

pub(crate) use impl_ec2_rate_binding;
