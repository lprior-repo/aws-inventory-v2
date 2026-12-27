use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Finding, ReasonCode, ResourceScope,
};
use crate::evidence::view::{AssessmentView, FindingView};
use crate::prices::p01::PriceDate;
use crate::report::csv::savings::{
    BillingPeriod, MAX_SAVINGS_AMOUNT_BYTES, SavingsProjectionError, SavingsRecommendationInput,
    encode_savings_csv,
};
use crate::report::redaction::ShareSafeReport;

pub(crate) enum EncodeError {
    Amount,
    TooLarge,
    Projection(SavingsProjectionError),
}

pub(crate) fn priced_amount_micros(finding: &Finding) -> Option<u64> {
    let envelope = finding.envelope();
    let eligible = envelope.context().eligibility() == Eligibility::Eligible;
    let known_scope = matches!(envelope.context().scope(), ResourceScope::Known(_));
    if envelope.coverage_class() != CoverageClass::Fresh
        || envelope.reason_code() != ReasonCode::None
        || !eligible
        || !known_scope
    {
        return None;
    }
    match envelope.amount_basis() {
        AmountBasis::Gross { usd_micros } => Some(usd_micros),
        _ => None,
    }
}

pub(crate) fn current_finding_ordinal(
    view: &AssessmentView<'_>,
    requested: FindingView<'_>,
) -> Option<u32> {
    let ordinal = view.findings().position(|candidate| {
        candidate.stable_id() == requested.stable_id()
            && candidate.finding() == requested.finding()
            && candidate.resource() == requested.resource()
            && candidate.rank() == requested.rank()
    })?;
    u32::try_from(ordinal).ok()
}

pub(crate) fn date_is_current_for_finding(finding: FindingView<'_>, date: PriceDate) -> bool {
    let observed = i64::try_from(finding.finding().envelope().observed_at_ms() / 1_000)
        .ok()
        .and_then(|seconds| time::OffsetDateTime::from_unix_timestamp(seconds).ok());
    let effective = time::Month::try_from(date.month()).ok().and_then(|month| {
        time::Date::from_calendar_date(i32::from(date.year()), month, date.day()).ok()
    });
    observed
        .zip(effective)
        .is_some_and(|(observed, effective)| effective <= observed.date())
}

pub(crate) fn amount_text(micros: i128) -> Option<String> {
    if micros <= 0 {
        return None;
    }
    let text = format!("{}.{:06}", micros / 1_000_000, micros % 1_000_000);
    (text.len() <= MAX_SAVINGS_AMOUNT_BYTES).then_some(text)
}

pub(crate) fn encode_monthly_usd(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    rows: &[(FindingView<'_>, Option<String>)],
) -> Result<String, EncodeError> {
    let recommendations = rows
        .iter()
        .map(|(finding, amount)| {
            SavingsRecommendationInput::new(
                *finding,
                amount.as_deref(),
                "USD",
                BillingPeriod::Monthly,
            )
        })
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| EncodeError::Amount)?;
    encode_savings_csv(view, safe_report, &recommendations).map_err(|error| match error {
        SavingsProjectionError::OutputTooLarge => EncodeError::TooLarge,
        error => EncodeError::Projection(error),
    })
}
