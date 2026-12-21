//! Allocation-bounded projection from the classified EC2 publication to the
//! existing savings amount grammar. Classification and deduplication happen in
//! the parent module before this rendering boundary.

use crate::evidence::fact::EvidenceReference;
use crate::evidence::view::{AssessmentView, FindingView};
use crate::report::csv::savings::{BillingPeriod, SavingsAmount, SavingsRecommendationInput};

use super::{CheckId, ClassifiedResource, Publication, Wec204Evidence, Wec204SavingsRow};

/// i128::MAX has 39 decimal digits, so every positive input fits exactly.
pub const MAX_SAVINGS_AMOUNT_DIGITS: usize = 39;

#[derive(Clone, Copy, Debug)]
pub struct SavingsAmountBuffer {
    text: [u8; MAX_SAVINGS_AMOUNT_DIGITS],
    len: usize,
}

impl SavingsAmountBuffer {
    pub const fn new() -> Self {
        Self {
            text: [b'0'; MAX_SAVINGS_AMOUNT_DIGITS],
            len: 0,
        }
    }

    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.text[..self.len]).unwrap_or("")
    }
}

impl Default for SavingsAmountBuffer {
    fn default() -> Self {
        Self::new()
    }
}

/// Render a positive whole-minor-unit monthly amount and validate it with the
/// actual savings consumer grammar. Zero, negative, and over-bound values fail
/// closed rather than becoming a recommendation.
pub fn render_savings_amount<'a>(
    monthly_savings: i128,
    buffer: &'a mut SavingsAmountBuffer,
) -> Option<&'a str> {
    buffer.len = 0;
    if monthly_savings <= 0 {
        return None;
    }
    let mut remaining = monthly_savings;
    let mut digits = 0usize;
    while remaining > 0 {
        remaining /= 10;
        digits += 1;
    }
    debug_assert!(digits <= MAX_SAVINGS_AMOUNT_DIGITS);
    let mut remaining = monthly_savings;
    let mut index = digits;
    while index > 0 {
        index -= 1;
        buffer.text[index] = b'0' + (remaining % 10) as u8;
        remaining /= 10;
    }
    buffer.len = digits;
    let valid = SavingsAmount::new(buffer.as_str()).is_ok();
    if !valid {
        buffer.len = 0;
        return None;
    }
    Some(buffer.as_str())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderedSavingsRow<'resource, 'buffer> {
    row: Wec204SavingsRow<'resource>,
    amount: &'buffer str,
}

impl<'resource, 'buffer> RenderedSavingsRow<'resource, 'buffer> {
    pub fn check_id(&self) -> &'static str {
        self.row.check().as_str()
    }
    pub fn subject(&self) -> &'resource [u8] {
        self.row.subject()
    }
    pub fn period(&self) -> u64 {
        self.row.period()
    }
    pub fn check(&self) -> CheckId {
        self.row.check()
    }
    pub fn evidence(&self) -> Wec204Evidence {
        self.row.evidence()
    }
    pub fn evidence_reference(&self) -> EvidenceReference {
        self.row.evidence_reference()
    }
    pub fn monthly_savings(&self) -> i128 {
        self.row.monthly_savings()
    }
    pub fn amount(&self) -> &'buffer str {
        self.amount
    }
}

/// Only an already priced publication can cross this boundary. Unpriced
/// publications remain explicit in `Publication::Unpriced`; they are not
/// converted to zero or silently dropped by the classifier.
pub fn render_publication<'resource, 'buffer>(
    publication: Publication<'resource>,
    buffer: &'buffer mut SavingsAmountBuffer,
) -> Option<RenderedSavingsRow<'resource, 'buffer>> {
    buffer.len = 0;
    let Publication::Priced(row) = publication else {
        return None;
    };
    let amount = render_savings_amount(row.monthly_savings(), buffer)?;
    Some(RenderedSavingsRow { row, amount })
}

pub fn render_classified<'resource, 'buffer>(
    classified: &ClassifiedResource<'resource>,
    buffer: &'buffer mut SavingsAmountBuffer,
) -> Option<RenderedSavingsRow<'resource, 'buffer>> {
    render_publication(classified.publish(), buffer)
}

/// Bind a rendered row to the exact finding observation before it enters the
/// shared savings CSV consumer. The expected amount is only a check: the
/// recommendation always retains the amount rendered from the classified row.
pub fn recommendation_for_row<'data, 'amount>(
    view: &AssessmentView<'data>,
    row: &RenderedSavingsRow<'_, 'amount>,
    expected_amount: &str,
) -> Option<SavingsRecommendationInput<'amount>>
where
    'data: 'amount,
{
    if row.amount() != expected_amount {
        return None;
    }
    let finding: FindingView<'amount> = view.findings().find(|finding| {
        finding.finding().period() == row.period()
            && finding.finding().selected_provenance().evidence_reference()
                == row.evidence_reference()
            && finding.finding().subject_key() == row.subject()
            && finding.finding().rule_id() == row.check().as_str().as_bytes()
    })?;
    SavingsRecommendationInput::new(finding, Some(row.amount()), "USD", BillingPeriod::Monthly).ok()
}
