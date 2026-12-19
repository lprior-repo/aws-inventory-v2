pub mod decision;

use super::q03::{ColumnSchema, ScalarType, SnapshotSchema};

use decision::{IntentClass, PlanState};
use std::fmt::Write as _;

pub const MAX_QUESTION_BYTES: usize = 4_096;
pub const MAX_OUTPUT_BYTES: usize = 2_048;
pub const MONTHLY_THRESHOLD_MINOR: i64 = 50_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldRef {
    relation: String,
    column: String,
}

impl FieldRef {
    pub fn new(
        relation: impl Into<String>,
        column: impl Into<String>,
    ) -> Result<Self, MappingError> {
        let relation = relation.into();
        let column = column.into();
        if !valid_identifier(&relation) || !valid_identifier(&column) {
            return Err(MappingError::InvalidIdentifier);
        }
        Ok(Self { relation, column })
    }

    pub fn relation(&self) -> &str {
        &self.relation
    }
    pub fn column(&self) -> &str {
        &self.column
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    Rds,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsMapping {
    kind: FieldRef,
    kind_value: String,
    resource_key: FieldRef,
}

impl RdsMapping {
    pub fn new(
        kind: FieldRef,
        kind_value: impl Into<String>,
        resource_key: FieldRef,
    ) -> Result<Self, MappingError> {
        let kind_value = kind_value.into();
        if kind_value.is_empty()
            || kind_value.len() > 64
            || !kind_value.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b':' | b'-' | b'.')
            })
        {
            return Err(MappingError::InvalidKindValue);
        }
        Ok(Self {
            kind,
            kind_value,
            resource_key,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnershipMapping {
    resource_key: FieldRef,
    owner_absent: FieldRef,
    evidence_complete: FieldRef,
}

impl OwnershipMapping {
    pub fn new(
        resource_key: FieldRef,
        owner_absent: FieldRef,
        evidence_complete: FieldRef,
    ) -> Self {
        Self {
            resource_key,
            owner_absent,
            evidence_complete,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BillingMapping {
    resource_key: FieldRef,
    amount_minor: FieldRef,
    currency: FieldRef,
    period: FieldRef,
}

impl BillingMapping {
    pub fn new(
        resource_key: FieldRef,
        amount_minor: FieldRef,
        currency: FieldRef,
        period: FieldRef,
    ) -> Self {
        Self {
            resource_key,
            amount_minor,
            currency,
            period,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceCatalog {
    rds: Option<RdsMapping>,
    ownership: Option<OwnershipMapping>,
    billing: Option<BillingMapping>,
}

impl SourceCatalog {
    /// Construct from caller-reviewed semantic mappings; relation and column names are never inferred from a question.
    pub fn new_reviewed(
        schema: &SnapshotSchema,
        rds: RdsMapping,
        ownership: OwnershipMapping,
        billing: Option<BillingMapping>,
    ) -> Result<Self, MappingError> {
        Self::new(schema, Some(rds), Some(ownership), billing)
    }

    pub fn without_billing(
        schema: &SnapshotSchema,
        rds: RdsMapping,
        ownership: OwnershipMapping,
    ) -> Result<Self, MappingError> {
        Self::new(schema, Some(rds), Some(ownership), None)
    }

    pub fn new(
        schema: &SnapshotSchema,
        rds: Option<RdsMapping>,
        ownership: Option<OwnershipMapping>,
        billing: Option<BillingMapping>,
    ) -> Result<Self, MappingError> {
        if let Some(mapping) = &rds {
            require_field(schema, &mapping.kind, ScalarType::Text)?;
            require_field(schema, &mapping.resource_key, ScalarType::Text)?;
        }
        if let Some(mapping) = &ownership {
            require_field(schema, &mapping.resource_key, ScalarType::Text)?;
            require_field(schema, &mapping.owner_absent, ScalarType::Boolean)?;
            require_field(schema, &mapping.evidence_complete, ScalarType::Boolean)?;
        }
        if let Some(mapping) = &billing {
            require_field(schema, &mapping.resource_key, ScalarType::Text)?;
            require_field(schema, &mapping.amount_minor, ScalarType::Integer)?;
            require_field(schema, &mapping.currency, ScalarType::Text)?;
            require_field(schema, &mapping.period, ScalarType::Text)?;
        }
        Ok(Self {
            rds,
            ownership,
            billing,
        })
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurrencyCode {
    Usd,
}

impl CurrencyCode {
    pub const USD: Self = Self::Usd;

    pub fn new(value: [u8; 3]) -> Result<Self, CurrencyError> {
        if !value
            .iter()
            .all(|byte| byte.is_ascii_uppercase() && byte.is_ascii_alphabetic())
        {
            return Err(CurrencyError::Invalid);
        }
        let currency_code = if value == *b"USD" { 1u8 } else { 0u8 };
        if !decision::monthly_threshold_supported(50_000i64, currency_code) {
            return Err(CurrencyError::Unsupported);
        }
        Ok(Self::USD)
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == 1,))]
    #[cfg_attr(flux, flux::sig(fn(self: CurrencyCode) -> u8[1]))]
    pub const fn code(self) -> u8 {
        1
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result,))]
    #[cfg_attr(flux, flux::sig(fn(self: CurrencyCode) -> bool[true]))]
    pub const fn is_usd(self) -> bool {
        true
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    pub const fn as_bytes(self) -> [u8; 3] {
        *b"USD"
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CurrencyError {
    #[error("currency code must be three uppercase ASCII letters")]
    Invalid,
    #[error("only USD is supported by this threshold query")]
    Unsupported,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BillingPeriod {
    year: u16,
    month: u8,
}

impl BillingPeriod {
    pub fn parse(value: &str) -> Result<Self, PeriodError> {
        let bytes = value.as_bytes();
        if bytes.len() != 7 || bytes.get(4) != Some(&b'-') {
            return Err(PeriodError::Invalid);
        }
        let year = parse_digits(bytes.get(..4).ok_or(PeriodError::Invalid)?)?;
        let month = parse_digits(bytes.get(5..7).ok_or(PeriodError::Invalid)?)?;
        Self::new(
            u16::try_from(year).map_err(|_| PeriodError::Invalid)?,
            u8::try_from(month).map_err(|_| PeriodError::Invalid)?,
        )
    }

    pub fn new(year: u16, month: u8) -> Result<Self, PeriodError> {
        if !(1970..=9999).contains(&year) || !(1..=12).contains(&month) {
            return Err(PeriodError::Invalid);
        }
        Ok(Self { year, month })
    }

    pub const fn year(self) -> u16 {
        self.year
    }
    pub const fn month(self) -> u8 {
        self.month
    }
}

fn parse_digits(bytes: &[u8]) -> Result<u32, PeriodError> {
    bytes.iter().try_fold(0u32, |value, byte| {
        if !byte.is_ascii_digit() {
            return Err(PeriodError::Invalid);
        }
        let digit = u32::from(*byte)
            .checked_sub(u32::from(b'0'))
            .ok_or(PeriodError::Invalid)?;
        value
            .checked_mul(10)
            .and_then(|value| value.checked_add(digit))
            .ok_or(PeriodError::Invalid)
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PeriodError {
    #[error("billing period is invalid")]
    Invalid,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuestionContext {
    currency: Option<CurrencyCode>,
    period: Option<BillingPeriod>,
}

impl QuestionContext {
    pub const fn new(currency: Option<CurrencyCode>, period: Option<BillingPeriod>) -> Self {
        Self { currency, period }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.currency,))]
    pub const fn currency(self) -> Option<CurrencyCode> {
        self.currency
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.period,))]
    pub const fn period(self) -> Option<BillingPeriod> {
        self.period
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    UnownedRdsAboveMonthlyThreshold,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(threshold: i64))]
#[cfg_attr(flux, flux::invariant(threshold == 50_000))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MoneyThreshold {
    #[cfg_attr(flux, flux::field(i64[threshold]))]
    amount_minor: i64,
    currency: CurrencyCode,
}

impl MoneyThreshold {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.amount_minor,))]
    #[cfg_attr(flux, flux::sig(fn(self: MoneyThreshold) -> i64[ self.amount_minor ]))]
    pub const fn amount_minor(self) -> i64 {
        self.amount_minor
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.currency,))]
    pub const fn currency(self) -> CurrencyCode {
        self.currency
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == (self.currency.code() == 1),))]
    #[cfg_attr(flux, flux::sig(fn(self: MoneyThreshold) -> bool[self.currency.code() == 1]))]
    pub const fn is_usd(self) -> bool {
        self.currency.code() == 1
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clarification {
    Period,
    Currency,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnsupportedReason {
    UnrecognizedIntent,
    MissingRdsSource,
    MissingOwnershipSource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BillingUnknownReason {
    SourceUnavailable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnershipPredicate {
    resource_key: FieldRef,
    owner_absent: FieldRef,
    evidence_complete: FieldRef,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComparisonOperator {
    #[cfg_attr(flux, flux::variant(ComparisonOperator[1]))]
    GreaterThan,
}

impl ComparisonOperator {
    const fn symbol(self) -> &'static str {
        match self {
            Self::GreaterThan => ">",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(comparison: int))]
#[cfg_attr(flux, flux::invariant(comparison == 1))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AmountPredicate {
    field: FieldRef,
    #[cfg_attr(flux, flux::field(ComparisonOperator[comparison]))]
    comparison: ComparisonOperator,
    threshold: MoneyThreshold,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BillingPredicate {
    resource_key: FieldRef,
    amount: AmountPredicate,
    currency: FieldRef,
    period: FieldRef,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BillingConstraint {
    Filter(Box<BillingPredicate>),
    Unknown(BillingUnknownReason),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VisiblePlan {
    operation: Operation,
    resource_kind: ResourceKind,
    rds_kind: FieldRef,
    rds_kind_value: String,
    rds_resource_key: FieldRef,
    ownership: OwnershipPredicate,
    threshold: MoneyThreshold,
    period: BillingPeriod,
    billing: BillingConstraint,
}

impl VisiblePlan {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.operation,))]
    pub const fn operation(&self) -> Operation {
        self.operation
    }
    pub const fn resource_kind(&self) -> ResourceKind {
        self.resource_kind
    }
    pub fn rds_kind(&self) -> &FieldRef {
        &self.rds_kind
    }
    pub fn rds_kind_value(&self) -> &str {
        &self.rds_kind_value
    }
    pub fn rds_resource_key(&self) -> &FieldRef {
        &self.rds_resource_key
    }
    pub fn ownership(&self) -> &OwnershipPredicate {
        &self.ownership
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.threshold,))]
    pub const fn threshold(&self) -> MoneyThreshold {
        self.threshold
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.period,))]
    pub const fn period(&self) -> BillingPeriod {
        self.period
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures *result == self.billing,))]
    pub fn billing(&self) -> &BillingConstraint {
        &self.billing
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        match (&self.billing, result) {
            (BillingConstraint::Filter(billing), Some(amount)) => *amount == billing.amount,
            (BillingConstraint::Unknown(_), None) => true,
            _ => false,
        },))]
    pub fn amount_predicate(&self) -> Option<&AmountPredicate> {
        match &self.billing {
            BillingConstraint::Filter(billing) => Some(billing.amount()),
            BillingConstraint::Unknown(_) => None,
        }
    }
}

