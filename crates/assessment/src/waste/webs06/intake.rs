//! webs06 — production intake and typed current-only savings projection.
//!
//! The public projection is findings-driven and typed end to end: the priced
//! amount comes from the finding's evidence amount basis (`AmountBasis`),
//! never from a computed helper value, so unknown coverage is represented by
//! the absence of a basis rather than a zero. Identity binding is exact on all
//! four identity fields (rule id, rule version, subject key, evidence period):
//! a section that exists but carries no exactly matching finding is rejected
//! with [`IntakeError::IdentityNotBound`] — a sibling rule's price can never
//! leak to this check. Unknown/absent amount bases remain unpriced, while the
//! report API validates currency and the CSV consumer validates subject proof.
//!
//! Amounts are rendered at the actual dollar decimal scale: USD-micros map to
//! six fractional digits (320000 micros = 0.320000 dollars) with an exact
//! whole part for values at or above one dollar (1000000 micros = 1.000000).

use crate::evidence::fact::AmountBasis;
use crate::evidence::view::{AssessmentView, FindingView, SectionStatus};
use crate::prices::p01::Currency;
use crate::prices::p02::{PriceIndex, PriceInstant};
use crate::report::csv::savings::{BillingPeriod, SavingsInputError, SavingsRecommendationInput};

use super::checks::{CheckId, Classification, EbsRates, VolumeEvidence, classify};

/// Upper bound for one rendered dollar-decimal amount; matches the public
/// savings amount grammar (`MAX_SAVINGS_AMOUNT_BYTES` = 64).
const MAX_AMOUNT_TEXT_BYTES: usize = 64;

/// One rendered dollar-decimal digit per byte, plus the decimal point.
const MICRO_DIGITS: usize = 6;

/// Identity of a webs06 observation: the exact (rule id, rule version,
/// subject key, evidence period) tuple a section finding must match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Webs06Identity<'a> {
    pub rule_id: &'a [u8],
    pub rule_version: &'a [u8],
    pub subject_key: &'a [u8],
    pub period: u64,
}

impl<'a> Webs06Identity<'a> {
    /// Identity for a single check observation on a volume subject.
    pub fn new(check: CheckId, rule_version: &'a [u8], subject_key: &'a [u8], period: u64) -> Self {
        Self {
            rule_id: check.as_str().as_bytes(),
            rule_version,
            subject_key,
            period,
        }
    }

    pub fn matches(&self, finding: &FindingView<'_>) -> bool {
        let finding = finding.finding();
        finding.rule_id() == self.rule_id
            && finding.rule_version() == self.rule_version
            && finding.subject_key() == self.subject_key
            && finding.period() == self.period
    }
}

/// Pricing authority and instance scope required to validate savings provenance.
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

/// Typed, fail-closed projection errors.
#[cfg_attr(not(inventory_verus), derive(thiserror::Error))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntakeError {
    /// The requested complete section carries no unique exact identity match.
    #[cfg_attr(
        not(inventory_verus),
        error("no unique exact identity match in the complete section")
    )]
    IdentityNotBound,
    /// The recorded amount cannot be rendered by the report API.
    #[cfg_attr(
        not(inventory_verus),
        error("the recorded amount cannot be rendered by the report API")
    )]
    AmountNotRenderable,
    /// The requested currency is invalid.
    #[cfg_attr(not(inventory_verus), error("the requested currency is invalid"))]
    InvalidCurrency,
    /// The public claim lacks matching effective AWS price evidence.
    #[cfg_attr(
        not(inventory_verus),
        error("the savings amount is not backed by current AWS prices")
    )]
    UnbackedSavings,
}

/// Render a USD-micros amount at the actual dollar decimal scale: an exact
/// whole part, a decimal point, and exactly six fractional digits, into the
/// caller-owned buffer. `320000` -> `"0.320000"`, `1_000_000` ->
/// `"1.000000"`, `1_000_001` -> `"1.000001"`. Returns `None` when the
/// rendering cannot be completed.
pub fn write_amount_text(micros: u64, out: &mut String) -> Option<()> {
    // Fixed upper bound: u64 max is 20 whole digits, plus point plus 6
    // fraction digits — always within MAX_AMOUNT_TEXT_BYTES.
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
        *slot = b'0' + u8::try_from(remaining % 10).ok()?;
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
        *slot = b'0' + u8::try_from(remaining_fraction % 10).ok()?;
        remaining_fraction /= 10;
    }
    let text_end = len.checked_add(1)?.checked_add(MICRO_DIGITS)?;
    let bytes = digits.get(..text_end)?;
    let text = core::str::from_utf8(bytes).ok()?;
    out.push_str(text);
    Some(())
}

/// Render a USD-micros amount into a fresh buffer.
pub fn amount_text(micros: u64) -> Option<String> {
    let mut out = String::with_capacity(MAX_AMOUNT_TEXT_BYTES);
    write_amount_text(micros, &mut out)?;
    Some(out)
}

