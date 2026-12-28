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

#[derive(Debug, PartialEq, Eq)]
pub(super) enum AmountError {
    Invalid,
    Allocation,
}

struct PositiveDecimal<const PLACES: u32> {
    whole: i128,
    fraction: i128,
}

impl<const PLACES: u32> PositiveDecimal<PLACES> {
    fn from_scaled(amount: i128) -> Result<Self, AmountError> {
        if amount <= 0 {
            return Err(AmountError::Invalid);
        }
        let scale = const { 10_i128.pow(PLACES) };
        Ok(Self {
            whole: amount.checked_div(scale).ok_or(AmountError::Invalid)?,
            fraction: amount.checked_rem(scale).ok_or(AmountError::Invalid)?,
        })
    }

    fn into_text(self) -> Result<String, AmountError> {
        use std::fmt::Write;
        let Self { whole, fraction } = self;
        let width = usize::try_from(PLACES).map_err(|_| AmountError::Invalid)?;
        let capacity = usize::try_from(whole.checked_ilog10().unwrap_or(0))
            .ok()
            .and_then(|digits_before_last| digits_before_last.checked_add(2))
            .and_then(|prefix| prefix.checked_add(width))
            .filter(|length| *length <= MAX_SAVINGS_AMOUNT_BYTES)
            .ok_or(AmountError::Invalid)?;
        let mut text = String::new();
        text.try_reserve_exact(capacity)
            .map_err(|_| AmountError::Allocation)?;
        write!(text, "{whole}.{fraction:0width$}").map_err(|_| AmountError::Invalid)?;
        Ok(text)
    }
}

pub(crate) fn amount_text(micros: i128) -> Option<String> {
    PositiveDecimal::<6>::from_scaled(micros)
        .ok()?
        .into_text()
        .ok()
}

pub(super) fn scaled_amount_text(amount: i128) -> Result<String, AmountError> {
    PositiveDecimal::<{ crate::prices::p01::MONEY_SCALE }>::from_scaled(amount)?.into_text()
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