impl OwnershipPredicate {
    pub fn resource_key(&self) -> &FieldRef {
        &self.resource_key
    }
    pub fn owner_absent(&self) -> &FieldRef {
        &self.owner_absent
    }
    pub fn evidence_complete(&self) -> &FieldRef {
        &self.evidence_complete
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
impl AmountPredicate {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures *result == self.field,))]
    pub fn field(&self) -> &FieldRef {
        &self.field
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.comparison,))]
    pub const fn comparison(&self) -> ComparisonOperator {
        self.comparison
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.threshold,))]
    pub const fn threshold(&self) -> MoneyThreshold {
        self.threshold
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
impl BillingPredicate {
    pub fn resource_key(&self) -> &FieldRef {
        &self.resource_key
    }
    pub fn amount(&self) -> &AmountPredicate {
        &self.amount
    }
    pub fn currency(&self) -> &FieldRef {
        &self.currency
    }
    pub fn period(&self) -> &FieldRef {
        &self.period
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlanOutcome {
    Ready(Box<VisiblePlan>),
    Clarify(Clarification),
    Unsupported(UnsupportedReason),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DisplayOutcome {
    Ready {
        plan: Box<VisiblePlan>,
        display: String,
    },
    Clarify(Clarification),
    Unsupported(UnsupportedReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum DisplayError {
    #[error("could not reserve the bounded plan display")]
    Allocation,
    #[error("formatted plan exceeds its output bound")]
    OutputLimit,
    #[error("plan display formatting failed")]
    Format,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum MappingError {
    #[error("mapping relation or column identifier is invalid")]
    InvalidIdentifier,
    #[error("mapping relation is not present in the supplied schema")]
    UnknownRelation,
    #[error("mapping column is not present in the supplied relation")]
    UnknownColumn,
    #[error("mapping column has a type incompatible with its semantic role")]
    WrongType,
    #[error("could not allocate bounded mapping data")]
    Allocation,
    #[error("RDS kind value is invalid")]
    InvalidKindValue,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(context: &QuestionContext, sources: &SourceCatalog) -> PlanOutcome{outcome:
    match outcome {
        PlanOutcome::Ready(plan) => plan.operation() == Operation::UnownedRdsAboveMonthlyThreshold
            && plan.threshold().amount_minor() == MONTHLY_THRESHOLD_MINOR
            && plan.threshold().is_usd()
            && context.currency == Some(plan.threshold().currency())
            && context.period == Some(plan.period()),
        PlanOutcome::Unsupported(UnsupportedReason::MissingRdsSource) => sources.rds == None,
        PlanOutcome::Unsupported(UnsupportedReason::MissingOwnershipSource) => sources.ownership == None,
        _ => true,
    }
}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        PlanOutcome::Ready(plan) => plan.operation() == Operation::UnownedRdsAboveMonthlyThreshold
            && plan.threshold().amount_minor() == MONTHLY_THRESHOLD_MINOR
            && plan.threshold().is_usd()
            && context.currency == Some(plan.threshold().currency())
            && context.period == Some(plan.period())
            && match (&sources.rds, &sources.ownership) {
                (Some(rds), Some(ownership)) => plan.resource_kind == ResourceKind::Rds
                    && plan.rds_kind == rds.kind
                    && plan.rds_kind_value == rds.kind_value
                    && plan.rds_resource_key == rds.resource_key
                    && plan.ownership.resource_key == ownership.resource_key
                    && plan.ownership.owner_absent == ownership.owner_absent
                    && plan.ownership.evidence_complete == ownership.evidence_complete,
                _ => false,
            }
            && match (&sources.billing, &plan.billing) {
                (Some(source), BillingConstraint::Filter(billing)) =>
                    billing.resource_key == source.resource_key
                        && billing.amount.field == source.amount_minor
                        && billing.amount.comparison == ComparisonOperator::GreaterThan
                        && billing.amount.threshold.amount_minor == MONTHLY_THRESHOLD_MINOR
                        && billing.amount.threshold.is_usd()
                        && billing.currency == source.currency
                        && billing.period == source.period,
                (None, BillingConstraint::Unknown(BillingUnknownReason::SourceUnavailable)) => true,
                _ => false,
            },
        PlanOutcome::Clarify(Clarification::Period) => context.period.is_none()
            || parse_intent(question) == IntentClass::AmbiguousPeriod,
        PlanOutcome::Clarify(Clarification::Currency) => context.currency.is_none(),
        PlanOutcome::Unsupported(UnsupportedReason::MissingRdsSource) => sources.rds.is_none(),
        PlanOutcome::Unsupported(UnsupportedReason::MissingOwnershipSource) => sources.ownership.is_none(),
        PlanOutcome::Unsupported(UnsupportedReason::UnrecognizedIntent) => parse_intent(question) == IntentClass::Unsupported,
    },
))]
pub fn plan_question(
    question: &str,
    context: &QuestionContext,
    sources: &SourceCatalog,
) -> PlanOutcome {
    let intent = parse_intent(question);
    let state = decision::plan_outcome_state(
        intent,
        sources.rds.is_some(),
        sources.ownership.is_some(),
        sources.billing.is_some(),
        context.currency.is_some(),
        context.period.is_some(),
    );
    match state {
        PlanState::Unsupported => PlanOutcome::Unsupported(UnsupportedReason::UnrecognizedIntent),
        PlanState::ClarifyPeriod => PlanOutcome::Clarify(Clarification::Period),
        PlanState::ClarifyCurrency => PlanOutcome::Clarify(Clarification::Currency),
        PlanState::MissingSource => PlanOutcome::Unsupported(missing_source_reason(sources)),
        PlanState::ReadyWithBilling | PlanState::ReadyWithoutBilling => {
            build_visible_plan(context, sources)
        }
    }
}

/// Public user-facing consumer: only the sanitized structured plan is formatted; input text is never echoed or executed.
pub fn respond_to_question(
    question: &str,
    context: &QuestionContext,
    sources: &SourceCatalog,
) -> Result<DisplayOutcome, DisplayError> {
    match plan_question(question, context, sources) {
        PlanOutcome::Ready(plan) => {
            let display = format_visible_plan(&plan)?;
            Ok(DisplayOutcome::Ready { plan, display })
        }
        PlanOutcome::Clarify(clarification) => Ok(DisplayOutcome::Clarify(clarification)),
        PlanOutcome::Unsupported(reason) => Ok(DisplayOutcome::Unsupported(reason)),
    }
}

pub fn format_visible_plan(plan: &VisiblePlan) -> Result<String, DisplayError> {
    let [currency_a, currency_b, currency_c] = plan.threshold.currency().as_bytes();
    format_visible_plan_parts(
        plan,
        char::from(currency_a),
        char::from(currency_b),
        char::from(currency_c),
    )
}

fn format_visible_plan_parts(
    plan: &VisiblePlan,
    currency_a: char,
    currency_b: char,
    currency_c: char,
) -> Result<String, DisplayError> {
    let mut output = String::new();
    output
        .try_reserve_exact(MAX_OUTPUT_BYTES)
        .map_err(|_| DisplayError::Allocation)?;
    let period = plan.period;
    let kind = &plan.rds_kind;
    let owner = &plan.ownership;
    let threshold = plan.threshold.amount_minor.div_euclid(100);
    let fraction = plan.threshold.amount_minor.rem_euclid(100);
    write!(output, "Show resources where {}.{} = {}, and require owner evidence {}.{} = true plus {}.{} = true for matching key {}.{} = {}.{}.", kind.relation, kind.column, plan.rds_kind_value, owner.owner_absent.relation, owner.owner_absent.column, owner.evidence_complete.relation, owner.evidence_complete.column, plan.rds_resource_key.relation, plan.rds_resource_key.column, owner.resource_key.relation, owner.resource_key.column).map_err(|_| DisplayError::Format)?;
    match &plan.billing {
        BillingConstraint::Filter(billing) => write!(output, " Monthly cost must exceed {threshold}.{fraction:02} {currency_a}{currency_b}{currency_c} for {:04}-{:02}; filter billing {}.{} {} {} ({}.{:02} {currency_a}{currency_b}{currency_c}), {}.{} = {currency_a}{currency_b}{currency_c}, and {}.{} = {:04}-{:02}, joined on resource keys {}.{} = {}.{}.", period.year, period.month, billing.amount.field.relation, billing.amount.field.column, billing.amount.comparison.symbol(), billing.amount.threshold.amount_minor, threshold, fraction, billing.currency.relation, billing.currency.column, billing.period.relation, billing.period.column, period.year, period.month, billing.resource_key.relation, billing.resource_key.column, plan.rds_resource_key.relation, plan.rds_resource_key.column).map_err(|_| DisplayError::Format)?,
        BillingConstraint::Unknown(BillingUnknownReason::SourceUnavailable) => write!(output, " Requested monthly-cost threshold is {threshold}.{fraction:02} {currency_a}{currency_b}{currency_c} for {:04}-{:02}, but billing scope is unknown because no monthly billing source is available; do not infer zero cost or an empty result.", period.year, period.month).map_err(|_| DisplayError::Format)?,
    }
    if output.len() > MAX_OUTPUT_BYTES {
        return Err(DisplayError::OutputLimit);
    }
    Ok(output)
}

fn missing_source_reason(sources: &SourceCatalog) -> UnsupportedReason {
    if sources.rds.is_none() {
        UnsupportedReason::MissingRdsSource
    } else {
        UnsupportedReason::MissingOwnershipSource
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(context: &QuestionContext, sources: &SourceCatalog) -> PlanOutcome{outcome:
    match outcome {
        PlanOutcome::Ready(plan) => plan.operation() == Operation::UnownedRdsAboveMonthlyThreshold
            && plan.threshold().amount_minor() == MONTHLY_THRESHOLD_MINOR
            && plan.threshold().is_usd()
            && context.currency == Some(plan.threshold().currency())
            && context.period == Some(plan.period()),
        PlanOutcome::Unsupported(UnsupportedReason::MissingRdsSource) => sources.rds == None,
        PlanOutcome::Unsupported(UnsupportedReason::MissingOwnershipSource) => sources.ownership == None,
        _ => true,
    }
}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        PlanOutcome::Ready(plan) => plan.operation() == Operation::UnownedRdsAboveMonthlyThreshold
            && plan.threshold().amount_minor() == MONTHLY_THRESHOLD_MINOR
            && plan.threshold().is_usd()
            && context.currency == Some(plan.threshold().currency())
            && context.period == Some(plan.period())
            && match (&sources.rds, &sources.ownership) {
                (Some(rds), Some(ownership)) => plan.resource_kind == ResourceKind::Rds
                    && plan.rds_kind == rds.kind
                    && plan.rds_kind_value == rds.kind_value
                    && plan.rds_resource_key == rds.resource_key
                    && plan.ownership.resource_key == ownership.resource_key
                    && plan.ownership.owner_absent == ownership.owner_absent
                    && plan.ownership.evidence_complete == ownership.evidence_complete,
                _ => false,
            }
            && match (&sources.billing, &plan.billing) {
                (Some(source), BillingConstraint::Filter(billing)) =>
                    billing.resource_key == source.resource_key
                        && billing.amount.field == source.amount_minor
                        && billing.amount.comparison == ComparisonOperator::GreaterThan
                        && billing.amount.threshold.amount_minor == MONTHLY_THRESHOLD_MINOR
                        && billing.amount.threshold.is_usd()
                        && billing.currency == source.currency
                        && billing.period == source.period,
                (None, BillingConstraint::Unknown(BillingUnknownReason::SourceUnavailable)) => true,
                _ => false,
            },
        _ => true,
    },
))]
#[cfg_attr(flux, flux::sig(fn(context: &QuestionContext, sources: &SourceCatalog) -> PlanOutcome{outcome:
    match outcome {
        PlanOutcome::Ready(plan) => plan.operation() == Operation::UnownedRdsAboveMonthlyThreshold
            && plan.threshold().amount_minor() == MONTHLY_THRESHOLD_MINOR
            && plan.threshold().is_usd()
            && context.currency == Some(plan.threshold().currency())
            && context.period == Some(plan.period()),
        _ => true,
    }
}))]
fn build_visible_plan(context: &QuestionContext, sources: &SourceCatalog) -> PlanOutcome {
    let Some(currency) = context.currency else {
        return PlanOutcome::Clarify(Clarification::Currency);
    };
    let Some(period) = context.period else {
        return PlanOutcome::Clarify(Clarification::Period);
    };
    let Some(rds) = sources.rds.as_ref() else {
        return PlanOutcome::Unsupported(UnsupportedReason::MissingRdsSource);
    };
    let Some(ownership) = sources.ownership.as_ref() else {
        return PlanOutcome::Unsupported(UnsupportedReason::MissingOwnershipSource);
    };
    let threshold = MoneyThreshold {
        amount_minor: MONTHLY_THRESHOLD_MINOR,
        currency,
    };
    let billing = build_billing_constraint(sources.billing.as_ref(), threshold);
    PlanOutcome::Ready(Box::new(VisiblePlan {
        operation: Operation::UnownedRdsAboveMonthlyThreshold,
        resource_kind: ResourceKind::Rds,
        rds_kind: rds.kind.clone(),
        rds_kind_value: rds.kind_value.clone(),
        rds_resource_key: rds.resource_key.clone(),
        ownership: OwnershipPredicate {
            resource_key: ownership.resource_key.clone(),
            owner_absent: ownership.owner_absent.clone(),
            evidence_complete: ownership.evidence_complete.clone(),
        },
        threshold,
        period,
        billing,
    }))
}

