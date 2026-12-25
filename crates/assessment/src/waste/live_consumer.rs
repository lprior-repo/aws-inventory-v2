use crate::evidence::view::{AssessmentView, FindingView, SectionView};
use crate::report::csv::savings::SavingsInputError;

pub(crate) fn hash_option_i128(hasher: &mut blake3::Hasher, value: Option<i128>) {
    match value {
        Some(value) => {
            hasher.update(&[1]);
            hasher.update(&value.to_le_bytes());
        }
        None => {
            hasher.update(&[0]);
        }
    }
}

pub(crate) fn source_link_matches(
    section: &SectionView<'_>,
    finding: &FindingView<'_>,
    source: &[u8],
) -> bool {
    section
        .source_links()
        .iter()
        .any(|link| link.resource() == finding.resource() && link.evidence_source() == source)
}

pub(crate) fn is_historical(view: &AssessmentView<'_>, finding: &FindingView<'_>) -> bool {
    view.historical_sections()
        .iter()
        .flat_map(|section| section.findings())
        .any(|historical| historical.finding() == finding.finding())
}

pub(crate) fn format_priced_amount(micros: i128) -> String {
    let whole = micros / 1_000_000;
    let fraction = micros % 1_000_000;
    if fraction == 0 {
        format!("{whole}.00")
    } else {
        format!("{whole}.{fraction:06}")
    }
}

pub(crate) fn priced_amount_text(micros: i128) -> Result<String, SavingsInputError> {
    if micros <= 0 {
        return Err(SavingsInputError::InvalidAmount);
    }
    Ok(format_priced_amount(micros))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavingsOutcome<Reason> {
    Priced { monthly_savings_micros: i128 },
    NotPriced { reason: Reason },
    NotEligible,
    BelowThreshold,
}

impl<Reason> SavingsOutcome<Reason> {
    pub(crate) fn amount_text(&self) -> Result<Option<String>, SavingsInputError> {
        match self {
            Self::Priced {
                monthly_savings_micros,
            } => priced_amount_text(*monthly_savings_micros).map(Some),
            Self::NotPriced { .. } | Self::NotEligible | Self::BelowThreshold => Ok(None),
        }
    }
}
