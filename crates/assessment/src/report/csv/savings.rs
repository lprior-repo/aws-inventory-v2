use std::collections::HashMap;

use crate::evidence::fact::{AmountBasis, EvidenceReference, StableId};
use crate::evidence::view::{AssessmentView, FindingView};
use crate::report::redaction::{SafeFindingRow, ShareSafeReport};

mod decision;
pub use decision::{KNOWN_SAVINGS_COVERAGE, MAX_SAVINGS_AMOUNT_BYTES, UNKNOWN_SAVINGS_COVERAGE};

pub const MAX_SAVINGS_RECOMMENDATIONS: usize = 4096;
pub const MAX_SAVINGS_CSV_OUTPUT_BYTES: usize = 1_048_576;
const MAX_FINDING_SCAN: usize =
    crate::evidence::view::MAX_FINDINGS * crate::evidence::view::MAX_SECTIONS * 2;
pub const SAVINGS_CSV_HEADER: &str = "account,amount,currency,period,coverage\r\n";

#[cfg_attr(not(inventory_verus), derive(thiserror::Error))]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavingsInputError {
    #[cfg_attr(
        not(inventory_verus),
        error("savings amount is not a bounded non-negative decimal")
    )]
    InvalidAmount,
    #[cfg_attr(
        not(inventory_verus),
        error("currency must be a three-letter uppercase code")
    )]
    InvalidCurrency,
    #[cfg_attr(
        not(inventory_verus),
        error("known-zero savings requires a known-zero finding amount basis")
    )]
    InvalidKnownZeroEvidence,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(byte_len: int))]
#[cfg_attr(flux, flux::invariant(0 < byte_len && byte_len <= MAX_SAVINGS_AMOUNT_BYTES))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavingsAmount<'a> {
    #[cfg_attr(flux, flux::field(&'a str[byte_len]))]
    value: &'a str,
}

impl<'a> SavingsAmount<'a> {
    #[cfg_attr(flux, flux::sig(fn(value: &'a str) -> Result<SavingsAmount<'a>, SavingsInputError>))]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        (result is Ok) ==> result->Ok_0.value@ == value@,
        (result is Err) ==> result->Err_0 == SavingsInputError::InvalidAmount,
    ))]
    pub fn new(value: &'a str) -> Result<Self, SavingsInputError> {
        if !decision::amount_length_is_valid(value.len())
            || !decision::amount_text_is_valid(value.as_bytes())
        {
            return Err(SavingsInputError::InvalidAmount);
        }
        Ok(Self { value })
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result@ == self.value@,))]
    #[must_use]
    pub fn as_str(self) -> &'a str {
        self.value
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(byte_len: int))]
#[cfg_attr(flux, flux::invariant(byte_len == 3))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CurrencyCode<'a> {
    #[cfg_attr(flux, flux::field(&'a str[byte_len]))]
    value: &'a str,
}

impl<'a> CurrencyCode<'a> {
    #[cfg_attr(flux, flux::sig(fn(value: &'a str) -> Result<CurrencyCode<'a>, SavingsInputError>))]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        (result is Ok) ==> result->Ok_0.value@ == value@,
        (result is Err) ==> result->Err_0 == SavingsInputError::InvalidCurrency,
    ))]
    pub fn new(value: &'a str) -> Result<Self, SavingsInputError> {
        if !decision::currency_length_is_valid(value.len())
            || !decision::currency_code_is_valid(value.as_bytes())
        {
            return Err(SavingsInputError::InvalidCurrency);
        }
        Ok(Self { value })
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result@ == self.value@,))]
    #[must_use]
    pub fn as_str(self) -> &'a str {
        self.value
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BillingPeriod {
    Hourly,
    Daily,
    Weekly,
    Monthly,
    Quarterly,
    Annual,
}

