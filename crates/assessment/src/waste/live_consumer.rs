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

pub(super) fn unique_current_finding<'data>(
    view: &AssessmentView<'data>,
    source: &[u8],
    matches: impl Fn(&SectionView<'data>, &FindingView<'data>) -> bool,
) -> Option<FindingView<'data>> {
    let mut candidates = view.sections().iter().flat_map(|section| {
        let matches = &matches;
        section.findings().iter().copied().filter(move |finding| {
            matches(section, finding)
                && source_link_matches(section, finding, source)
                && !is_historical(view, finding)
        })
    });
    let finding = candidates.next()?;
    candidates.next().is_none().then_some(finding)
}

pub(super) fn verified_result<'a, 'data, T>(
    view: &AssessmentView<'data>,
    finding: FindingView<'data>,
    items: &'a [T],
    matching_source: impl Fn(&T) -> Option<&[u8]>,
    resolve: impl FnOnce(&AssessmentView<'data>, &T) -> Option<FindingView<'data>>,
) -> Result<Option<(&'a T, FindingView<'data>)>, SavingsInputError> {
    let Some(section) = view
        .sections()
        .iter()
        .find(|s| s.findings().contains(&finding))
    else {
        return Ok(None);
    };
    if is_historical(view, &finding)
        || !source_link_matches(section, &finding, finding.finding().evidence_source())
    {
        return Ok(None);
    }
    let mut results = items.iter().filter(|item| {
        matching_source(item).is_some_and(|source| source_link_matches(section, &finding, source))
    });
    let result = results.next().ok_or(SavingsInputError::InvalidAmount)?;
    if results.next().is_some() {
        return Err(SavingsInputError::InvalidAmount);
    }
    let expected = resolve(view, result).ok_or(SavingsInputError::InvalidAmount)?;
    if finding != expected {
        return Err(SavingsInputError::InvalidAmount);
    }
    Ok(Some((result, expected)))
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
