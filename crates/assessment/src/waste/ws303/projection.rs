//! WS303-specific binding between classified evidence and public savings input.
//!
//! The generic CSV contract deliberately accepts caller-supplied decimal
//! amounts. This adapter narrows that contract for WS303: the finding's
//! `AmountBasis` must come from the same classification, known amounts must
//! equal that basis exactly, and an absent or unpublished basis cannot inject
//! an amount into the generic projection.

use crate::evidence::fact::{AmountBasis, MAX_SUBJECT_KEY_BYTES};
use crate::evidence::view::FindingView;
use crate::report::csv::savings::{BillingPeriod, SavingsInputError, SavingsRecommendationInput};

use super::{
    BucketEvidence, COLD_DAYS_THRESHOLD, CheckId, Classification, NotAssessedReason, Rates,
    SAVINGS_THRESHOLD, VERSION_GROWTH_THRESHOLD_BASIS_POINTS, classify, ws303_arithmetic,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ProjectionError {
    #[error("WS303 classified savings cannot be represented by AmountBasis")]
    AmountOutOfRange,
    #[error("WS303 finding AmountBasis does not match its classified evidence")]
    BasisMismatch,
    #[error("WS303 recommendation amount does not exactly match its AmountBasis")]
    AmountMismatch,
    #[error("WS303 savings assessments are monthly; other billing periods are unsupported")]
    UnsupportedBillingPeriod,
    #[error("WS303 assessment does not match the finding's check, identity, or period")]
    FindingMismatch,
    #[error("WS303 subject identity is invalid for assessment binding")]
    InvalidSubject,
    #[error(transparent)]
    Input(#[from] SavingsInputError),
}

/// A classification together with the only amount basis its evidence proves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assessment {
    check: CheckId,
    subject_key: [u8; MAX_SUBJECT_KEY_BYTES],
    subject_key_len: u16,
    period: u64,
    classification: Classification,
    amount_basis: AmountBasis,
}

impl Assessment {
    pub const fn classification(self) -> Classification {
        self.classification
    }

    pub const fn amount_basis(self) -> AmountBasis {
        self.amount_basis
    }

    pub const fn check(self) -> CheckId {
        self.check
    }

    pub const fn period(self) -> u64 {
        self.period
    }

    pub fn subject_key(&self) -> &[u8] {
        let (subject, _) = self.subject_key.split_at(usize::from(self.subject_key_len));
        subject
    }

    fn publishes_amount(self) -> bool {
        matches!(
            self.amount_basis,
            AmountBasis::Gross { .. } | AmountBasis::KnownZero
        )
    }
}

fn monthly_growth_signal(evidence: BucketEvidence) -> Option<i128> {
    evidence.monthly_growth_basis_points.map(|growth| {
        if growth[0] <= growth[1] && growth[0] <= growth[2] {
            growth[0]
        } else if growth[1] <= growth[2] {
            growth[1]
        } else {
            growth[2]
        }
    })
}

/// Classify real WS303 evidence and bind its amount basis.
///
/// A hygiene match without a fully evidenced, authoritative price remains an
/// unpriced Finding with an uncertain zero basis. Below-threshold, missing,
/// invalid, protected, and ineligible evidence remains explicitly unassessed
/// or absent; no such outcome implies zero cost.
pub fn assess(
    check: CheckId,
    evidence: BucketEvidence,
    rates: Rates,
    subject_key: &[u8],
    period: u64,
) -> Result<Assessment, ProjectionError> {
    if subject_key.is_empty() || subject_key.len() > MAX_SUBJECT_KEY_BYTES {
        return Err(ProjectionError::InvalidSubject);
    }
    let subject_key_len =
        u16::try_from(subject_key.len()).map_err(|_| ProjectionError::InvalidSubject)?;
    let mut bound_subject = [0; MAX_SUBJECT_KEY_BYTES];
    for (destination, source) in bound_subject.iter_mut().zip(subject_key.iter()) {
        *destination = *source;
    }
    let classification = classify(
        check,
        evidence,
        rates,
        VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
        COLD_DAYS_THRESHOLD,
        SAVINGS_THRESHOLD,
    );
    let price_signal_reached = match check {
        CheckId::S3VersionAccumulation => monthly_growth_signal(evidence).is_some_and(|growth| {
            ws303_arithmetic::strictly_above(growth, VERSION_GROWTH_THRESHOLD_BASIS_POINTS)
        }),
        CheckId::S3ColdStandardObjects => evidence
            .days_since_last_access
            .is_some_and(|days| days >= COLD_DAYS_THRESHOLD),
    };
    let amount_basis = match classification {
        Classification::Priced { monthly_savings } => AmountBasis::Gross {
            usd_micros: u64::try_from(monthly_savings)
                .map_err(|_| ProjectionError::AmountOutOfRange)?,
        },
        Classification::NotAssessed(NotAssessedReason::MissingRate) if price_signal_reached => {
            AmountBasis::Uncertain { usd_micros: 0 }
        }
        Classification::BelowThreshold { .. }
        | Classification::NotAssessed(_)
        | Classification::NotEligible => AmountBasis::Absent,
    };
    Ok(Assessment {
        check,
        subject_key: bound_subject,
        subject_key_len,
        period,
        classification,
        amount_basis,
    })
}

/// Bind a WS303 finding and decimal-USD recommendation before the unchanged
/// generic savings CSV contract consumes them.
pub fn project_recommendation<'a>(
    finding: FindingView<'a>,
    assessment: Assessment,
    amount: Option<&'a str>,
    currency: &'a str,
    billing_period: BillingPeriod,
) -> Result<SavingsRecommendationInput<'a>, ProjectionError> {
    if billing_period != BillingPeriod::Monthly {
        return Err(ProjectionError::UnsupportedBillingPeriod);
    }
    if finding.resource().kind.as_str() != "AWS::S3::Bucket" {
        return Err(ProjectionError::FindingMismatch);
    }
    // Validate the original public input even when policy suppresses its amount.
    let input = SavingsRecommendationInput::new(finding, amount, currency, billing_period)?;
    let fact = finding.finding();
    if fact.rule_id() != assessment.check.as_str().as_bytes()
        || fact.subject_key() != assessment.subject_key()
        || fact.period() != assessment.period
    {
        return Err(ProjectionError::FindingMismatch);
    }
    if finding.amount_basis() != assessment.amount_basis() {
        return Err(ProjectionError::BasisMismatch);
    }
    let projected = match (assessment.publishes_amount(), amount) {
        (false, _) | (true, None) => None,
        (true, Some(text)) => {
            let expected = match assessment.amount_basis() {
                AmountBasis::Gross { usd_micros } => usd_micros,
                AmountBasis::KnownZero => 0,
                AmountBasis::Absent
                | AmountBasis::Incremental { .. }
                | AmountBasis::Uncertain { .. } => {
                    return Err(ProjectionError::BasisMismatch);
                }
            };
            if decimal_usd_micros(text)? != expected {
                return Err(ProjectionError::AmountMismatch);
            }
            Some(text)
        }
    };
    if projected == amount {
        Ok(input)
    } else {
        Ok(SavingsRecommendationInput::new(
            finding,
            projected,
            currency,
            billing_period,
        )?)
    }
}