impl BillingPeriod {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result@ == match self {
            BillingPeriod::Hourly => "hourly"@,
            BillingPeriod::Daily => "daily"@,
            BillingPeriod::Weekly => "weekly"@,
            BillingPeriod::Monthly => "monthly"@,
            BillingPeriod::Quarterly => "quarterly"@,
            BillingPeriod::Annual => "annual"@,
        },
    ))]
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Hourly => "hourly",
            Self::Daily => "daily",
            Self::Weekly => "weekly",
            Self::Monthly => "monthly",
            Self::Quarterly => "quarterly",
            Self::Annual => "annual",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SavingsRecommendationInput<'a> {
    finding: FindingView<'a>,
    amount: Option<SavingsAmount<'a>>,
    currency: CurrencyCode<'a>,
    billing_period: BillingPeriod,
    known_zero: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl<'a> SavingsRecommendationInput<'a> {
    pub fn new(
        finding: FindingView<'a>,
        amount: Option<&'a str>,
        currency: &'a str,
        billing_period: BillingPeriod,
    ) -> Result<Self, SavingsInputError> {
        let resolved_amount = amount.map(SavingsAmount::new).transpose()?;
        let resolved_currency = CurrencyCode::new(currency)?;
        Ok(Self {
            finding,
            amount: resolved_amount,
            currency: resolved_currency,
            billing_period,
            known_zero: false,
        })
    }

    pub fn known_zero(
        finding: FindingView<'a>,
        currency: &'a str,
        billing_period: BillingPeriod,
    ) -> Result<Self, SavingsInputError> {
        if finding.amount_basis() != AmountBasis::KnownZero {
            return Err(SavingsInputError::InvalidKnownZeroEvidence);
        }
        let mut input = Self::new(finding, None, currency, billing_period)?;
        input.known_zero = true;
        Ok(input)
    }

    #[must_use]
    pub fn finding_id(&self) -> StableId {
        self.finding.stable_id()
    }

    #[must_use]
    pub fn evidence_reference(&self) -> EvidenceReference {
        self.finding
            .finding()
            .selected_provenance()
            .evidence_reference()
    }

    #[must_use]
    pub fn evidence_period(&self) -> u64 {
        self.finding.finding().period()
    }

    read_fields! {
        value amount: Option<SavingsAmount<'a>>;
        value currency: CurrencyCode<'a>;
        value billing_period: BillingPeriod;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SavingsRow<'row, 'view> {
    finding: FindingView<'view>,
    recommendation: &'row SavingsRecommendationInput<'view>,
    safe_account: Option<&'view str>,
    cost_consent: bool,
    current_finding: bool,
    known_zero: bool,
}

#[cfg_attr(not(inventory_verus), derive(thiserror::Error))]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavingsProjectionError {
    #[cfg_attr(
        not(inventory_verus),
        error("savings recommendations have {actual} entries, max {max}")
    )]
    TooManyRecommendations { actual: usize, max: usize },
    #[cfg_attr(
        not(inventory_verus),
        error("savings recommendation has no exact finding evidence in the share-safe report")
    )]
    UnboundEvidence,
    #[cfg_attr(not(inventory_verus), error("CSV field encoding failed: {0}"))]
    Field(#[cfg_attr(not(inventory_verus), source)] crate::report::csv::field::FieldError),
    #[cfg_attr(
        not(inventory_verus),
        error("savings CSV output size cannot be represented")
    )]
    OutputTooLarge,
    #[cfg_attr(not(inventory_verus), error("unable to allocate savings CSV output"))]
    Allocation,
}

impl<'row, 'view> SavingsRow<'row, 'view> {
    fn new(
        finding: &FindingView<'view>,
        recommendation: &'row SavingsRecommendationInput<'view>,
        safe_account: Option<&'view str>,
        cost_consent: bool,
        current_finding: bool,
    ) -> Self {
        Self {
            finding: *finding,
            recommendation,
            safe_account,
            cost_consent,
            current_finding,
            known_zero: recommendation.known_zero,
        }
    }

    #[must_use]
    pub fn finding_id(&self) -> StableId {
        self.finding.stable_id()
    }

    #[must_use]
    pub fn evidence_reference(&self) -> EvidenceReference {
        self.finding
            .finding()
            .selected_provenance()
            .evidence_reference()
    }

    #[must_use]
    pub fn evidence_period(&self) -> u64 {
        self.finding.finding().period()
    }

    #[must_use]
    pub fn account(&self) -> Option<&str> {
        self.safe_account
    }

    #[must_use]
    pub fn amount(&self) -> Option<SavingsAmount<'view>> {
        if self.current_finding
            && decision::recommendation_amount_is_visible(
                self.recommendation.amount().is_some(),
                self.cost_consent,
            )
        {
            self.recommendation.amount()
        } else {
            None
        }
    }

    #[must_use]
    pub fn currency(&self) -> CurrencyCode<'view> {
        self.recommendation.currency()
    }

    #[must_use]
    pub fn billing_period(&self) -> BillingPeriod {
        self.recommendation.billing_period()
    }

    #[must_use]
    pub fn coverage(&self) -> &'static str {
        decision::savings_coverage_text(
            self.amount().is_some()
                || (self.known_zero && self.current_finding && self.cost_consent),
        )
    }

    pub fn to_csv_record(&self) -> Result<String, SavingsProjectionError> {
        let fields = self.fields();
        let mut record = String::new();
        record
            .try_reserve_exact(
                crate::report::csv::field::encoded_record_len(&fields)
                    .map_err(SavingsProjectionError::Field)?,
            )
            .map_err(|_| SavingsProjectionError::Allocation)?;
        crate::report::csv::field::append_record(&mut record, &fields)
            .map_err(SavingsProjectionError::Field)?;
        Ok(record)
    }

    fn fields(&self) -> [&str; 5] {
        let account = self.account().unwrap_or("");
        [
            account,
            decision::savings_amount_text(self.amount().map(SavingsAmount::as_str)),
            self.currency().as_str(),
            self.billing_period().as_str(),
            self.coverage(),
        ]
    }
}

