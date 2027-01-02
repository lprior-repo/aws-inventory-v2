use crate::evidence::fact::AmountBasis;
use crate::evidence::view::{AssessmentView, FindingView, SectionStatus};
use crate::prices::p01::PriceDate;
use crate::prices::p02::{PriceIndex, PriceInstant};
use crate::report::csv::savings::{BillingPeriod, SavingsInputError, SavingsRecommendationInput};

use super::checks::{CheckId, Classification, EbsRates, VolumeEvidence, classify};

const MAX_AMOUNT_TEXT_BYTES: usize = 64;

const MICRO_DIGITS: usize = 6;
const RULE_VERSION: &[u8] = b"2";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Webs06Identity<'a> {
    pub rule_id: &'a [u8],
    pub rule_version: &'a [u8],
    pub subject_key: &'a [u8],
    pub period: u64,
}

impl<'a> Webs06Identity<'a> {
    #[must_use]
    pub fn new(
        check: CheckId,
        _rule_version: &'a [u8],
        subject_key: &'a [u8],
        period: u64,
    ) -> Self {
        Self {
            rule_id: check.as_str().as_bytes(),
            rule_version: RULE_VERSION,
            subject_key,
            period,
        }
    }

    #[must_use]
    pub fn matches(&self, finding: &FindingView<'_>) -> bool {
        let inner_finding = finding.finding();
        inner_finding.rule_id() == self.rule_id
            && self.rule_version == RULE_VERSION
            && inner_finding.rule_version() == RULE_VERSION
            && inner_finding.subject_key() == self.subject_key
            && inner_finding.period() == self.period
    }
}

#[derive(Clone, Debug)]
pub struct PricingAuthority<'a> {
    pub index: PriceIndex,
    pub region: inventory_core::inventory::Region,
    pub at: PriceInstant,
    pub check: CheckId,
    pub subject_key: &'a [u8],
    pub volume: VolumeEvidence,
    pub threshold_micros: i128,
}

#[cfg_attr(not(inventory_verus), derive(thiserror::Error))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntakeError {
    #[cfg_attr(
        not(inventory_verus),
        error("no unique exact identity match in the complete section")
    )]
    IdentityNotBound,
    #[cfg_attr(
        not(inventory_verus),
        error("the recorded amount cannot be rendered by the report API")
    )]
    AmountNotRenderable,
    #[cfg_attr(not(inventory_verus), error("the requested currency is invalid"))]
    InvalidCurrency,
    #[cfg_attr(
        not(inventory_verus),
        error("the savings amount is not backed by current AWS prices")
    )]
    UnbackedSavings,
}

pub fn write_amount_text(micros: u64, out: &mut String) -> Option<()> {
    const MAX_WHOLE_DIGITS: usize = 20;
    const MAX_LEN: usize = MAX_WHOLE_DIGITS + 1 + MICRO_DIGITS;
    out.clear();
    out.try_reserve(MAX_LEN).ok()?;
    let mut digits = [0u8; MAX_LEN];
    let whole = micros / 1_000_000;
    let fraction = micros % 1_000_000;
    let mut len = 0usize;
    let mut remaining = whole;
    loop {
        let slot = digits.get_mut(len)?;
        *slot = b'0'.checked_add(u8::try_from(remaining % 10).ok()?)?;
        len = len.checked_add(1)?;
        remaining /= 10;
        if remaining == 0 {
            break;
        }
    }
    for start in 0..len / 2 {
        let end = len.checked_sub(start)?.checked_sub(1)?;
        digits.swap(start, end);
    }
    let fraction_start = len;
    *digits.get_mut(fraction_start)? = b'.';
    let mut remaining_fraction = fraction;
    let mut index = MICRO_DIGITS;
    while index > 0 {
        index = index.checked_sub(1)?;
        let position = fraction_start.checked_add(1)?.checked_add(index)?;
        let slot = digits.get_mut(position)?;
        *slot = b'0'.checked_add(u8::try_from(remaining_fraction % 10).ok()?)?;
        remaining_fraction /= 10;
    }
    let text_end = len.checked_add(1)?.checked_add(MICRO_DIGITS)?;
    let bytes = digits.get(..text_end)?;
    let text = core::str::from_utf8(bytes).ok()?;
    out.push_str(text);
    Some(())
}

#[must_use]
pub fn amount_text(micros: u64) -> Option<String> {
    let mut out = String::with_capacity(MAX_AMOUNT_TEXT_BYTES);
    write_amount_text(micros, &mut out)?;
    Some(out)
}