/// Parse an already validated generic decimal without floating point and
/// return its exact USD-micros value. Fractions beyond six places must be zero.
fn decimal_usd_micros(text: &str) -> Result<u64, ProjectionError> {
    let bytes = text.as_bytes();
    let decimal = bytes.iter().position(|byte| *byte == b'.');
    let whole_end = decimal.unwrap_or(bytes.len());
    let mut micros = 0u64;
    for byte in bytes.iter().take(whole_end) {
        let digit = byte
            .checked_sub(b'0')
            .ok_or(ProjectionError::AmountMismatch)?;
        micros = micros
            .checked_mul(10)
            .and_then(|value| value.checked_add(u64::from(digit)))
            .ok_or(ProjectionError::AmountMismatch)?;
    }
    micros = micros
        .checked_mul(1_000_000)
        .ok_or(ProjectionError::AmountMismatch)?;
    if let Some(decimal) = decimal {
        let fraction_start = decimal
            .checked_add(1)
            .ok_or(ProjectionError::AmountMismatch)?;
        let fraction = bytes
            .get(fraction_start..)
            .ok_or(ProjectionError::AmountMismatch)?;
        let mut scale = 100_000u64;
        for byte in fraction.iter().take(6) {
            let digit = byte
                .checked_sub(b'0')
                .ok_or(ProjectionError::AmountMismatch)?;
            let contribution = u64::from(digit)
                .checked_mul(scale)
                .ok_or(ProjectionError::AmountMismatch)?;
            micros = micros
                .checked_add(contribution)
                .ok_or(ProjectionError::AmountMismatch)?;
            scale = scale
                .checked_div(10)
                .ok_or(ProjectionError::AmountMismatch)?;
        }
        if fraction.iter().skip(6).any(|byte| *byte != b'0') {
            return Err(ProjectionError::AmountMismatch);
        }
    }
    Ok(micros)
}