enum Match<'data> {
    None,
    One(usize, FindingView<'data>, bool),
    Many,
}

fn matching_view_findings<'data>(
    view: &AssessmentView<'data>,
    recommendations: &[SavingsRecommendationInput<'data>],
) -> Result<Vec<Match<'data>>, SavingsProjectionError> {
    let mut matches = Vec::new();
    if recommendations.is_empty() {
        return Ok(matches);
    }
    matches
        .try_reserve_exact(recommendations.len())
        .map_err(|_| SavingsProjectionError::Allocation)?;
    let mut by_key: HashMap<StableId, Vec<usize>> = HashMap::new();
    by_key
        .try_reserve(recommendations.len())
        .map_err(|_| SavingsProjectionError::Allocation)?;
    for (index, recommendation) in recommendations.iter().enumerate() {
        matches.push(Match::None);
        let indices = match by_key.entry(recommendation.finding_id()) {
            std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::hash_map::Entry::Vacant(entry) => entry.insert(Vec::new()),
        };
        indices
            .try_reserve(1)
            .map_err(|_| SavingsProjectionError::Allocation)?;
        indices.push(index);
    }
    let mut context = MatchContext {
        matches: &mut matches,
        by_key: &by_key,
        recommendations,
    };
    for (ordinal, (finding, is_current)) in view_findings(view).enumerate() {
        context.match_finding(ordinal, finding, is_current);
    }
    Ok(matches)
}

struct MatchContext<'a, 'data> {
    matches: &'a mut [Match<'data>],
    by_key: &'a HashMap<StableId, Vec<usize>>,
    recommendations: &'a [SavingsRecommendationInput<'data>],
}

impl<'data> MatchContext<'_, 'data> {
    fn match_finding(&mut self, ordinal: usize, finding: FindingView<'data>, is_current: bool) {
        let Some(indices) = self.by_key.get(&finding.stable_id()) else {
            return;
        };
        for &index in indices {
            let Some(recommendation) = self.recommendations.get(index) else {
                continue;
            };
            if !recommendation_matches(finding, recommendation) {
                continue;
            }
            let Some(slot) = self.matches.get_mut(index) else {
                continue;
            };
            record_match(slot, ordinal, finding, is_current);
        }
    }
}

fn view_findings<'data>(
    view: &AssessmentView<'data>,
) -> impl Iterator<Item = (FindingView<'data>, bool)> {
    view.sections()
        .iter()
        .flat_map(|section| {
            section
                .findings()
                .iter()
                .copied()
                .map(|finding| (finding, true))
        })
        .chain(view.historical_sections().iter().flat_map(|section| {
            section
                .findings()
                .iter()
                .copied()
                .map(|finding| (finding, false))
        }))
        .take(MAX_FINDING_SCAN)
}

fn recommendation_matches<'data>(
    finding: FindingView<'data>,
    recommendation: &SavingsRecommendationInput<'data>,
) -> bool {
    decision::recommendation_matches_finding(decision::RecommendationMatch {
        stable_id_matches: finding.stable_id() == recommendation.finding_id(),
        evidence_reference_matches: finding.finding().selected_provenance().evidence_reference()
            == recommendation.evidence_reference(),
        period_matches: finding.finding().period() == recommendation.evidence_period(),
        finding_matches: finding.finding() == recommendation.finding.finding(),
        resource_matches: finding.resource() == recommendation.finding.resource(),
        rank_matches: finding.rank() == recommendation.finding.rank(),
    })
}

fn record_match<'data>(
    slot: &mut Match<'data>,
    ordinal: usize,
    finding: FindingView<'data>,
    is_current: bool,
) {
    match slot {
        Match::None => *slot = Match::One(ordinal, finding, is_current),
        Match::One(..) => *slot = Match::Many,
        Match::Many => {}
    }
}

fn safe_finding_identity_matches(
    finding: SafeFindingRow<'_>,
    ordinal: usize,
    redacted_identity: bool,
) -> bool {
    if redacted_identity {
        u32::try_from(ordinal)
            .ok()
            .is_some_and(|expected_id| finding.report_local_id() == Some(expected_id))
    } else {
        finding.report_local_id().is_none()
    }
}