fn build_billing_constraint(
    source: Option<&BillingMapping>,
    threshold: MoneyThreshold,
) -> BillingConstraint {
    match source {
        Some(source) => BillingConstraint::Filter(Box::new(BillingPredicate {
            resource_key: source.resource_key.clone(),
            amount: AmountPredicate {
                field: source.amount_minor.clone(),
                comparison: ComparisonOperator::GreaterThan,
                threshold,
            },
            currency: source.currency.clone(),
            period: source.period.clone(),
        })),
        None => BillingConstraint::Unknown(BillingUnknownReason::SourceUnavailable),
    }
}

fn parse_intent(question: &str) -> IntentClass {
    let bounded = question.len() <= MAX_QUESTION_BYTES;
    let question = question.trim();
    let allowlisted = question.eq_ignore_ascii_case("unowned RDS above 500 monthly");
    decision::classify_intent(bounded, allowlisted, ambiguous_period_phrase(question))
}

fn split_period_clause(question: &str) -> Option<(&str, &str)> {
    let bytes = question.as_bytes();
    let mut index = 0usize;
    while let Some(end) = index.checked_add(4).filter(|end| *end <= bytes.len()) {
        let window = bytes.get(index..end)?;
        if is_for_delimiter(window) {
            let intent = question.get(..index)?;
            let period = question.get(end..)?;
            return Some((intent, period));
        }
        index = index.checked_add(1)?;
    }
    None
}