fn bound_finding<'view>(
    view: &'view AssessmentView<'view>,
    identity: &Webs06Identity<'_>,
    section_id: &str,
) -> Result<FindingView<'view>, IntakeError> {
    let Some(section) = view.section(section_id) else {
        return Err(IntakeError::IdentityNotBound);
    };
    let mut matches = section.findings().iter().filter(|f| identity.matches(f));
    let Some(finding) = matches.next() else {
        return Err(IntakeError::IdentityNotBound);
    };
    if matches.next().is_some() {
        return Err(IntakeError::IdentityNotBound);
    }
    if section.status() != SectionStatus::Complete
        && (section.status() != SectionStatus::Partial
            || matches!(
                finding.finding().envelope().amount_basis(),
                AmountBasis::Gross { .. } | AmountBasis::KnownZero
            ))
    {
        return Err(IntakeError::IdentityNotBound);
    }
    Ok(*finding)
}

fn volume_id_for_subject(subject_key: &[u8]) -> Option<super::checks::VolumeId> {
    let suffix = subject_key.strip_prefix(b"vol-")?;
    if suffix.is_empty() {
        return None;
    }
    let value = suffix.iter().try_fold(0i128, |value, byte| {
        let digit = match byte {
            b'0'..=b'9' => i128::from((*byte).checked_sub(b'0')?),
            b'a'..=b'f' => i128::from((*byte).checked_sub(b'a')?.checked_add(10)?),
            b'A'..=b'F' => i128::from((*byte).checked_sub(b'A')?.checked_add(10)?),
            _ => return None,
        };
        value.checked_mul(16)?.checked_add(digit)
    })?;
    Some(super::checks::VolumeId(value))
}

fn price_source_matches(authority: &PricingAuthority<'_>, finding: &FindingView<'_>) -> bool {
    let provenance = finding.finding().selected_provenance();
    if provenance.evidence_reference().as_bytes() != authority.index.source_sha256() {
        return false;
    }
    let source = provenance.source();
    let mut fields = source.splitn(6, |byte| *byte == b'/');
    fields.next() == Some(b"aws-price-index".as_slice())
        && fields.next() == Some(authority.index.publication_timestamp().as_bytes())
        && fields
            .next()
            .is_some_and(|date| price_date_matches(date, authority.index.source_date()))
        && fields.next() == Some(authority.region.as_str().as_bytes())
        && fields.next() == Some(authority.check.as_str().as_bytes())
        && fields
            .next()
            .is_some_and(|item_source| item_source.starts_with(b"cur://"))
}

fn price_date_matches(text: &[u8], date: PriceDate) -> bool {
    if text.len() != 10 || text.get(4) != Some(&b'-') || text.get(7) != Some(&b'-') {
        return false;
    }
    let parse = |bytes: &[u8]| {
        bytes.iter().try_fold(0u16, |value, byte| {
            let digit = byte.checked_sub(b'0')?;
            if digit > 9 {
                return None;
            }
            value.checked_mul(10)?.checked_add(u16::from(digit))
        })
    };
    match (text.get(0..4), text.get(5..7), text.get(8..10)) {
        (Some(year), Some(month), Some(day)) => {
            parse(year) == Some(date.year())
                && parse(month) == Some(u16::from(date.month()))
                && parse(day) == Some(u16::from(date.day()))
        }
        _ => false,
    }
}

