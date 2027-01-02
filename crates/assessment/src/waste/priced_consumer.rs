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
        AmountBasis::Absent
        | AmountBasis::KnownZero
        | AmountBasis::Incremental { .. }
        | AmountBasis::Uncertain { .. } => None,
    }
}

pub(super) fn same_finding(candidate: &FindingView<'_>, requested: &FindingView<'_>) -> bool {
    candidate.stable_id() == requested.stable_id()
        && candidate.finding() == requested.finding()
        && candidate.resource() == requested.resource()
        && candidate.rank() == requested.rank()
}

pub(super) fn is_current_finding(view: &AssessmentView<'_>, requested: &FindingView<'_>) -> bool {
    view.findings()
        .any(|candidate| same_finding(&candidate, requested))
}

pub(crate) fn current_finding_ordinal(
    view: &AssessmentView<'_>,
    requested: FindingView<'_>,
) -> Option<u32> {
    let ordinal = view
        .findings()
        .position(|candidate| same_finding(&candidate, &requested))?;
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
        .is_some_and(|(item_observed, item_effective)| item_effective <= item_observed.date())
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum AmountError {
    Invalid,
    Allocation,
}

fn positive_amount(
    amount: i128,
    precision: u32,
    write: fn(&mut String, i128, super::decimal::Style) -> std::fmt::Result,
) -> Result<String, AmountError> {
    let digits = amount.checked_ilog10().ok_or(AmountError::Invalid)?;
    let capacity = usize::try_from(digits.max(precision))
        .ok()
        .and_then(|item_digits| item_digits.checked_add(2))
        .filter(|length| *length <= MAX_SAVINGS_AMOUNT_BYTES)
        .ok_or(AmountError::Invalid)?;
    let mut text = String::new();
    text.try_reserve_exact(capacity)
        .map_err(|_| AmountError::Allocation)?;
    write(&mut text, amount, super::decimal::Style::Fixed).map_err(|_| AmountError::Invalid)?;
    Ok(text)
}

pub(crate) fn amount_text(micros: i128) -> Option<String> {
    positive_amount(micros, 6, super::decimal::write_micros).ok()
}

pub(super) fn scaled_amount_text(amount: i128) -> Result<String, AmountError> {
    positive_amount(
        amount,
        crate::prices::p01::MONEY_SCALE,
        super::decimal::write_scaled,
    )
}

const MONTH_HOURS_SCALED: i128 = 7_300_000_000_000;

pub(super) fn monthly_amount(amount: i128, billed_hours_scaled: i128) -> Result<i128, AmountError> {
    if billed_hours_scaled <= 0 {
        return Err(AmountError::Invalid);
    }
    let numerator = amount
        .checked_mul(MONTH_HOURS_SCALED)
        .ok_or(AmountError::Invalid)?;
    if numerator.checked_rem(billed_hours_scaled) != Some(0) {
        return Err(AmountError::Invalid);
    }
    numerator
        .checked_div(billed_hours_scaled)
        .ok_or(AmountError::Invalid)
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
        matched_error @ (SavingsProjectionError::TooManyRecommendations { .. }
        | SavingsProjectionError::UnboundEvidence
        | SavingsProjectionError::Field(_)
        | SavingsProjectionError::Allocation) => EncodeError::Projection(matched_error),
    })
}

#[cfg(test)]
mod tests {
    use super::{AmountError, amount_text, scaled_amount_text};

    #[test]
    fn fixed_amounts_keep_the_precision_of_their_input_unit() {
        assert_eq!(amount_text(1).as_deref(), Some("0.000001"));
        assert_eq!(scaled_amount_text(1).as_deref(), Ok("0.0000000001"));
        assert_eq!(amount_text(1_000_000).as_deref(), Some("1.000000"));
        assert_eq!(
            scaled_amount_text(10_000_000_000).as_deref(),
            Ok("1.0000000000")
        );
        assert_eq!(
            amount_text(i128::MAX).as_deref(),
            Some("170141183460469231731687303715884.105727")
        );
        for invalid in [0, -1, i128::MIN] {
            assert_eq!(amount_text(invalid), None);
            assert_eq!(scaled_amount_text(invalid), Err(AmountError::Invalid));
        }
    }
}
