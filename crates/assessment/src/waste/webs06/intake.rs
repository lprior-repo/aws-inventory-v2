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

use super::checks::CheckId;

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

/// Pricing authority and instant required to validate savings provenance.
#[derive(Clone, Debug)]
pub struct PricingAuthority {
    pub index: PriceIndex,
    pub region: inventory_core::inventory::Region,
    pub at: PriceInstant,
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
    #[cfg_attr(not(inventory_verus), error("the savings amount is not backed by current AWS prices"))]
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
        len += 1;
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
        index -= 1;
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

fn expected_monthly_savings(
    check: CheckId,
    source: &[u8],
    index: &PriceIndex,
    region: &inventory_core::inventory::Region,
    at: PriceInstant,
) -> Option<u64> {
    if index.region() != region || index.partition() != inventory_fleet_core::Partition::Aws {
        return None;
    }
    let text = core::str::from_utf8(source).ok()?;
    let mut fields = text.split('/');
    let marker = fields.next()?;
    let account = fields.next()?;
    let _volume = fields.next()?;
    if marker != "cur:" || account.is_empty() {
        return None;
    }
    let region_field = fields.next()?;
    let sku = fields.next()?;
    let dimension_code = fields.next()?;
    if region_field != region.as_str() || sku.is_empty() || dimension_code.is_empty() {
        return None;
    }
    let mut matched_rate = None;
    for offer in index.products() {
        if offer.sku() != sku {
            continue;
        }
        let mut dimensions = Vec::new();
        dimensions.try_reserve_exact(offer.dimensions().len()).ok()?;
        dimensions.extend(offer.dimensions().iter().map(|(key, value)| (key.as_str(), value.as_str())));
        for rate in offer.rates() {
            if rate.rate_code() != dimension_code || rate.term_type() != "OnDemand"
                || rate.unit() != "GB-Mo" || !rate.effective_interval().contains_instant(at)
            {
                continue;
            }
            if matched_rate.is_some() {
                return None;
            }
            matched_rate = Some((offer, rate, dimensions));
        }
    }
    let (offer, rate, dimensions) = matched_rate?;
    let resolved = crate::prices::rate::resolve_rate(
        index,
        crate::prices::rate::RateQuery {
            region, sku: offer.sku(), dimensions: &dimensions, term_type: "OnDemand",
            dimension_code: rate.rate_code(), currency: Currency::USD, at, tier: 0,
        },
    ).ok()?;
    if resolved.rate().amount().currency() != Currency::USD {
        return None;
    }
    let amount = crate::prices::p01::price_quantity(
        resolved.rate().as_rate()?,
        crate::prices::p01::UsageQuantity::new(
            crate::prices::p01::Unit::GBMonth,
            crate::prices::p01::DecimalScaled::from_scaled(10_000_000_000),
        ).ok()?,
    ).ok()?.amount().scaled_units();
    let micros_per_gib = u64::try_from(amount).ok()?.checked_div(10_000)?;
    let expected_offer = match check {
        CheckId::LegacyMagneticRateGap => sku == "STORAGE-CAPACITY-STANDARD" || sku == "STORAGE-CAPACITY-GP3",
        CheckId::OversizedFilesystem => sku == "STORAGE-CAPACITY-GP3",
    };
    expected_offer.then_some(micros_per_gib)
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
    authority: PricingAuthority,
    amount_buffer: &'view mut String,
) -> Result<SavingsRecommendationInput<'view>, IntakeError> {
    amount_buffer.clear();
    let finding = bound_finding(view, identity, section_id)?;
    let expected_period = BillingPeriod::Monthly;
    if currency != "USD" || period != expected_period {
        return Err(IntakeError::UnbackedSavings);
    }
    let finding_check = CheckId::from_rule_id(finding.finding().rule_id())
        .ok_or(IntakeError::UnbackedSavings)?;
    let rates = crate::waste::webs06::checks::EbsRates::from_price_index(
        &authority.index, &authority.region, authority.at,
    );
    if !rates.supports(finding_check) {
        return Err(IntakeError::UnbackedSavings);
    }
    let amount = match finding.finding().envelope().amount_basis() {
        AmountBasis::Gross { usd_micros: 0 } | AmountBasis::KnownZero => None,
        AmountBasis::Gross { usd_micros } => {
            let expected = expected_monthly_savings(
                finding_check, finding.finding().evidence_source(),
                &authority.index, &authority.region, authority.at,
            ).ok_or(IntakeError::UnbackedSavings)?;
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
        Webs06Identity::new(check, RULE_VERSION, b"vol-0abc1234", PERIOD)
    }

    #[test]
    fn amount_text_renders_exact_whole_and_six_fraction_digits() {
        assert_eq!(amount_text(320_000), Some("0.320000"));
        assert_eq!(amount_text(200), Some("0.000200"));
        assert_eq!(amount_text(7_080), Some("0.007080"));
        assert_eq!(amount_text(999_999), Some("0.999999"));
        assert_eq!(amount_text(1_000_000), Some("1.000000"));
        assert_eq!(amount_text(1_000_001), Some("1.000001"));
        assert_eq!(amount_text(0), Some("0.000000"));
    }

    #[test]
    fn amount_text_never_renders_a_negative() {
        // The input is unsigned by construction; the guard is that no code
        // path can render a sign. The grammar itself rejects signs.
        let text = amount_text(u64::MAX).expect("u64::MAX is renderable");
        let parsed = SavingsAmount::new(text).expect("rendered text is a valid amount");
        assert_eq!(parsed.as_str(), "18446744073709.551615");
    }
}