fn expected_monthly_savings(authority: &PricingAuthority<'_>, rates: &EbsRates) -> Option<u64> {
    if authority.index.region() != &authority.region
        || authority.index.partition() != inventory_fleet_core::Partition::Aws
    {
        return None;
    }
    match classify(
        authority.check,
        authority.volume,
        *rates,
        authority.threshold_micros,
    ) {
        Classification::Priced {
            monthly_savings, ..
        } => u64::try_from(monthly_savings).ok(),
        Classification::BelowThreshold { .. }
        | Classification::NoFinding(_)
        | Classification::NotAssessed(_)
        | Classification::NotEligible => None,
    }
}
pub fn current_savings_recommendation<'view, 'identity>(
    view: &'view AssessmentView<'view>,
    identity: &Webs06Identity<'identity>,
    section_id: &str,
    currency: &'view str,
    period: BillingPeriod,
    authority: PricingAuthority<'identity>,
    amount_buffer: &'view mut String,
) -> Result<SavingsRecommendationInput<'view>, IntakeError> {
    amount_buffer.clear();
    let finding = bound_finding(view, identity, section_id)?;
    let finding_check =
        CheckId::from_rule_id(finding.finding().rule_id()).ok_or(IntakeError::UnbackedSavings)?;
    let resource = finding.resource();
    if authority.check != finding_check
        || authority.subject_key != identity.subject_key
        || volume_id_for_subject(identity.subject_key) != Some(authority.volume.volume_id)
        || resource.id.as_str().as_bytes() != identity.subject_key
        || resource.kind.as_str() != "AWS::EC2::Volume"
        || resource.region != authority.region
    {
        return Err(IntakeError::UnbackedSavings);
    }
    let rates = EbsRates::from_price_index(&authority.index, &authority.region, authority.at);
    let amount = match finding.finding().envelope().amount_basis() {
        AmountBasis::KnownZero => return Err(IntakeError::UnbackedSavings),
        AmountBasis::Absent | AmountBasis::Uncertain { .. } | AmountBasis::Incremental { .. } => {
            None
        }
        AmountBasis::Gross { usd_micros } => {
            if !matches!(
                finding
                    .finding()
                    .selected_provenance()
                    .source()
                    .split(|byte| *byte == b'/')
                    .next(),
                Some(b"aws-price-index")
            ) {
                return Err(IntakeError::UnbackedSavings);
            }
            if !rates.supports(finding_check) || !price_source_matches(&authority, &finding) {
                return Err(IntakeError::UnbackedSavings);
            }
            let expected =
                expected_monthly_savings(&authority, &rates).ok_or(IntakeError::UnbackedSavings)?;
            if expected != usd_micros {
                return Err(IntakeError::UnbackedSavings);
            }
            if currency != "USD" {
                return Err(IntakeError::InvalidCurrency);
            }
            if period != BillingPeriod::Monthly {
                return Err(IntakeError::UnbackedSavings);
            }
            write_amount_text(usd_micros, amount_buffer).ok_or(IntakeError::AmountNotRenderable)?;
            Some(amount_buffer.as_str())
        }
    };
    SavingsRecommendationInput::new(finding, amount, currency, period).map_err(
        |error| match error {
            SavingsInputError::InvalidCurrency => IntakeError::InvalidCurrency,
            SavingsInputError::InvalidAmount => IntakeError::AmountNotRenderable,
            SavingsInputError::InvalidKnownZeroEvidence => IntakeError::UnbackedSavings,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::csv::savings::SavingsAmount;

    #[test]
    fn volume_id_is_derived_from_the_exact_hex_resource_key() {
        assert_eq!(
            volume_id_for_subject(b"vol-00000001"),
            Some(crate::waste::webs06::checks::VolumeId(1))
        );
        assert_eq!(
            volume_id_for_subject(b"vol-0000000A"),
            Some(crate::waste::webs06::checks::VolumeId(10))
        );
        assert_eq!(volume_id_for_subject(b"vol-"), None);
        assert_eq!(volume_id_for_subject(b"vol-xyz"), None);
        assert_eq!(volume_id_for_subject(b"other-0abc1234"), None);
        assert_eq!(
            volume_id_for_subject(b"vol-fffffffffffffffffffffffffffffffff"),
            None
        );
    }

    #[test]
    fn amount_text_renders_exact_whole_and_six_fraction_digits() {
        assert_eq!(amount_text(320_000).as_deref(), Some("0.320000"));
        assert_eq!(amount_text(200).as_deref(), Some("0.000200"));
        assert_eq!(amount_text(7_080).as_deref(), Some("0.007080"));
        assert_eq!(amount_text(999_999).as_deref(), Some("0.999999"));
        assert_eq!(amount_text(1_000_000).as_deref(), Some("1.000000"));
        assert_eq!(amount_text(1_000_001).as_deref(), Some("1.000001"));
        assert_eq!(amount_text(0).as_deref(), Some("0.000000"));
    }

    #[test]
    fn amount_text_never_renders_a_negative() -> Result<(), Box<dyn std::error::Error>> {
        let text = amount_text(u64::MAX).ok_or("u64::MAX must render")?;
        let parsed = SavingsAmount::new(&text)?;
        if parsed.as_str() != "18446744073709.551615" {
            return Err("rendered u64::MAX amount did not preserve its value".into());
        }
        Ok(())
    }
}