fn safe_findings_at(
    safe_report: &ShareSafeReport<'_>,
    wanted: &[usize],
) -> Result<HashMap<usize, (bool, bool)>, SavingsProjectionError> {
    let mut matched = HashMap::new();
    if wanted.is_empty() {
        return Ok(matched);
    }
    matched
        .try_reserve(wanted.len())
        .map_err(|_| SavingsProjectionError::Allocation)?;
    for ordinal in wanted.iter().copied() {
        if matched.insert(ordinal, (false, false)).is_some() {
            return Err(SavingsProjectionError::UnboundEvidence);
        }
    }
    let redacted_identity = safe_report.applied_redactions().category_mask() != 0;
    for (ordinal, finding) in safe_report.findings().take(MAX_FINDING_SCAN).enumerate() {
        let Some(flags) = matched.get_mut(&ordinal) else {
            continue;
        };
        if safe_finding_identity_matches(finding, ordinal, redacted_identity) {
            *flags = (true, finding.account().is_some());
        }
    }
    Ok(matched)
}

pub fn rows<'view, 'data, 'recommendations>(
    view: &'view AssessmentView<'data>,
    safe_report: &ShareSafeReport,
    recommendations: &'recommendations [SavingsRecommendationInput<'data>],
) -> Result<
    impl Iterator<Item = SavingsRow<'recommendations, 'data>> + 'recommendations,
    SavingsProjectionError,
>
where
    'view: 'recommendations,
    'data: 'recommendations,
{
    if recommendations.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(SavingsProjectionError::TooManyRecommendations {
            actual: recommendations.len(),
            max: MAX_SAVINGS_RECOMMENDATIONS,
        });
    }
    let mut projected = Vec::new();
    projected
        .try_reserve_exact(recommendations.len())
        .map_err(|_| SavingsProjectionError::Allocation)?;
    if recommendations.is_empty() {
        return Ok(projected.into_iter());
    }
    let matches = matching_view_findings(view, recommendations)?;
    let mut wanted = Vec::new();
    wanted
        .try_reserve_exact(recommendations.len())
        .map_err(|_| SavingsProjectionError::Allocation)?;
    for matched in &matches {
        match matched {
            Match::One(ordinal, _, _) => wanted.push(*ordinal),
            Match::None | Match::Many => return Err(SavingsProjectionError::UnboundEvidence),
        }
    }
    let safe_rows = safe_findings_at(safe_report, &wanted)?;
    for (index, recommendation) in recommendations.iter().enumerate() {
        let Some(Match::One(finding_index, finding, current_finding)) = matches.get(index) else {
            return Err(SavingsProjectionError::UnboundEvidence);
        };
        let inner_finding_index = *finding_index;
        let inner_finding = *finding;
        let inner_current_finding = *current_finding;
        let Some(view_ordinal) = u32::try_from(inner_finding_index).ok() else {
            return Err(SavingsProjectionError::UnboundEvidence);
        };
        let Some(&(safe_bound, account_visible)) = safe_rows.get(&inner_finding_index) else {
            return Err(SavingsProjectionError::UnboundEvidence);
        };
        if !safe_bound {
            return Err(SavingsProjectionError::UnboundEvidence);
        }
        let binding_matches = safe_report.finding_matches(
            view_ordinal,
            inner_finding.finding(),
            inner_finding.resource(),
            inner_finding.rank(),
        );
        if !binding_matches {
            return Err(SavingsProjectionError::UnboundEvidence);
        }
        let safe_account = account_visible.then(|| inner_finding.resource().account.as_str());
        projected.push(SavingsRow::new(
            &inner_finding,
            recommendation,
            safe_account,
            safe_report.cost_consent(),
            inner_current_finding,
        ));
    }
    Ok(projected.into_iter())
}

pub fn encode_savings_csv<'view, 'data, 'recommendations>(
    view: &'view AssessmentView<'data>,
    safe_report: &ShareSafeReport,
    recommendations: &'recommendations [SavingsRecommendationInput<'data>],
) -> Result<String, SavingsProjectionError>
where
    'view: 'recommendations,
    'data: 'recommendations,
{
    let projected = rows(view, safe_report, recommendations)?;
    let mut csv = String::new();
    csv.try_reserve_exact(SAVINGS_CSV_HEADER.len())
        .map_err(|_| SavingsProjectionError::Allocation)?;
    csv.push_str(SAVINGS_CSV_HEADER);
    for row in projected {
        let fields = row.fields();
        let row_len = crate::report::csv::field::encoded_record_len(&fields)
            .map_err(SavingsProjectionError::Field)?;
        let next_len = csv
            .len()
            .checked_add(row_len)
            .filter(|length| *length <= MAX_SAVINGS_CSV_OUTPUT_BYTES)
            .ok_or(SavingsProjectionError::OutputTooLarge)?;
        let additional = next_len
            .checked_sub(csv.len())
            .ok_or(SavingsProjectionError::OutputTooLarge)?;
        csv.try_reserve(additional)
            .map_err(|_| SavingsProjectionError::Allocation)?;
        crate::report::csv::field::append_record(&mut csv, &fields)
            .map_err(SavingsProjectionError::Field)?;
    }
    Ok(csv)
}
