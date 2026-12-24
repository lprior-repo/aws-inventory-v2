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
const CSV_LINE_ENDING: &str = "\r\n";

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
#[cfg_attr(flux, flux::invariant(0 < byte_len && byte_len <= super::MAX_SAVINGS_AMOUNT_BYTES))]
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
        let amount = amount.map(SavingsAmount::new).transpose()?;
        let currency = CurrencyCode::new(currency)?;
        Ok(Self {
            finding,
            amount,
            currency,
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

    pub fn finding_id(&self) -> StableId {
        self.finding.stable_id()
    }

    pub fn evidence_reference(&self) -> EvidenceReference {
        self.finding
            .finding()
            .selected_provenance()
            .evidence_reference()
    }

    pub fn evidence_period(&self) -> u64 {
        self.finding.finding().period()
    }

    pub fn amount(&self) -> Option<SavingsAmount<'a>> {
        self.amount
    }

    pub fn currency(&self) -> CurrencyCode<'a> {
        self.currency
    }

    pub fn billing_period(&self) -> BillingPeriod {
        self.billing_period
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
        finding: FindingView<'view>,
        recommendation: &'row SavingsRecommendationInput<'view>,
        safe_account: Option<&'view str>,
        cost_consent: bool,
        current_finding: bool,
    ) -> Self {
        Self {
            finding,
            recommendation,
            safe_account,
            cost_consent,
            current_finding,
            known_zero: recommendation.known_zero,
        }
    }

    pub fn finding_id(&self) -> StableId {
        self.finding.stable_id()
    }

    pub fn evidence_reference(&self) -> EvidenceReference {
        self.finding
            .finding()
            .selected_provenance()
            .evidence_reference()
    }

    pub fn evidence_period(&self) -> u64 {
        self.finding.finding().period()
    }

    pub fn account(&self) -> Option<&str> {
        self.safe_account
    }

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

    pub fn currency(&self) -> CurrencyCode<'view> {
        self.recommendation.currency()
    }

    pub fn billing_period(&self) -> BillingPeriod {
        self.recommendation.billing_period()
    }

    pub fn coverage(&self) -> &'static str {
        decision::savings_coverage_text(
            self.amount().is_some()
                || (self.known_zero && self.current_finding && self.cost_consent),
        )
    }

    pub fn to_csv_record(&self) -> Result<String, SavingsProjectionError> {
        let mut record = String::new();
        record
            .try_reserve_exact(encoded_row_len(self)?)
            .map_err(|_| SavingsProjectionError::Allocation)?;
        write_row(&mut record, self.fields())?;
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

fn matching_view_finding<'data>(
    view: &AssessmentView<'data>,
    recommendation: &SavingsRecommendationInput<'data>,
) -> Option<(usize, FindingView<'data>, bool)> {
    let mut matched = None;
    for (ordinal, (finding, is_current)) in view
        .sections()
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
        .enumerate()
    {
        if decision::recommendation_matches_finding(
            finding.stable_id() == recommendation.finding_id(),
            finding.finding().selected_provenance().evidence_reference()
                == recommendation.evidence_reference(),
            finding.finding().period() == recommendation.evidence_period(),
            finding.finding() == recommendation.finding.finding(),
            finding.resource() == recommendation.finding.resource(),
            finding.rank() == recommendation.finding.rank(),
        ) {
            if matched.is_some() {
                return None;
            }
            matched = Some((ordinal, finding, is_current));
        }
    }
    matched
}

fn safe_finding_at_ordinal<'report, 'data>(
    safe_report: &'report ShareSafeReport<'data>,
    ordinal: usize,
    redacted_identity: bool,
) -> Option<SafeFindingRow<'report>> {
    let finding = safe_report.findings().take(MAX_FINDING_SCAN).nth(ordinal)?;
    if redacted_identity {
        let expected_id = u32::try_from(ordinal).ok()?;
        (finding.report_local_id() == Some(expected_id)).then_some(finding)
    } else {
        finding.report_local_id().is_none().then_some(finding)
    }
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
    let redacted_identity = safe_report.applied_redactions().category_mask() != 0;
    for (index, recommendation) in recommendations.iter().enumerate() {
        if recommendations
            .iter()
            .take(index)
            .any(|earlier| earlier.finding_id() == recommendation.finding_id())
        {
            return Err(SavingsProjectionError::UnboundEvidence);
        }
        let (finding_index, finding, current_finding) = matching_view_finding(view, recommendation)
            .ok_or(SavingsProjectionError::UnboundEvidence)?;
        let Some(view_ordinal) = u32::try_from(finding_index).ok() else {
            return Err(SavingsProjectionError::UnboundEvidence);
        };
        let safe_finding = safe_finding_at_ordinal(safe_report, finding_index, redacted_identity)
            .ok_or(SavingsProjectionError::UnboundEvidence)?;
        let binding_matches = safe_report.finding_matches(
            view_ordinal,
            finding.finding(),
            finding.resource(),
            finding.rank(),
        );
        if !binding_matches {
            return Err(SavingsProjectionError::UnboundEvidence);
        }
        let account_visible = safe_finding.account().is_some();
        let safe_account = account_visible.then(|| finding.resource().account.as_str());
        projected.push(SavingsRow::new(
            finding,
            recommendation,
            safe_account,
            safe_report.cost_consent(),
            current_finding,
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
        let row_len = encoded_row_len(&row)?;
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
        write_row(&mut csv, row.fields())?;
    }
    Ok(csv)
}

fn encoded_row_len(row: &SavingsRow<'_, '_>) -> Result<usize, SavingsProjectionError> {
    row.fields().iter().try_fold(6usize, |length, field| {
        length
            .checked_add(
                crate::report::csv::field::encoded_field_len(field)
                    .map_err(SavingsProjectionError::Field)?,
            )
            .ok_or(SavingsProjectionError::OutputTooLarge)
    })
}

fn write_row(output: &mut String, fields: [&str; 5]) -> Result<(), SavingsProjectionError> {
    let [account, amount, currency, period, coverage] = fields;
    crate::report::csv::field::append_field(output, account)
        .map_err(SavingsProjectionError::Field)?;
    output.push(',');
    crate::report::csv::field::append_field(output, amount)
        .map_err(SavingsProjectionError::Field)?;
    output.push(',');
    crate::report::csv::field::append_field(output, currency)
        .map_err(SavingsProjectionError::Field)?;
    output.push(',');
    crate::report::csv::field::append_field(output, period)
        .map_err(SavingsProjectionError::Field)?;
    output.push(',');
    crate::report::csv::field::append_field(output, coverage)
        .map_err(SavingsProjectionError::Field)?;
    output.push_str(CSV_LINE_ENDING);
    Ok(())
}