fn is_for_delimiter(window: &[u8]) -> bool {
    matches!(window, [b' ', first, second, third]
        if first.eq_ignore_ascii_case(&b'f')
            && second.eq_ignore_ascii_case(&b'o')
            && third.eq_ignore_ascii_case(&b'r'))
}

fn ambiguous_period_phrase(question: &str) -> bool {
    let Some((intent, period)) = split_period_clause(question) else {
        return false;
    };
    if !intent.eq_ignore_ascii_case("unowned RDS above 500 monthly") {
        return false;
    }
    let period = period.trim().trim_end_matches(['.', '!', '?']);
    if is_month_name(period)
        || ["last month", "this month", "next month"]
            .iter()
            .any(|phrase| period.eq_ignore_ascii_case(phrase))
    {
        return true;
    }
    is_month_disjunction(period)
}

fn is_month_disjunction(period: &str) -> bool {
    let mut parts = period.split_ascii_whitespace();
    if !parts.next().is_some_and(is_month_name) {
        return false;
    }
    let mut found_separator = false;
    while let Some(operator) = parts.next() {
        if !operator.eq_ignore_ascii_case("or") || !parts.next().is_some_and(is_month_name) {
            return false;
        }
        found_separator = true;
    }
    found_separator
}

fn is_month_name(value: &str) -> bool {
    [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ]
    .iter()
    .any(|month| value.eq_ignore_ascii_case(month))
}

fn valid_identifier(value: &str) -> bool {
    if value.is_empty() || value.len() > 64 {
        return false;
    }
    let mut bytes = value.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn require_field(
    schema: &SnapshotSchema,
    field: &FieldRef,
    expected: ScalarType,
) -> Result<(), MappingError> {
    let relation = schema
        .relation(&field.relation)
        .ok_or(MappingError::UnknownRelation)?;
    let column: &ColumnSchema = relation
        .columns
        .iter()
        .find(|column| column.name.eq_ignore_ascii_case(&field.column))
        .ok_or(MappingError::UnknownColumn)?;
    if column.scalar_type != expected {
        return Err(MappingError::WrongType);
    }
    Ok(())
}
