//! Allocation-bounded projection from the classified EC2 publication to the
//! existing savings amount grammar. Classification and deduplication happen in
//! the parent module before this rendering boundary.

use crate::evidence::fact::{
    CoverageClass, Eligibility, EvidenceReference, ReasonCode, ResourceScope,
};
use crate::evidence::view::{AssessmentView, FindingView, SectionView};
use crate::report::csv::savings::{
    SAVINGS_CSV_HEADER, SavingsAmount, SavingsProjectionError, encode_savings_csv,
};
use crate::report::redaction::ShareSafeReport;

use super::{
    CheckId, ClassifiedResource, IntakeError, Publication, Wec204Evidence, Wec204SavingsRow,
    intake_publications,
};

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
    if !super::flux_core::positive_savings_amount(monthly_savings) {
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
    pub fn resource(&self) -> Option<&'resource inventory_core::inventory::ResourceKey> {
        self.row.resource()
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

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ConsumerError {
    #[error(transparent)]
    Intake(#[from] IntakeError),
    #[error("publication is not bound to a current deployed-resource finding")]
    UnboundFinding,
    #[error("WEC204 has no authoritative currency/date/offer price binding")]
    MissingPriceAuthority,
    #[error(transparent)]
    Report(#[from] SavingsProjectionError),
}

#[derive(Debug, PartialEq, Eq)]
pub struct ConsumedBatch<'a> {
    publications: Vec<Publication<'a>>,
    savings_csv: String,
}

impl<'a> ConsumedBatch<'a> {
    pub fn publications(&self) -> &[Publication<'a>] {
        &self.publications
    }

    pub fn savings_csv(&self) -> &str {
        &self.savings_csv
    }
}

fn section_for<'a>(
    view: &'a AssessmentView<'a>,
    finding: FindingView<'a>,
) -> Option<&'a SectionView<'a>> {
    view.sections().iter().find(|section| {
        section.findings().iter().any(|candidate| {
            candidate.stable_id() == finding.stable_id()
                && std::ptr::eq(candidate.finding(), finding.finding())
                && std::ptr::eq(candidate.resource(), finding.resource())
        })
    })
}

fn current_finding<'a>(
    view: &'a AssessmentView<'a>,
    safe: &ShareSafeReport<'a>,
    publication: &Publication<'_>,
) -> Option<FindingView<'a>> {
    let (check, subject, period, evidence_reference, resource_key) = match publication {
        Publication::Priced(row) => (
            row.check(),
            row.subject(),
            row.period(),
            row.evidence_reference(),
            row.resource(),
        ),
        Publication::Unpriced(row) => (
            row.check(),
            row.subject(),
            row.period(),
            row.evidence_reference(),
            row.resource(),
        ),
    };
    let (expected_kind, expected_source): (&str, &[u8]) = match check {
        CheckId::ExpiringReservedCapacity => (
            "AWS::ApiOnly::Ec2ReservedInstance",
            b"ec2://DescribeReservedInstances",
        ),
        CheckId::IdleDedicatedHost => ("AWS::EC2::Host", b"ec2://DescribeHosts"),
    };
    let mut matches = view.findings().enumerate().filter(|(_, finding)| {
        if resource_key.is_some_and(|resource| resource != finding.resource()) {
            return false;
        }
        let fact = finding.finding();
        (fact.period() == period
            && fact.selected_provenance().evidence_reference() == evidence_reference
            && fact.subject_key() == subject
            && fact.rule_id() == check.as_str().as_bytes()
            && fact.evidence_source() == expected_source
            && !fact.rule_version().is_empty()
            && finding.resource().id.as_str().as_bytes() == subject
            && finding.resource().kind.as_str() == expected_kind
            && fact.envelope().coverage_class() == CoverageClass::Fresh
            && fact.envelope().reason_code() == ReasonCode::None
            && fact.selected_context().eligibility() == Eligibility::Eligible
            && matches!(fact.selected_context().scope(), ResourceScope::Known(scope)
                if scope.as_bytes().strip_prefix(b"aws/")
                    == Some(finding.resource().account.as_str().as_bytes())))
        .then_some(())
    });
    let (ordinal, finding) = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    let local_id = u32::try_from(ordinal).ok()?;
    if !safe.finding_matches(
        local_id,
        finding.finding(),
        finding.resource(),
        finding.rank(),
    ) {
        return None;
    }
    let section = section_for(view, finding)?;
    if !section.is_green() {
        return None;
    }
    let source = finding.finding().evidence_source();
    let resource = finding.resource();
    let linked = section
        .source_links()
        .iter()
        .any(|link| link.resource() == resource && link.evidence_source() == source);
    let covered = section.resource_coverage().iter().any(|coverage| {
        coverage.resource() == resource
            && coverage.eligibility() == Eligibility::Eligible
            && coverage.observed()
            && coverage.evidence_source() == source
    });
    (linked && covered).then_some(finding)
}

/// Atomically intake caller-classified policy outputs, bind their subject,
/// period, and evidence reference to a current deployed-resource finding, and
/// invoke the existing savings CSV consumer. This report binding does not
/// authenticate metric values; explicit unpriced results remain intact. Priced
/// rows fail closed without authoritative currency, date, and offer binding.
pub fn consume_batch<'a>(
    view: &AssessmentView<'a>,
    safe: &ShareSafeReport<'a>,
    classified: &[ClassifiedResource<'a>],
) -> Result<ConsumedBatch<'a>, ConsumerError> {
    if classified.len() > crate::report::csv::savings::MAX_SAVINGS_RECOMMENDATIONS {
        return Err(ConsumerError::Intake(IntakeError::TooManyPublications));
    }
    let mut publications = Vec::new();
    publications
        .try_reserve_exact(classified.len())
        .map_err(|_| ConsumerError::Intake(IntakeError::AllocationFailed))?;
    publications.extend(classified.iter().map(ClassifiedResource::publish));
    consume_publications(view, safe, &publications)
}

pub fn consume_publications<'a>(
    view: &AssessmentView<'a>,
    safe: &ShareSafeReport<'a>,
    publications: &[Publication<'a>],
) -> Result<ConsumedBatch<'a>, ConsumerError> {
    let mut bound = Vec::new();
    bound
        .try_reserve_exact(publications.len())
        .map_err(|_| ConsumerError::Intake(IntakeError::AllocationFailed))?;
    for &publication in publications {
        if matches!(publication, Publication::Priced(_)) {
            return Err(ConsumerError::MissingPriceAuthority);
        }
        let finding =
            current_finding(view, safe, &publication).ok_or(ConsumerError::UnboundFinding)?;
        bound.push(publication.with_resource(finding.resource()));
    }
    let accepted = intake_publications(&bound)?;
    let savings_csv = encode_savings_csv(view, safe, &[])?;
    if !savings_csv.starts_with(SAVINGS_CSV_HEADER) {
        return Err(ConsumerError::UnboundFinding);
    }
    Ok(ConsumedBatch {
        publications: accepted,
        savings_csv,
    })
}
