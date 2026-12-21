//! wother04 — Other waste checks: `idle WorkSpace` and `unused directory service`.
//! Pure, deterministic, table-driven; no I/O. Two independent stable IDs:
//! | ID | Eligible kind | AWS source / units | Evidenced signal | Threshold / lookback | Priced component |
//! |---|---|---|---|---|---|
//! | `wother04.idle_workspace` | `AWS::WorkSpaces::Workspace` with an evidenced stopped connection state | `workspaces:DescribeWorkspaces`; USD-micros per unused bundle-hour-month | state=stopped plus observed `unused_days` | `unused_days >= 30`, 30-day lookback | proven unused bundle hours joined to a resolved USD-micros-per-hour-month rate |
//! | `wother04.unused_directory` | `AWS::DirectoryService::MicrosoftAD`/`SimpleAD`/`ADConnector` directory | `ds:DescribeDirectories` plus the directory-scope dependency count; USD-micros per directory-month | state=active, `unused_days` with no active in-scope workspace dependency | `unused_days >= 30`, 30-day lookback | proven monthly directory fee for the resolved edition |
//! Exclusions: a running workspace or a directory with an active in-scope workspace dependency is not eligible; an unknown state or missing observation interval is not assessed. Unknown dependency scope blocks only the directory check, whose finding depends on a complete scope. A retention-locked subject still prices its waste but emits no cleanup guidance. Only an exact, dated USD rate from the shared offer index is a pricing authority: `PriceQuote::from_indexed_rate` binds digest, date, offer/rate ordinals, unit and scope. Directory pricing remains unassessed until the indexed offer's edition is proven by an authoritative selector; generic directory quotes cannot claim an edition. Missing evidence yields [`Classification::NotAssessed`], never a zero, a negative, or a savings claim; overflow yields `ArithmeticOverflow`.
//! The consumer boundary [`assess_other`] deduplicates repeated evidence per `(subject, kind, ID)`, fails closed on conflicts for that identity, and emits one item per stable ID. Priced items are projected into the existing share-safe savings CSV consumer ([`crate::report::csv::savings`]) only when a unique finding matches the same kind; directory findings also require an authoritative edition match, and unresolved editions fail closed. Unbound evidence yields no row and no fabricated amount.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "wother04/flux_core.rs"]
mod flux_core;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    IdleWorkspace,
    UnusedDirectory,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubjectKind {
    Workspace,
    Directory,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkspaceState {
    Stopped,
    Running,
    Unknown,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectoryState {
    Active,
    Deleted,
    Unknown,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectoryEdition {
    MicrosoftAd,
    SimpleAd,
    AdConnector,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DependencyScope {
    DirectoryScope,
    Unknown,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    StopWorkspace,
    DeleteDirectory,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubjectEvidence {
    pub kind: SubjectKind,
    pub evidence_reference: Option<[u8; 32]>,
    pub period: Option<u64>,
    /// Opaque stable account/region/resource pricing scope provided by the inventory source.
    pub pricing_scope: Option<[u8; 32]>,
    /// UTC day ordinal at which the rate request was evaluated.
    pub pricing_as_of: Option<PriceDate>,
    pub workspace_state: WorkspaceState,
    pub directory_state: DirectoryState,
    pub edition: Option<DirectoryEdition>,
    pub unused_days: Option<i128>,
    pub active_dependencies: Option<i128>,
    pub retention_locked: bool,
    pub scope: DependencyScope,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DirectoryRate {
    pub edition: DirectoryEdition,
    pub fee_per_month: i128,
}

use crate::prices::p01::Currency;
use crate::prices::p02::PriceIndex;
use crate::prices::rate::ResolvedRate;
/// UTC day ordinal. The source date on a quote is checked against the assessment date.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PriceDate {
    day: i128,
}
impl PriceDate {
    pub const fn new(day: i128) -> Option<Self> {
        if day < 0 { None } else { Some(Self { day }) }
    }
    pub const fn ordinal(self) -> i128 {
        self.day
    }

    fn from_indexed(date: crate::prices::p01::PriceDate) -> Option<Self> {
        let year = i128::from(date.year());
        let month = date.month();
        let day = i128::from(date.day());
        let prior_year = year.checked_sub(1)?;
        let mut ordinal = 365i128
            .checked_mul(prior_year)?
            .checked_add(prior_year / 4)?
            .checked_sub(prior_year / 100)?
            .checked_add(prior_year / 400)?;
        let month_days = [31i128, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        for current in 1..month {
            let leap = current == 2 && (year % 4 == 0 && (year % 100 != 0 || year % 400 == 0));
            let days = month_days.get(usize::from(current.checked_sub(1)?))?;
            ordinal = ordinal.checked_add(*days)?.checked_add(i128::from(leap))?;
        }
        Some(Self {
            day: ordinal.checked_add(day)?.checked_sub(1)?,
        })
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceUnit {
    BundleHour,
    DirectoryMonth,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceService {
    WorkSpaces,
    DirectoryService,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PriceQuote {
    amount_micros: i128,
    currency: [u8; 3],
    unit: PriceUnit,
    service: PriceService,
    source_document_sha256: [u8; 32],
    source_date: PriceDate,
    effective_date: PriceDate,
    assessment_date: PriceDate,
    scope: [u8; 32],
    source_offer_ordinal: u32,
    source_rate_ordinal: u32,
    period: u64,
    directory_edition: Option<DirectoryEdition>,
}
impl PriceQuote {
    pub const fn amount_micros(self) -> i128 {
        self.amount_micros
    }
    pub const fn service(self) -> PriceService {
        self.service
    }
    pub const fn unit(self) -> PriceUnit {
        self.unit
    }
    pub const fn currency(self) -> [u8; 3] {
        self.currency
    }
    pub const fn source_document_sha256(self) -> [u8; 32] {
        self.source_document_sha256
    }
    pub const fn source_offer_ordinal(self) -> u32 {
        self.source_offer_ordinal
    }
    pub const fn source_date(self) -> PriceDate {
        self.source_date
    }
    pub const fn effective_date(self) -> PriceDate {
        self.effective_date
    }
    pub const fn assessment_date(self) -> PriceDate {
        self.assessment_date
    }
    pub const fn scope(self) -> [u8; 32] {
        self.scope
    }
    pub const fn period(self) -> u64 {
        self.period
    }
    pub const fn source_rate_ordinal(self) -> u32 {
        self.source_rate_ordinal
    }
    /// Build an exact quote only from a rate resolved out of this price index.
    /// The index digest/date and offer/rate ordinals preserve source provenance.
    pub fn from_indexed_rate(
        index: &PriceIndex,
        resolved: ResolvedRate<'_>,
        unit: PriceUnit,
        service: PriceService,
        assessment_date: PriceDate,
        scope: [u8; 32],
        period: u64,
    ) -> Option<Self> {
        if unit == PriceUnit::DirectoryMonth {
            return None;
        }
        if !std::ptr::eq(index, resolved.source()) {
            return None;
        }
        if index.source_sha256() == &[0; 32] || scope == [0; 32] {
            return None;
        }
        let expected_family = match service {
            PriceService::WorkSpaces => "Amazon WorkSpaces",
            PriceService::DirectoryService => "AWS Directory Service",
        };
        if resolved.offer().product_family() != Some(expected_family) {
            return None;
        }
        let raw = resolved.rate();
        let effective_start = PriceDate::from_indexed(raw.effective_interval().starts_on())?;
        if assessment_date.day < effective_start.day {
            return None;
        }
        if let Some(end) = raw.effective_interval().ends_before() {
            if assessment_date.day >= PriceDate::from_indexed(end)?.day {
                return None;
            }
        }
        let source_date = PriceDate::from_indexed(index.source_date())?;
        if source_date.day > assessment_date.day {
            return None;
        }
        let expected_unit = match unit {
            PriceUnit::BundleHour => matches!(raw.unit(), "Hrs" | "Hours" | "hours"),
            PriceUnit::DirectoryMonth => raw.unit() == "Month",
        };
        if !expected_unit || raw.amount().currency() != Currency::USD {
            return None;
        }
        let scaled = raw.amount().scaled_units();
        if scaled < 0 || scaled % 10_000 != 0 {
            return None;
        }
        let offer_position = index
            .products()
            .iter()
            .position(|offer| std::ptr::eq(offer, resolved.offer()))?;
        let rate_position = resolved
            .offer()
            .rates()
            .iter()
            .position(|rate| std::ptr::eq(rate, raw))?;
        Some(Self {
            amount_micros: scaled / 10_000,
            currency: raw.amount().currency().code(),
            unit,
            service,
            source_document_sha256: *index.source_sha256(),
            source_date,
            effective_date: effective_start,
            assessment_date,
            scope,
            source_offer_ordinal: u32::try_from(offer_position).ok()?,
            source_rate_ordinal: u32::try_from(rate_position).ok()?,
            period,
            directory_edition: None,
        })
    }

    /// Test-only constructor for explicit rejection and recovery fixtures.
    /// Production callers must use `from_indexed_rate`.
    /// Unit test fixture only; provenance values are synthetic and are not AWS prices.
    #[cfg(test)]
    pub(crate) const fn witnessed(
        amount_micros: i128,
        currency: [u8; 3],
        unit: PriceUnit,
        service: PriceService,
        source_document_sha256: [u8; 32],
        source_date: PriceDate,
        effective_date: PriceDate,
        assessment_date: PriceDate,
        scope: [u8; 32],
        period: u64,
    ) -> Self {
        Self {
            amount_micros,
            currency,
            unit,
            service,
            source_document_sha256,
            source_date,
            effective_date,
            assessment_date,
            scope,
            source_offer_ordinal: 0,
            source_rate_ordinal: 0,
            period,
            directory_edition: None,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProvenQuantityUnit {
    BundleHours,
    DirectoryCount,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProvenQuantity {
    pub amount: i128,
    pub unit: ProvenQuantityUnit,
    pub evidence_reference: [u8; 32],
    pub period: u64,
    pub scope: [u8; 32],
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PricingEvidence {
    pub unused_hours: Option<ProvenQuantity>,
    pub workspace_hourly_rate: Option<PriceQuote>,
    pub directory_count: Option<ProvenQuantity>,
    pub directory_monthly_rate: Option<PriceQuote>,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedRates {
    pub unused_bundle_hours: Option<i128>,
    pub rate_per_hour_month: Option<i128>,
    pub directory_fee: Option<DirectoryRate>,
    /// Quotes and quantities resolved from one dated, exact AWS offer in the same scope.
    pub pricing_evidence: Option<PricingEvidence>,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    WorkspaceStateUnknown,
    DirectoryStateUnknown,
    MissingObservationInterval,
    MissingDependencyScope,
    ConflictingEvidence,
    InvalidQuantity,
    MissingUnusedHours,
    MissingHourRate,
    MissingDirectoryFee,
    MissingDirectoryEdition,
    DirectoryEditionMismatch,
    MissingEvidenceIdentity,
    MissingPricingScope,
    MissingPricingDate,
    PriceQuoteUnresolved,
    PricingEvidenceMismatch,
    WrongPriceCurrency,
    StalePriceQuote,
    WrongPriceUnit,
    UnboundPriceScope,
    MissingProvenQuantity,
    InvalidRate,
    ArithmeticOverflow,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced {
        monthly_savings: i128,
        remediation: Option<Remediation>,
    },
    BelowThreshold {
        unused_days: i128,
    },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn idle_threshold() -> int { 30 }
    pub open spec fn lookback_days() -> int { 30 }
    pub open spec fn threshold_met_spec(days: i128) -> bool {
        days as int >= idle_threshold()
    }
    pub open spec fn opt_nonneg(value: Option<i128>) -> bool {
        match value {
            Some(value) => value >= 0,
            None => true,
        }
    }
    pub open spec fn quantities_valid_spec(
        check: CheckId,
        evidence: SubjectEvidence,
    ) -> bool {
        opt_nonneg(evidence.unused_days)
            && (check == CheckId::IdleWorkspace || opt_nonneg(evidence.active_dependencies))
    }
    pub open spec fn rates_valid(rates: ResolvedRates) -> bool {
        opt_nonneg(rates.unused_bundle_hours)
            && opt_nonneg(rates.rate_per_hour_month)
            && match rates.directory_fee {
                Some(rate) => rate.fee_per_month >= 0,
                None => true,
            }
    }
    pub open spec fn check_accepts_kind_spec(check: CheckId, kind: SubjectKind) -> bool {
        matches!(
            (check, kind),
            (CheckId::IdleWorkspace, SubjectKind::Workspace)
                | (CheckId::UnusedDirectory, SubjectKind::Directory)
        )
    }
    pub open spec fn remediation_for_spec(check: CheckId) -> Remediation {
        match check {
            CheckId::IdleWorkspace => Remediation::StopWorkspace,
            CheckId::UnusedDirectory => Remediation::DeleteDirectory,
        }
    }
    pub open spec fn checked_mul_spec(left: i128, right: i128) -> Option<i128> {
        let product = left as int * right as int;
        if i128::MIN as int <= product && product <= i128::MAX as int {
            Some(product as i128)
        } else {
            None
        }
    }
    pub open spec fn classify_idle_workspace_spec(
        evidence: SubjectEvidence,
        rates: ResolvedRates,
        days: i128,
    ) -> Classification {
        match rates.unused_bundle_hours {
            None => Classification::NotAssessed(NotAssessedReason::MissingUnusedHours),
            Some(hours) => match rates.rate_per_hour_month {
                None => Classification::NotAssessed(NotAssessedReason::MissingHourRate),
                Some(rate) => {
                    if hours < 0 || rate < 0 {
                        Classification::NotAssessed(NotAssessedReason::InvalidRate)
                    } else if !threshold_met_spec(days) {
                        Classification::BelowThreshold { unused_days: days }
                    } else {
                        match checked_mul_spec(hours, rate) {
                            None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                            Some(savings) => {
                                if savings <= 0 {
                                    Classification::BelowThreshold { unused_days: days }
                                } else if evidence.retention_locked {
                                    Classification::Priced {
                                        monthly_savings: savings,
                                        remediation: None,
                                    }
                                } else {
                                    Classification::Priced {
                                        monthly_savings: savings,
                                        remediation: Some(remediation_for_spec(CheckId::IdleWorkspace)),
                                    }
                                }
                            }
                        }
                    }
                }
            },
        }
    }
    pub open spec fn classify_unused_directory_spec(
        evidence: SubjectEvidence,
        rates: ResolvedRates,
        days: i128,
    ) -> Classification {
        let Some(evidence_edition) = evidence.edition else {
            return Classification::NotAssessed(NotAssessedReason::MissingDirectoryEdition);
        };
        match evidence.active_dependencies {
            None => Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
            Some(dependencies) => {
                if dependencies > 0 {
                    Classification::NotEligible
                } else {
                    match rates.directory_fee {
                        None => Classification::NotAssessed(NotAssessedReason::MissingDirectoryFee),
                        Some(directory_rate) => {
                            if directory_rate.edition != evidence_edition {
                                Classification::NotAssessed(NotAssessedReason::DirectoryEditionMismatch)
                            } else {
                                let fee = directory_rate.fee_per_month;
                                if fee < 0 {
                                    Classification::NotAssessed(NotAssessedReason::InvalidRate)
                                } else if !threshold_met_spec(days) {
                                    Classification::BelowThreshold { unused_days: days }
                                } else if fee <= 0 {
                                    Classification::BelowThreshold { unused_days: days }
                                } else if evidence.retention_locked {
                                    Classification::Priced {
                                        monthly_savings: fee,
                                        remediation: None,
                                    }
                                } else {
                                    Classification::Priced {
                                        monthly_savings: fee,
                                        remediation: Some(remediation_for_spec(CheckId::UnusedDirectory)),
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    pub closed spec fn classify_spec(
        check: CheckId,
        evidence: SubjectEvidence,
        rates: ResolvedRates,
    ) -> Classification {
        let result = if !check_accepts_kind_spec(check, evidence.kind) {
            Classification::NotEligible
        } else if evidence.evidence_reference.is_none() || evidence.period.is_none() {
            Classification::NotAssessed(NotAssessedReason::MissingEvidenceIdentity)
        } else {
            match check {
                CheckId::IdleWorkspace => match evidence.workspace_state {
                    WorkspaceState::Unknown => Classification::NotAssessed(
                        NotAssessedReason::WorkspaceStateUnknown,
                    ),
                    WorkspaceState::Running => Classification::NotEligible,
                    WorkspaceState::Stopped => match evidence.unused_days {
                        None => Classification::NotAssessed(
                            NotAssessedReason::MissingObservationInterval,
                        ),
                        Some(days) => {
                            if days < 0 || !quantities_valid_spec(CheckId::IdleWorkspace, evidence) {
                                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                            } else {
                                classify_idle_workspace_spec(evidence, rates, days)
                            }
                        }
                    },
                },
                CheckId::UnusedDirectory => {
                    if evidence.edition.is_none() {
                        Classification::NotAssessed(NotAssessedReason::MissingDirectoryEdition)
                    } else if evidence.scope == DependencyScope::Unknown {
                        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
                    } else {
                        match evidence.directory_state {
                            DirectoryState::Unknown => Classification::NotAssessed(
                                NotAssessedReason::DirectoryStateUnknown,
                            ),
                            DirectoryState::Deleted => Classification::NotEligible,
                            DirectoryState::Active => match evidence.unused_days {
                                None => Classification::NotAssessed(
                                    NotAssessedReason::MissingObservationInterval,
                                ),
                                Some(days) => {
                                    if days < 0
                                        || !quantities_valid_spec(CheckId::UnusedDirectory, evidence)
                                    {
                                        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                                    } else {
                                        classify_unused_directory_spec(evidence, rates, days)
                                    }
                                }
                            },
                        }
                    }
                }
            }
        };
        if matches!(result, Classification::Priced { .. }) {
            match pricing_evidence_reason(check, evidence, rates) {
                Some(reason) => Classification::NotAssessed(reason),
                None => result,
            }
        } else {
            result
        }
    }

    pub open spec fn pricing_evidence_reason(
        check: CheckId,
        evidence: SubjectEvidence,
        rates: ResolvedRates,
    ) -> Option<NotAssessedReason> {
        let Some(scope) = evidence.pricing_scope else {
            return Some(NotAssessedReason::MissingPricingScope);
        };
        if scope == [0; 32] {
            return Some(NotAssessedReason::MissingPricingScope);
        }
        let Some(as_of) = evidence.pricing_as_of else {
            return Some(NotAssessedReason::MissingPricingDate);
        };
        let Some(identity) = evidence.evidence_reference else {
            return Some(NotAssessedReason::MissingEvidenceIdentity);
        };
        if identity == [0; 32] {
            return Some(NotAssessedReason::MissingEvidenceIdentity);
        }
        let Some(period) = evidence.period else {
            return Some(NotAssessedReason::MissingEvidenceIdentity);
        };
        let Some(pricing) = rates.pricing_evidence else {
            return Some(NotAssessedReason::PriceQuoteUnresolved);
        };
        match check {
            CheckId::IdleWorkspace => {
                let Some(hours) = pricing.unused_hours else {
                    return Some(NotAssessedReason::MissingProvenQuantity);
                };
                let Some(quote) = pricing.workspace_hourly_rate else {
                    return Some(NotAssessedReason::PriceQuoteUnresolved);
                };
                if let Some(reason) = validate_quantity(hours, ProvenQuantityUnit::BundleHours, identity, period, scope) {
                    return Some(reason);
                }
                if let Some(reason) = validate_quote(quote, PriceUnit::BundleHour, PriceService::WorkSpaces, as_of, scope, period) {
                    return Some(reason);
                }
                if Some(hours.amount) != rates.unused_bundle_hours
                    || Some(quote.amount_micros) != rates.rate_per_hour_month {
                    return Some(NotAssessedReason::PricingEvidenceMismatch);
                }
                None
            },
            CheckId::UnusedDirectory => {
                let Some(count) = pricing.directory_count else {
                    return Some(NotAssessedReason::MissingProvenQuantity);
                };
                let Some(quote) = pricing.directory_monthly_rate else {
                    return Some(NotAssessedReason::PriceQuoteUnresolved);
                };
                if let Some(reason) = validate_quantity(count, ProvenQuantityUnit::DirectoryCount, identity, period, scope) {
                    return Some(reason);
                }
                if let Some(reason) = validate_quote(quote, PriceUnit::DirectoryMonth, PriceService::DirectoryService, as_of, scope, period) {
                    return Some(reason);
                }
                let Some(directory_rate) = rates.directory_fee else {
                    return Some(NotAssessedReason::MissingDirectoryFee);
                };
            if count.amount != 1 || quote.amount_micros != directory_rate.fee_per_month
                || directory_rate.edition != evidence.edition.unwrap_or(DirectoryEdition::MicrosoftAd)
                || quote.directory_edition != evidence.edition {
                    return Some(NotAssessedReason::PricingEvidenceMismatch);
                }
                None
            }
        }
    }

    pub open spec fn validate_quantity(
        quantity: ProvenQuantity,
        expected_unit: ProvenQuantityUnit,
        identity: [u8; 32],
        period: u64,
        scope: [u8; 32],
    ) -> Option<NotAssessedReason> {
        if quantity.amount < 0 || quantity.unit != expected_unit {
            Some(NotAssessedReason::PricingEvidenceMismatch)
        } else if quantity.evidence_reference != identity || quantity.period != period {
            Some(NotAssessedReason::PricingEvidenceMismatch)
        } else if quantity.scope != scope {
            Some(NotAssessedReason::UnboundPriceScope)
        } else { None }
    }

    pub open spec fn fully_proven_spec() -> ResolvedRates {
        ResolvedRates {
            unused_bundle_hours: Some(40),
            rate_per_hour_month: Some(25),
            directory_fee: Some(DirectoryRate { edition: DirectoryEdition::MicrosoftAd, fee_per_month: 1500 }),
            pricing_evidence: Some(proof_pricing_evidence(40, 25, 1500, [7; 32], 1, [9; 32])),
        }
    }

    pub open spec fn proof_price_date(day: i128) -> PriceDate {
        PriceDate { day }
    }

    pub open spec fn proof_price_quote(
        amount_micros: i128,
        unit: PriceUnit,
        service: PriceService,
        assessment_date: PriceDate,
        scope: [u8; 32],
        period: u64,
    ) -> PriceQuote {
        PriceQuote {
            amount_micros,
            currency: *b"USD",
            unit,
            service,
            source_document_sha256: [3; 32],
            source_date: PriceDate { day: 110 },
            effective_date: PriceDate { day: 100 },
            assessment_date,
            scope,
            source_offer_ordinal: 0,
            source_rate_ordinal: 0,
            period,
            directory_edition: None,
        }
    }

    pub open spec fn proof_pricing_evidence(
        hours: i128,
        hourly: i128,
        fee: i128,
        identity: [u8; 32],
        period: u64,
        scope: [u8; 32],
    ) -> PricingEvidence {
        PricingEvidence {
            unused_hours: Some(ProvenQuantity {
                amount: hours,
                unit: ProvenQuantityUnit::BundleHours,
                evidence_reference: identity,
                period,
                scope,
            }),
            workspace_hourly_rate: Some(proof_price_quote(hourly, PriceUnit::BundleHour, PriceService::WorkSpaces, proof_price_date(120), scope, period)),
            directory_count: Some(ProvenQuantity {
                amount: 1,
                unit: ProvenQuantityUnit::DirectoryCount,
                evidence_reference: identity,
                period,
                scope,
            }),
            directory_monthly_rate: Some(proof_price_quote(fee, PriceUnit::DirectoryMonth, PriceService::DirectoryService, proof_price_date(120), scope, period)),
        }
    }

    pub open spec fn valid_price_quote(quote: PriceQuote) -> bool {
        quote.source_document_sha256 != [0; 32]
            && quote.source_date.day >= 0 && quote.effective_date.day >= 0
            && quote.assessment_date.day >= 0
            && price_quote_matches_bound_source(quote, quote.source_document_sha256,
                quote.source_offer_ordinal, quote.source_rate_ordinal)
    }

    pub open spec fn price_quote_matches_bound_source(
        quote: PriceQuote,
        digest: [u8; 32],
        offer: u32,
        rate: u32,
    ) -> bool {
        quote.source_document_sha256 == digest
            && quote.source_offer_ordinal == offer
            && quote.source_rate_ordinal == rate
    }

    pub open spec fn quote_service_matches(check: CheckId, quote: PriceQuote) -> bool {
        match check {
            CheckId::IdleWorkspace => quote.service == PriceService::WorkSpaces,
            CheckId::UnusedDirectory => quote.service == PriceService::DirectoryService,
        }
    }
    pub open spec fn validate_quote(
        quote: PriceQuote,
        expected_unit: PriceUnit,
        expected_service: PriceService,
        as_of: PriceDate,
        scope: [u8; 32],
        period: u64,
    ) -> Option<NotAssessedReason> {
        if quote.amount_micros < 0 || !valid_price_quote(quote) {
            Some(NotAssessedReason::PricingEvidenceMismatch)
        } else if quote.currency != *b"USD" {
            Some(NotAssessedReason::WrongPriceCurrency)
        } else if quote.unit != expected_unit || quote.service != expected_service {
            Some(NotAssessedReason::WrongPriceUnit)
        } else if quote.assessment_date != as_of {
            Some(NotAssessedReason::StalePriceQuote)
        } else if quote.effective_date.day > as_of.day
            || as_of.day.saturating_sub(quote.effective_date.day) > 30
        {
            Some(NotAssessedReason::StalePriceQuote)
        } else if quote.source_date.day > as_of.day
            || as_of.day.saturating_sub(quote.source_date.day) > 30
        {
            Some(NotAssessedReason::StalePriceQuote)
        } else if quote.scope != scope || quote.period != period {
            Some(NotAssessedReason::UnboundPriceScope)
        } else { None }
    }

    pub open spec fn priced_implies_window_met(
        check: CheckId,
        evidence: SubjectEvidence,
        rates: ResolvedRates,
    ) -> bool {
        match classify_spec(check, evidence, rates) {
            Classification::Priced { .. } => match evidence.unused_days {
                Some(days) => days as int >= idle_threshold(),
                None => false,
            },
            _ => true,
        }
    }
    pub open spec fn priced_savings_positive(
        check: CheckId,
        evidence: SubjectEvidence,
        rates: ResolvedRates,
    ) -> bool {
        match classify_spec(check, evidence, rates) {
            Classification::Priced { monthly_savings, .. } => monthly_savings > 0,
            _ => true,
        }
    }
    pub open spec fn retention_blocks_guidance(
        check: CheckId,
        evidence: SubjectEvidence,
        rates: ResolvedRates,
    ) -> bool {
        match classify_spec(check, evidence, rates) {
            Classification::Priced { remediation, .. } => match remediation {
                None => true,
                Some(_) => !evidence.retention_locked,
            },
            _ => true,
        }
    }
}

#[cfg(inventory_verus)]
pub mod verus_defs {
    pub use super::*;
}

#[cfg_attr(flux, flux::sig(fn(days: i128) -> bool{v: v == (days >= 30)}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(threshold_met_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == threshold_met_spec(days)))]
pub fn threshold_met(days: i128) -> bool {
    flux_core::threshold_met(days)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(quantities_valid_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == quantities_valid_spec(check, evidence)))]
pub fn quantities_valid(check: CheckId, evidence: SubjectEvidence) -> bool {
    let days_valid = match evidence.unused_days {
        Some(days) => days >= 0,
        None => true,
    };
    let dependencies_valid = match check {
        CheckId::IdleWorkspace => true,
        CheckId::UnusedDirectory => match evidence.active_dependencies {
            Some(dependencies) => dependencies >= 0,
            None => true,
        },
    };
    days_valid && dependencies_valid
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(check_accepts_kind_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == check_accepts_kind_spec(check, kind)))]
pub fn check_accepts_kind(check: CheckId, kind: SubjectKind) -> bool {
    match (check, kind) {
        (CheckId::IdleWorkspace, SubjectKind::Workspace)
        | (CheckId::UnusedDirectory, SubjectKind::Directory) => true,
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(remediation_for_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == remediation_for_spec(check)))]
pub fn remediation_for(check: CheckId) -> Remediation {
    match check {
        CheckId::IdleWorkspace => Remediation::StopWorkspace,
        CheckId::UnusedDirectory => Remediation::DeleteDirectory,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(checked_mul_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == checked_mul_spec(left, right)))]
fn checked_mul(left: i128, right: i128) -> Option<i128> {
    flux_core::checked_mul(left, right)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(evidence: SubjectEvidence, rates: ResolvedRates, days: i128) -> Classification))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(classify_idle_workspace_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_idle_workspace_spec(evidence, rates, days)))]
pub fn classify_idle_workspace(
    evidence: SubjectEvidence,
    rates: ResolvedRates,
    days: i128,
) -> Classification {
    let (hours, rate) =
        match flux_core::workspace_rate_state(rates.unused_bundle_hours, rates.rate_per_hour_month)
        {
            0 => return Classification::NotAssessed(NotAssessedReason::MissingUnusedHours),
            1 => return Classification::NotAssessed(NotAssessedReason::MissingHourRate),
            2 => return Classification::NotAssessed(NotAssessedReason::InvalidRate),
            3 => match (rates.unused_bundle_hours, rates.rate_per_hour_month) {
                (Some(hours), Some(rate)) => (hours, rate),
                _ => return Classification::NotAssessed(NotAssessedReason::PriceQuoteUnresolved),
            },
            _ => return Classification::NotAssessed(NotAssessedReason::InvalidRate),
        };
    if !threshold_met(days) {
        return Classification::BelowThreshold { unused_days: days };
    }
    let savings = match checked_mul(hours, rate) {
        Some(total) => total,
        None => return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    };
    if savings <= 0 {
        return Classification::BelowThreshold { unused_days: days };
    }
    let remediation = if evidence.retention_locked {
        None
    } else {
        Some(remediation_for(CheckId::IdleWorkspace))
    };
    Classification::Priced {
        monthly_savings: savings,
        remediation,
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(evidence: SubjectEvidence, rates: ResolvedRates, days: i128) -> Classification))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(classify_unused_directory_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_unused_directory_spec(evidence, rates, days)))]
pub fn classify_unused_directory(
    evidence: SubjectEvidence,
    rates: ResolvedRates,
    days: i128,
) -> Classification {
    let Some(evidence_edition) = evidence.edition else {
        return Classification::NotAssessed(NotAssessedReason::MissingDirectoryEdition);
    };
    let dependencies = match flux_core::directory_dependency_state(evidence.active_dependencies) {
        0 => return Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
        1 | 3 => evidence.active_dependencies.unwrap_or(0),
        2 => return Classification::NotEligible,
        _ => return Classification::NotAssessed(NotAssessedReason::ConflictingEvidence),
    };
    let Some(directory_rate) = rates.directory_fee else {
        return Classification::NotAssessed(NotAssessedReason::MissingDirectoryFee);
    };
    let edition_matches = directory_rate.edition == evidence_edition;
    if !edition_matches {
        return Classification::NotAssessed(NotAssessedReason::DirectoryEditionMismatch);
    }
    let fee = directory_rate.fee_per_month;
    if !flux_core::directory_fee_admissible(fee) {
        return Classification::NotAssessed(NotAssessedReason::InvalidRate);
    }
    if !flux_core::directory_priceable(days, fee, dependencies, edition_matches) {
        return Classification::BelowThreshold { unused_days: days };
    }
    let remediation = if evidence.retention_locked {
        None
    } else {
        Some(remediation_for(CheckId::UnusedDirectory))
    };
    Classification::Priced {
        monthly_savings: fee,
        remediation,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(check, evidence, rates)))]
pub fn classify(check: CheckId, evidence: SubjectEvidence, rates: ResolvedRates) -> Classification {
    if !check_accepts_kind(check, evidence.kind) {
        return Classification::NotEligible;
    }
    if evidence.evidence_reference.is_none() || evidence.period.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingEvidenceIdentity);
    }
    let classification = match check {
        CheckId::IdleWorkspace => match evidence.workspace_state {
            WorkspaceState::Unknown => {
                Classification::NotAssessed(NotAssessedReason::WorkspaceStateUnknown)
            }
            WorkspaceState::Running => Classification::NotEligible,
            WorkspaceState::Stopped => match evidence.unused_days {
                None => Classification::NotAssessed(NotAssessedReason::MissingObservationInterval),
                Some(days) => {
                    if days < 0 || !quantities_valid(CheckId::IdleWorkspace, evidence) {
                        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                    } else {
                        classify_idle_workspace(evidence, rates, days)
                    }
                }
            },
        },
        CheckId::UnusedDirectory => {
            if evidence.edition.is_none() {
                return Classification::NotAssessed(NotAssessedReason::MissingDirectoryEdition);
            }
            if evidence.scope == DependencyScope::Unknown {
                return Classification::NotAssessed(NotAssessedReason::MissingDependencyScope);
            }
            match evidence.directory_state {
                DirectoryState::Unknown => {
                    Classification::NotAssessed(NotAssessedReason::DirectoryStateUnknown)
                }
                DirectoryState::Deleted => Classification::NotEligible,
                DirectoryState::Active => match evidence.unused_days {
                    None => {
                        Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
                    }
                    Some(days) => {
                        if days < 0 || !quantities_valid(CheckId::UnusedDirectory, evidence) {
                            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                        } else {
                            classify_unused_directory(evidence, rates, days)
                        }
                    }
                },
            }
        }
    };
    if matches!(classification, Classification::Priced { .. }) {
        return match pricing_evidence_reason(check, evidence, rates) {
            Some(reason) => Classification::NotAssessed(reason),
            None => classification,
        };
    }
    classification
}

fn pricing_evidence_reason(
    check: CheckId,
    evidence: SubjectEvidence,
    rates: ResolvedRates,
) -> Option<NotAssessedReason> {
    let Some(scope) = evidence.pricing_scope else {
        return Some(NotAssessedReason::MissingPricingScope);
    };
    if scope == [0; 32] {
        return Some(NotAssessedReason::MissingPricingScope);
    }
    let Some(as_of) = evidence.pricing_as_of else {
        return Some(NotAssessedReason::MissingPricingDate);
    };
    let Some(identity) = evidence.evidence_reference else {
        return Some(NotAssessedReason::MissingEvidenceIdentity);
    };
    if identity == [0; 32] {
        return Some(NotAssessedReason::MissingEvidenceIdentity);
    }
    let Some(period) = evidence.period else {
        return Some(NotAssessedReason::MissingEvidenceIdentity);
    };
    let Some(pricing) = rates.pricing_evidence else {
        return Some(NotAssessedReason::PriceQuoteUnresolved);
    };
    match check {
        CheckId::IdleWorkspace => {
            let Some(quantity) = pricing.unused_hours else {
                return Some(NotAssessedReason::MissingProvenQuantity);
            };
            let Some(quote) = pricing.workspace_hourly_rate else {
                return Some(NotAssessedReason::PriceQuoteUnresolved);
            };
            if let Some(reason) = validate_quantity(
                quantity,
                ProvenQuantityUnit::BundleHours,
                identity,
                period,
                scope,
            ) {
                return Some(reason);
            }
            if let Some(reason) = validate_quote(
                quote,
                PriceUnit::BundleHour,
                PriceService::WorkSpaces,
                as_of,
                scope,
                period,
            ) {
                return Some(reason);
            }
            if Some(quantity.amount) != rates.unused_bundle_hours
                || Some(quote.amount_micros) != rates.rate_per_hour_month
            {
                return Some(NotAssessedReason::PricingEvidenceMismatch);
            }
            None
        }
        CheckId::UnusedDirectory => {
            let Some(quantity) = pricing.directory_count else {
                return Some(NotAssessedReason::MissingProvenQuantity);
            };
            let Some(quote) = pricing.directory_monthly_rate else {
                return Some(NotAssessedReason::PriceQuoteUnresolved);
            };
            if let Some(reason) = validate_quantity(
                quantity,
                ProvenQuantityUnit::DirectoryCount,
                identity,
                period,
                scope,
            ) {
                return Some(reason);
            }
            if let Some(reason) = validate_quote(
                quote,
                PriceUnit::DirectoryMonth,
                PriceService::DirectoryService,
                as_of,
                scope,
                period,
            ) {
                return Some(reason);
            }
            let Some(rate) = rates.directory_fee else {
                return Some(NotAssessedReason::MissingDirectoryFee);
            };
            if quantity.amount != 1
                || quote.amount_micros != rate.fee_per_month
                || Some(rate.edition) != evidence.edition
                || quote.directory_edition != evidence.edition
            {
                return Some(NotAssessedReason::PricingEvidenceMismatch);
            }
            None
        }
    }
}

fn validate_quantity(
    quantity: ProvenQuantity,
    expected_unit: ProvenQuantityUnit,
    identity: [u8; 32],
    period: u64,
    scope: [u8; 32],
) -> Option<NotAssessedReason> {
    if quantity.amount < 0
        || quantity.unit != expected_unit
        || quantity.evidence_reference != identity
        || quantity.period != period
    {
        Some(NotAssessedReason::PricingEvidenceMismatch)
    } else if quantity.scope != scope {
        Some(NotAssessedReason::UnboundPriceScope)
    } else {
        None
    }
}

fn validate_quote(
    quote: PriceQuote,
    expected_unit: PriceUnit,
    expected_service: PriceService,
    as_of: PriceDate,
    scope: [u8; 32],
    period: u64,
) -> Option<NotAssessedReason> {
    if quote.amount_micros < 0 || quote.source_document_sha256 == [0; 32] {
        Some(NotAssessedReason::PricingEvidenceMismatch)
    } else if quote.currency != *b"USD" {
        Some(NotAssessedReason::WrongPriceCurrency)
    } else if quote.unit != expected_unit || quote.service != expected_service {
        Some(NotAssessedReason::WrongPriceUnit)
    } else if quote.assessment_date != as_of {
        Some(NotAssessedReason::StalePriceQuote)
    } else if quote.effective_date.day > as_of.day
        || as_of
            .day
            .checked_sub(quote.effective_date.day)
            .is_none_or(|age| age > 30)
    {
        Some(NotAssessedReason::StalePriceQuote)
    } else if quote.source_date.day > as_of.day
        || as_of
            .day
            .checked_sub(quote.source_date.day)
            .is_none_or(|age| age > 30)
    {
        Some(NotAssessedReason::StalePriceQuote)
    } else if quote.scope != scope || quote.period != period {
        Some(NotAssessedReason::UnboundPriceScope)
    } else {
        None
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
impl CheckId {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result@ == match *self {
            CheckId::IdleWorkspace => "wother04.idle_workspace"@,
            CheckId::UnusedDirectory => "wother04.unused_directory"@,
        },
    ))]
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::IdleWorkspace => "wother04.idle_workspace",
            CheckId::UnusedDirectory => "wother04.unused_directory",
        }
    }
}

#[cfg(not(inventory_verus))]
impl CheckId {
    #[cfg(not(inventory_verus))]
    pub const fn eligible_kind(&self) -> &'static str {
        match self {
            CheckId::IdleWorkspace => "AWS::WorkSpaces::Workspace",
            CheckId::UnusedDirectory => "AWS::DirectoryService",
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckSpec {
    pub id: CheckId,
    pub eligible_kind: &'static str,
    pub aws_source: &'static str,
    pub quantity_unit: &'static str,
    pub evidenced_signal: &'static str,
    pub unused_days_threshold: i128,
    pub lookback_days: i128,
    pub exclusions: &'static str,
    pub remediation: Remediation,
}
#[cfg(not(inventory_verus))]
const IDLE_WORKSPACE_SPEC: CheckSpec = CheckSpec {
    id: CheckId::IdleWorkspace,
    eligible_kind: "AWS::WorkSpaces::Workspace",
    aws_source: "workspaces:DescribeWorkspaces state and LastKnownUserConnectionTimestamp",
    quantity_unit: "USD-micros per bundle-hour",
    evidenced_signal: "state=stopped plus observed unused_days",
    unused_days_threshold: 30,
    lookback_days: 30,
    exclusions: "state=running, unknown state or missing observation interval",
    remediation: Remediation::StopWorkspace,
};
#[cfg(not(inventory_verus))]
const UNUSED_DIRECTORY_SPEC: CheckSpec = CheckSpec {
    id: CheckId::UnusedDirectory,
    eligible_kind: "AWS::DirectoryService::MicrosoftAD|SimpleAD|ADConnector",
    aws_source: "ds:DescribeDirectories state and directory-scope dependency count",
    quantity_unit: "USD-micros per directory-month",
    evidenced_signal: "state=active, observed unused_days with no active in-scope dependency",
    unused_days_threshold: 30,
    lookback_days: 30,
    exclusions: "deleted directory, unknown state, active in-scope dependency, missing observation interval or dependency scope",
    remediation: Remediation::DeleteDirectory,
};
#[cfg(not(inventory_verus))]
pub const CHECK_TABLE: [CheckSpec; 2] = [IDLE_WORKSPACE_SPEC, UNUSED_DIRECTORY_SPEC];
#[cfg(not(inventory_verus))]
pub const fn spec_for(check: CheckId) -> CheckSpec {
    match check {
        CheckId::IdleWorkspace => IDLE_WORKSPACE_SPEC,
        CheckId::UnusedDirectory => UNUSED_DIRECTORY_SPEC,
    }
}
#[cfg(not(inventory_verus))]
pub const IDLE_THRESHOLD_DAYS: i128 = 30;
#[cfg(not(inventory_verus))]
pub const LOOKBACK_DAYS: i128 = 30;

#[cfg(not(inventory_verus))]
pub const MAX_EVIDENCE_ROWS: usize = 1024;
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assessment<'a> {
    pub subject: &'a str,
    pub kind: SubjectKind,
    pub evidence_reference: Option<[u8; 32]>,
    pub period: Option<u64>,
    pub check: CheckId,
    pub edition: Option<DirectoryEdition>,
    pub classification: Classification,
}
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsumerError {
    TooManyRows,
    AllocationFailed,
}
#[cfg(not(inventory_verus))]
fn push_assessment<'a>(
    out: &mut Vec<Assessment<'a>>,
    subject: &'a str,
    evidence: SubjectEvidence,
    check: CheckId,
    classification: Classification,
) -> Result<(), ConsumerError> {
    out.try_reserve(1)
        .map_err(|_| ConsumerError::AllocationFailed)?;
    out.push(Assessment {
        subject,
        kind: evidence.kind,
        evidence_reference: evidence.evidence_reference,
        period: evidence.period,
        check,
        edition: evidence.edition,
        classification,
    });
    Ok(())
}
#[cfg(not(inventory_verus))]
pub fn assess_other<'a>(
    rows: &[(&'a str, SubjectEvidence)],
    rates: ResolvedRates,
) -> Result<Vec<Assessment<'a>>, ConsumerError> {
    if rows.len() > MAX_EVIDENCE_ROWS {
        return Err(ConsumerError::TooManyRows);
    }
    let capacity = rows.len();
    let mut out = Vec::new();
    out.try_reserve_exact(capacity)
        .map_err(|_| ConsumerError::AllocationFailed)?;
    for (index, &(subject, evidence)) in rows.iter().enumerate() {
        if rows.get(..index).is_some_and(|earlier| {
            earlier
                .iter()
                .any(|&(seen, previous)| seen == subject && previous.kind == evidence.kind)
        }) {
            continue;
        }
        let conflicting = rows.iter().any(|&(seen, other)| {
            seen == subject && other.kind == evidence.kind && other != evidence
        });
        for spec in CHECK_TABLE {
            if !check_accepts_kind(spec.id, evidence.kind) {
                continue;
            }
            let classification = if conflicting {
                Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
            } else {
                classify(spec.id, evidence, rates)
            };
            push_assessment(&mut out, subject, evidence, spec.id, classification)?;
        }
    }
    Ok(out)
}

#[cfg(not(inventory_verus))]
mod savings {
    use super::{Assessment, CheckId, Classification, DirectoryEdition};
    use crate::evidence::fact::{AmountBasis, Eligibility, ResourceScope};
    use crate::evidence::view::{AssessmentView, FindingView};
    use crate::report::csv::savings::{
        BillingPeriod, SavingsProjectionError, SavingsRecommendationInput, encode_savings_csv,
    };
    use crate::report::redaction::ShareSafeReport;

    pub const EVIDENCE_SOURCE: &[u8] = b"workspaces-describe-directory-scope";
    const RULE_ID_WORKSPACE: &[u8] = b"wother04.idle_workspace";
    const RULE_ID_DIRECTORY: &[u8] = b"wother04.unused_directory";

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct BatchReport<'a> {
        pub assessments: Vec<Assessment<'a>>,
        pub csv: String,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct BatchReportAmount<'a> {
        pub subject: &'a str,
        pub kind: super::SubjectKind,
        pub amount: &'a str,
        pub currency: &'a str,
        pub period: BillingPeriod,
    }

    #[derive(Debug, PartialEq, Eq)]
    pub enum ProjectionError {
        NotPriced,
        UnboundFinding,
        UnprovenAmount,
        AmountTooLarge,
        SavingsOutput(SavingsProjectionError),
        Consumer(super::ConsumerError),
        AllocationFailed,
    }

    /// Assess a bounded input batch and encode every independently bound priced
    /// finding into one savings report; any missing or ambiguous finding aborts.
    pub fn assess_other_csv<'view, 'data>(
        rows: &[(&'data str, super::SubjectEvidence)],
        rates: super::ResolvedRates,
        view: &'view AssessmentView<'data>,
        safe: &ShareSafeReport,
        amounts: &[BatchReportAmount<'data>],
    ) -> Result<BatchReport<'data>, ProjectionError>
    where
        'view: 'data,
    {
        let assessments = super::assess_other(rows, rates).map_err(ProjectionError::Consumer)?;
        let recommendations = assessments
            .iter()
            .filter(|assessment| matches!(assessment.classification, Classification::Priced { .. }))
            .try_fold(Vec::new(), |mut recommendations, assessment| {
                let monthly_savings = match assessment.classification {
                    Classification::Priced {
                        monthly_savings, ..
                    } => monthly_savings,
                    _ => return Ok(recommendations),
                };
                if monthly_savings <= 0 {
                    return Err(ProjectionError::NotPriced);
                }
                let amount_micros =
                    u64::try_from(monthly_savings).map_err(|_| ProjectionError::AmountTooLarge)?;
                let mut matching = amounts.iter().filter(|entry| {
                    entry.subject == assessment.subject && entry.kind == assessment.kind
                });
                let amount = matching.next().ok_or(ProjectionError::UnprovenAmount)?;
                if matching.next().is_some()
                    || amount_to_micros(amount.amount) != Some(amount_micros)
                {
                    return Err(ProjectionError::UnprovenAmount);
                }
                if amount.currency != "USD" || amount.period != BillingPeriod::Monthly {
                    return Err(ProjectionError::UnprovenAmount);
                }
                let mut findings = view
                    .findings()
                    .filter(|candidate| finding_matches(candidate, assessment, amount_micros));
                let finding = findings.next().ok_or(ProjectionError::UnboundFinding)?;
                if findings.next().is_some() {
                    return Err(ProjectionError::UnboundFinding);
                }
                let recommendation = SavingsRecommendationInput::new(
                    finding,
                    Some(amount.amount),
                    amount.currency,
                    amount.period,
                )
                .map_err(|_| ProjectionError::UnprovenAmount)?;
                recommendations
                    .try_reserve(1)
                    .map_err(|_| ProjectionError::AllocationFailed)?;
                recommendations.push(recommendation);
                Ok(recommendations)
            })?;
        let csv = encode_savings_csv(view, safe, &recommendations)
            .map_err(ProjectionError::SavingsOutput)?;
        Ok(BatchReport { assessments, csv })
    }

    pub fn project_assessment_csv<'view, 'data>(
        assessment: &Assessment<'_>,
        view: &'view AssessmentView<'data>,
        safe: &ShareSafeReport,
        amount: &'data str,
    ) -> Result<String, ProjectionError>
    where
        'view: 'data,
    {
        let Classification::Priced {
            monthly_savings, ..
        } = assessment.classification
        else {
            return Err(ProjectionError::NotPriced);
        };
        if monthly_savings <= 0 {
            return Err(ProjectionError::NotPriced);
        }
        let amount_micros =
            u64::try_from(monthly_savings).map_err(|_| ProjectionError::AmountTooLarge)?;
        if amount_to_micros(amount) != Some(amount_micros) {
            return Err(ProjectionError::UnprovenAmount);
        }
        let mut findings = view
            .findings()
            .filter(|candidate| finding_matches(candidate, assessment, amount_micros));
        let finding_view = findings.next().ok_or(ProjectionError::UnboundFinding)?;
        if findings.next().is_some() {
            return Err(ProjectionError::UnboundFinding);
        }
        let recommendation = SavingsRecommendationInput::new(
            finding_view,
            Some(amount),
            "USD",
            BillingPeriod::Monthly,
        )
        .map_err(ProjectionError::SavingsOutput)?;
        encode_savings_csv(view, safe, &[recommendation]).map_err(ProjectionError::SavingsOutput)
    }

    fn finding_matches(
        finding: &FindingView<'_>,
        assessment: &Assessment<'_>,
        amount_micros: u64,
    ) -> bool {
        let expected_rule = match assessment.check {
            CheckId::IdleWorkspace => RULE_ID_WORKSPACE,
            CheckId::UnusedDirectory => RULE_ID_DIRECTORY,
        };
        let item = finding.finding();
        let context = item.selected_context();
        let expected_kind = check_accepts_kind(assessment.check, assessment.kind)
            && resource_kind_matches(assessment, finding.resource().kind.as_str());
        expected_kind
            && finding.coverage_class() == crate::evidence::fact::CoverageClass::Fresh
            && item.rule_id() == expected_rule
            && item.subject_key() == assessment.subject.as_bytes()
            && item.evidence_source() == EVIDENCE_SOURCE
            && context.eligibility() == Eligibility::Eligible
            && (assessment.check == CheckId::IdleWorkspace
                || matches!(context.scope(), ResourceScope::Known(_)))
            && finding.resource().id.as_str() == assessment.subject
            && matches!(
                finding.amount_basis(),
                AmountBasis::Gross { usd_micros } if usd_micros == amount_micros
            )
            && assessment.evidence_reference.as_ref()
                == Some(item.selected_provenance().evidence_reference().as_bytes())
            && assessment.period == Some(item.period())
    }

    fn resource_kind_matches(assessment: &Assessment<'_>, kind: &str) -> bool {
        match assessment.check {
            CheckId::IdleWorkspace => kind == "AWS::WorkSpaces::Workspace",
            CheckId::UnusedDirectory => match assessment.edition {
                Some(DirectoryEdition::MicrosoftAd) => kind == "AWS::DirectoryService::MicrosoftAD",
                Some(DirectoryEdition::SimpleAd) => kind == "AWS::DirectoryService::SimpleAD",
                Some(DirectoryEdition::AdConnector) => kind == "AWS::DirectoryService::ADConnector",
                None => false,
            },
        }
    }

    /// Convert an exact decimal dollar amount to USD-micros without rounding.
    /// Fractional digits beyond the sixth must be zero.
    fn amount_to_micros(amount: &str) -> Option<u64> {
        let (whole, fraction) = amount.split_once('.')?;
        if whole.is_empty()
            || fraction.is_empty()
            || amount.len() > crate::report::csv::savings::MAX_SAVINGS_AMOUNT_BYTES
        {
            return None;
        }
        let dollars = whole.bytes().try_fold(0u64, |total, byte| {
            let digit = byte.checked_sub(b'0')?;
            if digit > 9 {
                return None;
            }
            total.checked_mul(10)?.checked_add(u64::from(digit))
        })?;
        let mut fraction_micros = 0u64;
        for (index, byte) in fraction.bytes().enumerate() {
            let digit = byte.checked_sub(b'0')?;
            if digit > 9 || (index >= 6 && digit != 0) {
                return None;
            }
            if index < 6 {
                fraction_micros = fraction_micros
                    .checked_mul(10)?
                    .checked_add(u64::from(digit))?;
            }
        }
        for _ in fraction.len().min(6)..6 {
            fraction_micros = fraction_micros.checked_mul(10)?;
        }
        dollars.checked_mul(1_000_000)?.checked_add(fraction_micros)
    }
}

#[cfg(not(inventory_verus))]
pub use savings::{
    BatchReport, BatchReportAmount, EVIDENCE_SOURCE, ProjectionError, assess_other_csv,
    project_assessment_csv,
};

#[cfg(test)]
mod tests;