/// Bind the identity to exactly one current finding in the section. The
/// section must exist, be complete, and carry a finding matching the identity
/// exactly on rule id, rule version, subject key and period; anything else
/// fails closed with [`IntakeError::IdentityNotBound`] — the first finding is
/// never taken implicitly.
fn bound_finding<'view>(
    view: &'view AssessmentView<'view>,
    identity: &Webs06Identity<'_>,
    section_id: &str,
) -> Result<FindingView<'view>, IntakeError> {
    let Some(section) = view.section(section_id) else {
        return Err(IntakeError::IdentityNotBound);
    };
    if section.status() != SectionStatus::Complete {
        return Err(IntakeError::IdentityNotBound);
    }
    let mut matches = section.findings().iter().filter(|f| identity.matches(f));
    let Some(finding) = matches.next() else {
        return Err(IntakeError::IdentityNotBound);
    };
    if matches.next().is_some() {
        // Ambiguous identity: the ledger cannot have recorded two live
        // findings for one exact observation key. Refuse to pick one.
        return Err(IntakeError::IdentityNotBound);
    }
    Ok(*finding)
}

/// EBS resource IDs carry their numeric identity as hexadecimal text. Keep the
/// classifier's compact numeric `VolumeId` tied to the report subject rather
/// than trusting a caller-supplied numeric ID independently of the finding.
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
        && fields.next() == Some(authority.index.source_date().to_string().as_bytes())
        && fields.next() == Some(authority.region.as_str().as_bytes())
        && fields.next() == Some(authority.check.as_str().as_bytes())
        && fields
            .next()
            .is_some_and(|source| source.starts_with(b"cur://"))
}

fn expected_monthly_savings(authority: &PricingAuthority<'_>) -> Option<u64> {
    if authority.index.region() != &authority.region
        || authority.index.partition() != inventory_fleet_core::Partition::Aws
    {
        return None;
    }
    let rates = EbsRates::from_price_index(&authority.index, &authority.region, authority.at);
    match classify(
        authority.check,
        authority.volume,
        rates,
        authority.threshold_micros,
    ) {
        Classification::Priced {
            monthly_savings, ..
        } => u64::try_from(monthly_savings).ok(),
        _ => None,
    }
}
/// Project an exact, complete finding into the existing savings API. Amount,
/// subject, provenance and evidence period remain bound to that finding;
/// unknown/absent bases stay unpriced rather than becoming zero. An
/// `Incremental` basis is a partial amount, not a proven total (`next_action`
/// routes it to `CollectMissing`), so it also stays unpriced here: only a
/// `Gross` basis can back a public savings claim.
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
    let expected_period = BillingPeriod::Monthly;
    if currency != "USD" {
        return Err(IntakeError::InvalidCurrency);
    }
    if period != expected_period {
        return Err(IntakeError::UnbackedSavings);
    }
    let finding_check =
        CheckId::from_rule_id(finding.finding().rule_id()).ok_or(IntakeError::UnbackedSavings)?;
    let resource = finding.resource();
    if authority.check != finding_check
        || authority.subject_key != identity.subject_key
        || volume_id_for_subject(identity.subject_key) != Some(authority.volume.volume_id)
        || resource.kind.as_str() != "AWS::EC2::Volume"
        || resource.region != authority.region
    {
        return Err(IntakeError::UnbackedSavings);
    }
    let amount = match finding.finding().envelope().amount_basis() {
        AmountBasis::Gross { usd_micros: 0 } | AmountBasis::KnownZero => None,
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
            let rates =
                EbsRates::from_price_index(&authority.index, &authority.region, authority.at);
            if !rates.supports(finding_check) || !price_source_matches(&authority, &finding) {
                return Err(IntakeError::UnbackedSavings);
            }
            let expected =
                expected_monthly_savings(&authority).ok_or(IntakeError::UnbackedSavings)?;
            if expected != usd_micros {
                return Err(IntakeError::UnbackedSavings);
            }
            write_amount_text(usd_micros, amount_buffer).ok_or(IntakeError::AmountNotRenderable)?;
            Some(amount_buffer.as_str())
        }
        AmountBasis::Absent | AmountBasis::Uncertain { .. } | AmountBasis::Incremental { .. } => {
            None
        }
    };
    SavingsRecommendationInput::new(finding, amount, currency, period).map_err(
        |error| match error {
            SavingsInputError::InvalidCurrency => IntakeError::InvalidCurrency,
            SavingsInputError::InvalidAmount => IntakeError::AmountNotRenderable,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evidence::fact::{CoverageClass, Eligibility, EvidenceContext, ReasonCode};
    use crate::report::csv::savings::SavingsAmount;

    const RULE_VERSION: &[u8] = b"2";
    const PERIOD: u64 = 17;

    fn identity(check: CheckId) -> Webs06Identity<'static> {
        Webs06Identity::new(check, RULE_VERSION, b"vol-00000001", PERIOD)
    }

    #[test]
    fn volume_id_is_derived_from_the_exact_hex_resource_key() {
        assert_eq!(
            volume_id_for_subject(b"vol-00000001"),
            Some(super::checks::VolumeId(1))
        );
        assert_eq!(
            volume_id_for_subject(b"vol-0000000A"),
            Some(super::checks::VolumeId(10))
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
        // The input is unsigned by construction; the guard is that no code
        // path can render a sign. The grammar itself rejects signs.
        let text = amount_text(u64::MAX).ok_or("u64::MAX must render")?;
        let parsed = SavingsAmount::new(text)?;
        if parsed.as_str() != "18446744073709.551615" {
            return Err("rendered u64::MAX amount did not preserve its value".into());
        }
        Ok(())
    }
}
