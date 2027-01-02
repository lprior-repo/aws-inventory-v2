#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "wother04/flux_core.rs"]
mod flux_core;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, derive(Structural))]
pub enum CheckId {
    IdleWorkspace,
    UnusedDirectory,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, derive(Structural))]
pub enum SubjectKind {
    Workspace,
    Directory,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, derive(Structural))]
pub enum WorkspaceState {
    Stopped,
    Running,
    Unknown,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, derive(Structural))]
pub enum DirectoryState {
    Active,
    Deleted,
    Unknown,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, derive(Structural))]
pub enum DirectoryEdition {
    MicrosoftAd,
    SimpleAd,
    AdConnector,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, derive(Structural))]
pub enum DependencyScope {
    DirectoryScope,
    Unknown,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, derive(Structural))]
pub struct WorkspaceSessionEvidence {
    pub complete_daily_periods: i128,
    pub connection_attempts: i128,
    pub connection_successes: i128,
    pub owner_standby: Option<bool>,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, derive(Structural))]
pub enum Remediation {
    StopWorkspace,
    DeleteDirectory,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubjectEvidence {
    pub kind: SubjectKind,
    pub billed_workspace_hours: Option<i128>,
    pub evidence_reference: Option<[u8; 32]>,
    pub period: Option<u64>,
    pub pricing_scope: Option<[u8; 32]>,
    pub pricing_as_of: Option<PriceDate>,
    pub workspace_state: WorkspaceState,
    pub workspace_sessions: Option<WorkspaceSessionEvidence>,
    pub directory_state: DirectoryState,
    pub edition: Option<DirectoryEdition>,
    pub active_dependencies: Option<i128>,
    pub retention_locked: bool,
    pub scope: DependencyScope,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, derive(Structural))]
pub struct DirectoryRate {
    pub edition: DirectoryEdition,
    pub fee_per_month: i128,
}

#[cfg(not(inventory_verus))]
use crate::prices::p01::Currency;
#[cfg(not(inventory_verus))]
use crate::prices::p02::PriceIndex;
#[cfg(not(inventory_verus))]
use crate::prices::rate::ResolvedRate;
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, derive(Structural))]
#[non_exhaustive]
pub struct PriceDate {
    pub day: i128,
}
impl PriceDate {
    #[must_use]
    pub const fn new(day: i128) -> Option<Self> {
        if day < 0 { None } else { Some(Self { day }) }
    }
    #[must_use]
    pub const fn ordinal(self) -> i128 {
        self.day
    }

    #[cfg(not(inventory_verus))]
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
#[cfg_attr(inventory_verus, derive(Structural))]
pub enum PriceUnit {
    BundleHour,
    DirectoryMonth,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, derive(Structural))]
pub enum PriceService {
    WorkSpaces,
    DirectoryService,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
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
    source_region_hash: [u8; 32],
    dimension_is_unambiguous: bool,
}
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DirectoryTypeSelection {
    Absent,
    Single(Option<DirectoryEdition>),
    Duplicate,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DimensionSelection {
    length: usize,
    region_matches: usize,
    directory_type: DirectoryTypeSelection,
}

#[cfg(not(inventory_verus))]
fn parse_directory_edition(value: &str) -> Option<DirectoryEdition> {
    match value {
        "Microsoft AD" => Some(DirectoryEdition::MicrosoftAd),
        "Simple AD" => Some(DirectoryEdition::SimpleAd),
        "AD Connector" => Some(DirectoryEdition::AdConnector),
        _ => None,
    }
}

#[cfg(not(inventory_verus))]
fn next_directory_type(current: DirectoryTypeSelection, value: &str) -> DirectoryTypeSelection {
    match current {
        DirectoryTypeSelection::Absent => {
            DirectoryTypeSelection::Single(parse_directory_edition(value))
        }
        DirectoryTypeSelection::Single(_) | DirectoryTypeSelection::Duplicate => {
            DirectoryTypeSelection::Duplicate
        }
    }
}

#[cfg(not(inventory_verus))]
fn select_dimensions(dimensions: &[(String, String)], region: &str) -> DimensionSelection {
    let mut region_matches = 0usize;
    let mut directory_type = DirectoryTypeSelection::Absent;
    for (name, value) in dimensions {
        if name == "regionCode" && value == region {
            region_matches = region_matches.saturating_add(1).min(2);
        }
        if name == "directoryType" {
            directory_type = next_directory_type(directory_type, value);
        }
    }
    DimensionSelection {
        length: dimensions.len(),
        region_matches,
        directory_type,
    }
}

#[cfg(not(inventory_verus))]
impl DimensionSelection {
    fn expected_edition(
        self,
        expected: Option<DirectoryEdition>,
    ) -> Option<Option<DirectoryEdition>> {
        match expected {
            None => Some(None),
            Some(present_expected) => match self.directory_type {
                DirectoryTypeSelection::Single(Some(parsed)) if parsed == present_expected => {
                    Some(Some(parsed))
                }
                DirectoryTypeSelection::Absent
                | DirectoryTypeSelection::Single(_)
                | DirectoryTypeSelection::Duplicate => None,
            },
        }
    }

    fn is_unambiguous(self, service: PriceService, edition: Option<DirectoryEdition>) -> bool {
        match (service, edition) {
            (PriceService::WorkSpaces, None) => self.length == 1 && self.region_matches == 1,
            (PriceService::DirectoryService, Some(present_edition)) => {
                self.length == 2
                    && self.region_matches == 1
                    && self.directory_type == DirectoryTypeSelection::Single(Some(present_edition))
            }
            _ => false,
        }
    }
}

#[cfg(not(inventory_verus))]
fn identity_position<T>(values: &[T], target: &T) -> Option<usize> {
    values.iter().position(|value| std::ptr::eq(value, target))
}

#[cfg(not(inventory_verus))]
impl PriceQuote {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.parts().0))]
    #[must_use]
    pub const fn amount_micros(self) -> i128 {
        self.amount_micros
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.parts().3))]
    #[must_use]
    pub const fn service(self) -> PriceService {
        self.service
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.parts().2))]
    #[must_use]
    pub const fn unit(self) -> PriceUnit {
        self.unit
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.parts().1))]
    #[must_use]
    pub const fn currency(self) -> [u8; 3] {
        self.currency
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.parts().4))]
    #[must_use]
    pub const fn source_document_sha256(self) -> [u8; 32] {
        self.source_document_sha256
    }
    #[must_use]
    pub const fn source_offer_ordinal(self) -> u32 {
        self.source_offer_ordinal
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.parts().5))]
    #[must_use]
    pub const fn source_date(self) -> PriceDate {
        self.source_date
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.parts().6))]
    #[must_use]
    pub const fn effective_date(self) -> PriceDate {
        self.effective_date
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.parts().7))]
    #[must_use]
    pub const fn assessment_date(self) -> PriceDate {
        self.assessment_date
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.parts().8))]
    #[must_use]
    pub const fn scope(self) -> [u8; 32] {
        self.scope
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.parts().11))]
    #[must_use]
    pub const fn period(self) -> u64 {
        self.period
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.parts().10))]
    #[must_use]
    pub const fn source_rate_ordinal(self) -> u32 {
        self.source_rate_ordinal
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.parts().12))]
    #[must_use]
    pub const fn directory_edition(self) -> Option<DirectoryEdition> {
        self.directory_edition
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.parts().14))]
    #[must_use]
    pub const fn dimension_is_unambiguous(self) -> bool {
        self.dimension_is_unambiguous
    }
    #[cfg(not(inventory_verus))]
    #[must_use]
    pub fn from_indexed_rate(
        index: &PriceIndex,
        resolved: ResolvedRate<'_>,
        unit: PriceUnit,
        service: PriceService,
        assessment_date: PriceDate,
        scope: [u8; 32],
        period: u64,
    ) -> Option<Self> {
        Self::from_indexed_rate_with_edition(
            index,
            &resolved,
            (unit, service, None),
            &(assessment_date, &scope, period),
        )
    }

    #[cfg(not(inventory_verus))]
    #[must_use]
    pub fn from_indexed_directory_rate(
        index: &PriceIndex,
        resolved: ResolvedRate<'_>,
        edition: DirectoryEdition,
        assessment_date: PriceDate,
        scope: [u8; 32],
        period: u64,
    ) -> Option<Self> {
        Self::from_indexed_rate_with_edition(
            index,
            &resolved,
            (
                PriceUnit::DirectoryMonth,
                PriceService::DirectoryService,
                Some(edition),
            ),
            &(assessment_date, &scope, period),
        )
    }

    #[cfg(not(inventory_verus))]
    fn from_indexed_rate_with_edition(
        index: &PriceIndex,
        resolved: &ResolvedRate<'_>,
        pricing: (PriceUnit, PriceService, Option<DirectoryEdition>),
        assessment: &(PriceDate, &[u8; 32], u64),
    ) -> Option<Self> {
        let (assessment_date, scope, period) = *assessment;
        if !std::ptr::eq(index, resolved.source()) {
            return None;
        }
        if index.source_sha256() == &[0; 32] || *scope == [0; 32] {
            return None;
        }
        let (unit, service, directory_edition) = pricing;
        let expected_family = match service {
            PriceService::WorkSpaces => "Amazon WorkSpaces",
            PriceService::DirectoryService => "AWS Directory Service",
        };
        if resolved.offer().product_family() != Some(expected_family) {
            return None;
        }
        let dimension_selection =
            select_dimensions(resolved.offer().dimensions(), index.region().as_str());
        let indexed_directory_edition = dimension_selection.expected_edition(directory_edition)?;
        let raw = resolved.rate();
        let (effective_start, source_date) =
            Self::validated_dates(index, resolved, assessment_date)?;
        let expected_unit = match unit {
            PriceUnit::BundleHour => matches!(raw.unit(), "Hrs" | "Hours" | "hours"),
            PriceUnit::DirectoryMonth => raw.unit() == "Month",
        };
        let dimension_set_is_unambiguous =
            dimension_selection.is_unambiguous(service, indexed_directory_edition);
        let dimension_is_unambiguous =
            dimension_set_is_unambiguous && Self::has_unique_ondemand_rate(resolved);
        if !expected_unit || raw.amount().currency() != Currency::USD {
            return None;
        }
        let scaled = raw.amount().scaled_units();
        if scaled < 0 || scaled % 10_000 != 0 {
            return None;
        }
        let products = index.products();
        let offer_start =
            products.partition_point(|candidate| candidate.sku() < resolved.offer().sku());
        let offer_position = offer_start.checked_add(
            products
                .iter()
                .skip(offer_start)
                .position(|candidate| std::ptr::eq(candidate, resolved.offer()))?,
        )?;
        let rate_position = identity_position(resolved.offer().rates(), raw)?;
        Some(Self {
            amount_micros: scaled / 10_000,
            currency: raw.amount().currency().code(),
            unit,
            service,
            source_document_sha256: *index.source_sha256(),
            source_date,
            effective_date: effective_start,
            assessment_date,
            scope: *scope,
            source_offer_ordinal: u32::try_from(offer_position).ok()?,
            source_rate_ordinal: u32::try_from(rate_position).ok()?,
            period,
            directory_edition: indexed_directory_edition,
            source_region_hash: *blake3::hash(index.region().as_str().as_bytes()).as_bytes(),
            dimension_is_unambiguous,
        })
    }

    fn validated_dates(
        index: &PriceIndex,
        resolved: &ResolvedRate<'_>,
        assessment_date: PriceDate,
    ) -> Option<(PriceDate, PriceDate)> {
        let raw = resolved.rate();
        let effective_start = PriceDate::from_indexed(raw.effective_interval().starts_on())?;
        if assessment_date.day < effective_start.day {
            return None;
        }
        if let Some(end) = raw.effective_interval().ends_before()
            && assessment_date.day >= PriceDate::from_indexed(end)?.day
        {
            return None;
        }
        let source_date = PriceDate::from_indexed(index.source_date())?;
        if source_date.day > assessment_date.day {
            return None;
        }
        Some((effective_start, source_date))
    }

    fn has_unique_ondemand_rate(resolved: &ResolvedRate<'_>) -> bool {
        let raw = resolved.rate();
        let metadata = resolved.metadata();
        raw.term_type() == "OnDemand"
            && raw.begin_range() == "0"
            && raw.end_range() == "Inf"
            && metadata.applies_to().is_empty()
            && resolved
                .offer()
                .rates()
                .iter()
                .enumerate()
                .filter(|(position, candidate)| {
                    candidate.unit() == raw.unit()
                        && candidate.amount().currency() == raw.amount().currency()
                        && candidate.term_type() == raw.term_type()
                        && candidate.effective_interval() == raw.effective_interval()
                        && resolved.offer().rate_metadata(*position).is_some_and(
                            |candidate_metadata| {
                                candidate_metadata.term_attributes() == metadata.term_attributes()
                                    && candidate_metadata.applies_to() == metadata.applies_to()
                            },
                        )
                })
                .count()
                == 1
    }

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
            source_region_hash: [0; 32],
            dimension_is_unambiguous: true,
        }
    }
}

#[cfg(inventory_verus)]
verus! {
impl PriceQuote {
    pub closed spec fn parts(self) -> (
        i128, [u8; 3], PriceUnit, PriceService, [u8; 32], PriceDate, PriceDate,
        PriceDate, [u8; 32], u32, u32, u64, Option<DirectoryEdition>, [u8; 32], bool,
    ) {
        (self.amount_micros, self.currency, self.unit, self.service, self.source_document_sha256,
         self.source_date, self.effective_date, self.assessment_date, self.scope,
         self.source_offer_ordinal, self.source_rate_ordinal, self.period, self.directory_edition,
         self.source_region_hash, self.dimension_is_unambiguous)
    }
    pub closed spec fn from_parts_spec(
        amount_micros: i128, currency: [u8; 3], unit: PriceUnit, service: PriceService,
        source_document_sha256: [u8; 32], source_date: PriceDate, effective_date: PriceDate,
        assessment_date: PriceDate, scope: [u8; 32], source_offer_ordinal: u32,
        source_rate_ordinal: u32, period: u64, directory_edition: Option<DirectoryEdition>,
        source_region_hash: [u8; 32], dimension_is_unambiguous: bool,
    ) -> Self {
        Self { amount_micros, currency, unit, service, source_document_sha256, source_date,
            effective_date, assessment_date, scope, source_offer_ordinal, source_rate_ordinal,
            period, directory_edition, source_region_hash, dimension_is_unambiguous }
    }
    #[verifier::when_used_as_spec(amount_micros_spec)]
    pub fn amount_micros(self) -> (result: i128)
        ensures result == self.parts().0
    { self.amount_micros }
    pub closed spec fn amount_micros_spec(self) -> i128 { self.parts().0 }
    #[verifier::when_used_as_spec(service_spec)]
    pub fn service(self) -> (result: PriceService)
        ensures result == self.parts().3
    { self.service }
    pub closed spec fn service_spec(self) -> PriceService { self.parts().3 }
    #[verifier::when_used_as_spec(unit_spec)]
    pub fn unit(self) -> (result: PriceUnit)
        ensures result == self.parts().2
    { self.unit }
    pub closed spec fn unit_spec(self) -> PriceUnit { self.parts().2 }
    #[verifier::when_used_as_spec(currency_spec)]
    pub fn currency(self) -> (result: [u8; 3])
        ensures result =~= self.parts().1
    { self.currency }
    pub closed spec fn currency_spec(self) -> [u8; 3] { self.parts().1 }
    #[verifier::when_used_as_spec(source_document_sha256_spec)]
    pub fn source_document_sha256(self) -> (result: [u8; 32])
        ensures result =~= self.parts().4
    { self.source_document_sha256 }
    pub closed spec fn source_document_sha256_spec(self) -> [u8; 32] { self.parts().4 }
    #[verifier::when_used_as_spec(source_date_spec)]
    pub fn source_date(self) -> (result: PriceDate)
        ensures result == self.parts().5
    { self.source_date }
    pub closed spec fn source_date_spec(self) -> PriceDate { self.parts().5 }
    #[verifier::when_used_as_spec(effective_date_spec)]
    pub fn effective_date(self) -> (result: PriceDate)
        ensures result == self.parts().6
    { self.effective_date }
    pub closed spec fn effective_date_spec(self) -> PriceDate { self.parts().6 }
    #[verifier::when_used_as_spec(assessment_date_spec)]
    pub fn assessment_date(self) -> (result: PriceDate)
        ensures result == self.parts().7
    { self.assessment_date }
    pub closed spec fn assessment_date_spec(self) -> PriceDate { self.parts().7 }
    #[verifier::when_used_as_spec(scope_spec)]
    pub fn scope(self) -> (result: [u8; 32])
        ensures result =~= self.parts().8
    { self.scope }
    pub closed spec fn scope_spec(self) -> [u8; 32] { self.parts().8 }
    #[verifier::when_used_as_spec(period_spec)]
    pub fn period(self) -> (result: u64)
        ensures result == self.parts().11
    { self.period }
    pub closed spec fn period_spec(self) -> u64 { self.parts().11 }
    #[verifier::when_used_as_spec(directory_edition_spec)]
    pub fn directory_edition(self) -> (result: Option<DirectoryEdition>)
        ensures result == self.parts().12
    { self.directory_edition }
    pub closed spec fn directory_edition_spec(self) -> Option<DirectoryEdition> { self.parts().12 }
    #[verifier::when_used_as_spec(dimension_is_unambiguous_spec)]
    pub fn dimension_is_unambiguous(self) -> (result: bool)
        ensures result == self.parts().14
    { self.dimension_is_unambiguous }
    pub closed spec fn dimension_is_unambiguous_spec(self) -> bool { self.parts().14 }

    pub proof fn accessors_match_parts(self)
        ensures
            self.amount_micros() == self.parts().0,
            self.currency() =~= self.parts().1,
            self.unit() == self.parts().2,
            self.service() == self.parts().3,
            self.source_document_sha256() =~= self.parts().4,
            self.source_date() == self.parts().5,
            self.effective_date() == self.parts().6,
            self.assessment_date() == self.parts().7,
            self.scope() =~= self.parts().8,
            self.period() == self.parts().11,
            self.directory_edition() == self.parts().12,
            self.dimension_is_unambiguous() == self.parts().14,
    {
        reveal(PriceQuote::amount_micros_spec);
        reveal(PriceQuote::currency_spec);
        reveal(PriceQuote::unit_spec);
        reveal(PriceQuote::service_spec);
        reveal(PriceQuote::source_document_sha256_spec);
        reveal(PriceQuote::source_date_spec);
        reveal(PriceQuote::effective_date_spec);
        reveal(PriceQuote::assessment_date_spec);
        reveal(PriceQuote::scope_spec);
        reveal(PriceQuote::period_spec);
        reveal(PriceQuote::directory_edition_spec);
        reveal(PriceQuote::dimension_is_unambiguous_spec);
        reveal(PriceQuote::parts);
        assert(self.amount_micros_spec() == self.parts().0);
        assert(self.currency_spec() =~= self.parts().1);
        assert(self.unit_spec() == self.parts().2);
        assert(self.service_spec() == self.parts().3);
        assert(self.source_document_sha256_spec() =~= self.parts().4);
        assert(self.source_date_spec() == self.parts().5);
        assert(self.effective_date_spec() == self.parts().6);
        assert(self.assessment_date_spec() == self.parts().7);
        assert(self.scope_spec() =~= self.parts().8);
        assert(self.period_spec() == self.parts().11);
        assert(self.directory_edition_spec() == self.parts().12);
        assert(self.dimension_is_unambiguous_spec() == self.parts().14);
    }

}
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, derive(Structural))]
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
    pub pricing_evidence: Option<PricingEvidence>,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, derive(Structural))]
pub enum NotAssessedReason {
    WorkspaceStateUnknown,
    DirectoryStateUnknown,
    MissingWorkspaceSessionEvidence,
    MissingObservationInterval,
    MissingWorkspaceBillingEvidence,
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
#[cfg_attr(inventory_verus, derive(Structural))]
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

pub mod specs {
    use vstd::prelude::*;
    use super::{
        CheckId,
        SubjectEvidence,
        ResolvedRates,
        SubjectKind,
        Remediation,
        Classification,
        NotAssessedReason,
        WorkspaceState,
        WorkspaceSessionEvidence,
        DirectoryState,
        DependencyScope,
        PriceDate,
        PriceQuote,
        PriceUnit,
        PriceService,
        DirectoryEdition,
        PricingEvidence,
        ProvenQuantity,
        ProvenQuantityUnit,
        DirectoryRate,
    };

    pub open spec fn proof_digest(byte: u8) -> [u8; 32] {
        [byte, byte, byte, byte, byte, byte, byte, byte,
         byte, byte, byte, byte, byte, byte, byte, byte,
         byte, byte, byte, byte, byte, byte, byte, byte,
         byte, byte, byte, byte, byte, byte, byte, byte]
    }

    pub open spec fn opt_nonneg(value: Option<i128>) -> bool {
        match value {
            Some(value) => value >= 0,
            None => true,
        }
    }

    pub open spec fn quantities_valid_spec(check: CheckId, evidence: SubjectEvidence) -> bool {
        if check == CheckId::UnusedDirectory {
            opt_nonneg(evidence.active_dependencies)
        } else {
            true
        }
    }

    pub open spec fn workspace_sessions_valid(evidence: SubjectEvidence) -> bool {
        match evidence.workspace_sessions {
            None => false,
            Some(sessions) => sessions.complete_daily_periods >= 0
                && sessions.connection_attempts >= 0
                && sessions.connection_successes >= 0
                && sessions.owner_standby.is_some(),
        }
    }

    pub open spec fn workspace_billing_matches(evidence: SubjectEvidence, rates: ResolvedRates) -> bool {
        match evidence.billed_workspace_hours {
            Some(hours) => rates.unused_bundle_hours == Some(hours),
            None => false,
        }
    }

    pub open spec fn workspace_is_idle(evidence: SubjectEvidence) -> bool {
        match evidence.workspace_sessions {
            None => false,
            Some(sessions) => sessions.complete_daily_periods >= 30
                && sessions.connection_attempts == 0
                && sessions.connection_successes == 0
                && sessions.owner_standby == Some(false),
        }
    }

    pub open spec fn rates_valid(rates: ResolvedRates) -> bool {
        opt_nonneg(rates.unused_bundle_hours) && opt_nonneg(rates.rate_per_hour_month)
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
        if i128::MIN as int <= left as int * right as int
            && left as int * right as int <= i128::MAX as int
        {
            Some((left as int * right as int) as i128)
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
                    } else {
                        match checked_mul_spec(hours, rate) {
                            None => Classification::NotAssessed(
                                NotAssessedReason::ArithmeticOverflow,
                            ),
                            Some(savings) => {
                                if savings <= 0 {
                                    Classification::BelowThreshold { unused_days: days }
                                } else if !workspace_billing_matches(evidence, rates) {
                                    Classification::NotAssessed(NotAssessedReason::PricingEvidenceMismatch)
                                } else if evidence.retention_locked {
                                    Classification::Priced {
                                        monthly_savings: savings,
                                        remediation: None,
                                    }
                                } else {
                                    Classification::Priced {
                                        monthly_savings: savings,
                                        remediation: Some(
                                            remediation_for_spec(CheckId::IdleWorkspace),
                                        ),
                                    }
                                }
                            },
                        }
                    }
                },
            },
        }
    }

    pub open spec fn classify_unused_directory_spec(
        evidence: SubjectEvidence,
        rates: ResolvedRates,
    ) -> Classification {
        match evidence.edition {
            None => Classification::NotAssessed(NotAssessedReason::MissingDirectoryEdition),
            Some(evidence_edition) => match evidence.active_dependencies {
                None => Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
                Some(dependencies) => {
                    if dependencies < 0 {
                        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                    } else if dependencies > 0 {
                        Classification::NotEligible
                    } else {
                        match rates.directory_fee {
                            None => Classification::NotAssessed(NotAssessedReason::MissingDirectoryFee),
                            Some(directory_rate) => {
                                if directory_rate.edition != evidence_edition {
                                    Classification::NotAssessed(NotAssessedReason::DirectoryEditionMismatch)
                                } else if directory_rate.fee_per_month < 0 {
                                    Classification::NotAssessed(NotAssessedReason::InvalidRate)
                                } else if directory_rate.fee_per_month <= 0 {
                                    Classification::BelowThreshold { unused_days: 0 }
                                } else if evidence.retention_locked {
                                    Classification::Priced {
                                        monthly_savings: directory_rate.fee_per_month,
                                        remediation: None,
                                    }
                                } else {
                                    Classification::Priced {
                                        monthly_savings: directory_rate.fee_per_month,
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

    pub open spec fn directory_has_complete_scope(evidence: SubjectEvidence) -> bool {
        evidence.scope == DependencyScope::DirectoryScope && evidence.active_dependencies.is_some()
    }

    #[verifier::opaque]
    pub open spec fn classify_spec(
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
                    WorkspaceState::Running => match evidence.workspace_sessions {
                        None => Classification::NotAssessed(
                            NotAssessedReason::MissingWorkspaceSessionEvidence,
                        ),
                        Some(sessions) if sessions.owner_standby.is_none() =>
                            Classification::NotAssessed(NotAssessedReason::MissingWorkspaceSessionEvidence),
                        Some(sessions) if sessions.complete_daily_periods < 0 || sessions.connection_attempts < 0 || sessions.connection_successes < 0 =>
                            Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                        Some(sessions) if sessions.complete_daily_periods < 30 =>
                            Classification::NotAssessed(NotAssessedReason::MissingObservationInterval),
                        Some(sessions) if sessions.owner_standby == Some(true) || sessions.connection_attempts > 0 || sessions.connection_successes > 0 =>
                            Classification::NotEligible,
                        Some(_) => match evidence.billed_workspace_hours {
                            None => Classification::NotAssessed(NotAssessedReason::MissingWorkspaceBillingEvidence),
                            Some(billed) if billed < 0 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                            Some(_) => classify_idle_workspace_spec(evidence, rates, 30),
                        },
                    },
                    WorkspaceState::Stopped => Classification::NotEligible,
                },
                CheckId::UnusedDirectory => {
                    if evidence.edition.is_none() {
                        Classification::NotAssessed(NotAssessedReason::MissingDirectoryEdition)
                    } else if !directory_has_complete_scope(evidence) {
                        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
                    } else if evidence.directory_state == DirectoryState::Unknown {
                        Classification::NotAssessed(NotAssessedReason::DirectoryStateUnknown)
                    } else if evidence.directory_state == DirectoryState::Deleted {
                        Classification::NotEligible
                    } else if !quantities_valid_spec(CheckId::UnusedDirectory, evidence)
                    {
                        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                    } else {
                        classify_unused_directory_spec(evidence, rates)
                    }
                },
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
        match evidence.pricing_scope {
            None => Some(NotAssessedReason::MissingPricingScope),
            Some(scope) => pricing_evidence_reason_with_scope(check, evidence, rates, scope),
        }
    }

    #[verifier::opaque]
    pub open spec fn pricing_evidence_reason_with_scope(
        check: CheckId,
        evidence: SubjectEvidence,
        rates: ResolvedRates,
        scope: [u8; 32],
    ) -> Option<NotAssessedReason> {
        if scope =~= proof_digest(0) {
            Some(NotAssessedReason::MissingPricingScope)
        } else {
            match evidence.pricing_as_of {
                None => Some(NotAssessedReason::MissingPricingDate),
                Some(as_of) => match evidence.evidence_reference {
                    None => Some(NotAssessedReason::MissingEvidenceIdentity),
                    Some(identity) if identity =~= proof_digest(0) => Some(NotAssessedReason::MissingEvidenceIdentity),
                    Some(identity) => match evidence.period {
                        None => Some(NotAssessedReason::MissingEvidenceIdentity),
                        Some(period) => match rates.pricing_evidence {
                            None => Some(NotAssessedReason::PriceQuoteUnresolved),
                            Some(pricing) => match check {
                                CheckId::IdleWorkspace => match pricing.unused_hours {
                                    None => Some(NotAssessedReason::MissingProvenQuantity),
                                    Some(hours) => match pricing.workspace_hourly_rate {
                                        None => Some(NotAssessedReason::PriceQuoteUnresolved),
                                        Some(quote) => {
                                            if let Some(reason) = validate_quantity_public(hours, ProvenQuantityUnit::BundleHours, identity, period, scope) {
                                                Some(reason)
                                            } else if let Some(reason) = validate_quote_public(quote, PriceUnit::BundleHour, PriceService::WorkSpaces, as_of, scope, period) {
                                                Some(reason)
                                            } else if Some(hours.amount) != rates.unused_bundle_hours || Some(quote.parts().0) != rates.rate_per_hour_month {
                                                Some(NotAssessedReason::PricingEvidenceMismatch)
                                            } else {
                                                None
                                            }
                                        }
                                    },
                                },
                                CheckId::UnusedDirectory => match evidence.edition {
                                    None => Some(NotAssessedReason::MissingDirectoryEdition),
                                    Some(evidence_edition) => match pricing.directory_count {
                                        None => Some(NotAssessedReason::MissingProvenQuantity),
                                        Some(count) => match pricing.directory_monthly_rate {
                                            None => Some(NotAssessedReason::PriceQuoteUnresolved),
                                            Some(quote) => {
                                                if let Some(reason) = validate_quantity_public(count, ProvenQuantityUnit::DirectoryCount, identity, period, scope) {
                                                    Some(reason)
                                                } else if let Some(reason) = validate_quote_public(quote, PriceUnit::DirectoryMonth, PriceService::DirectoryService, as_of, scope, period) {
                                                    Some(reason)
                                                } else {
                                                    match rates.directory_fee {
                                                        None => Some(NotAssessedReason::MissingDirectoryFee),
                                                        Some(directory_rate) => {
                                                            if count.amount != 1 || quote.amount_micros() != directory_rate.fee_per_month || directory_rate.edition != evidence_edition || quote.directory_edition() != Some(evidence_edition) {
                                                                Some(NotAssessedReason::PricingEvidenceMismatch)
                                                            } else {
                                                                None
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                },
                            },
                        },
                    },
                },
            }
        }
    }

    #[verifier::opaque]
    pub open spec fn validate_quantity_public(
        quantity: ProvenQuantity,
        expected_unit: ProvenQuantityUnit,
        identity: [u8; 32],
        period: u64,
        scope: [u8; 32],
    ) -> Option<NotAssessedReason> {
        if quantity.amount < 0 {
            Some(NotAssessedReason::PricingEvidenceMismatch)
        } else if quantity.unit != expected_unit {
            Some(NotAssessedReason::PricingEvidenceMismatch)
        } else if !(quantity.evidence_reference =~= identity) {
            Some(NotAssessedReason::PricingEvidenceMismatch)
        } else if quantity.period != period {
            Some(NotAssessedReason::PricingEvidenceMismatch)
        } else if !(quantity.scope =~= scope) {
            Some(NotAssessedReason::UnboundPriceScope)
        } else {
            None
        }
    }

    pub closed spec fn fully_proven_spec() -> ResolvedRates {
        ResolvedRates {
            unused_bundle_hours: Some(40),
            rate_per_hour_month: Some(25),
            directory_fee: Some(
                DirectoryRate { edition: DirectoryEdition::SimpleAd, fee_per_month: 1500 },
            ),
            pricing_evidence: Some(proof_pricing_evidence(
                40,
                25,
                1500,
                proof_digest(7),
                1,
                proof_digest(9),
                Some(DirectoryEdition::SimpleAd),
            )),
        }
    }

    pub open spec fn proof_price_date(day: i128) -> PriceDate {
        PriceDate { day }
    }

    pub open spec fn proof_price_quote(
        amount_micros: i128,
        currency: [u8; 3],
        unit: PriceUnit,
        service: PriceService,
        assessment_date: PriceDate,
        scope: [u8; 32],
        period: u64,
        directory_edition: Option<DirectoryEdition>,
    ) -> PriceQuote {
        PriceQuote::from_parts_spec(
            amount_micros,
            currency,
            unit,
            service,
            proof_digest(3),
            PriceDate { day: 110 },
            PriceDate { day: 100 },
            assessment_date,
            scope,
            0,
            0,
            period,
            directory_edition,
            proof_digest(0),
            true,
        )
    }

    pub open spec fn proof_pricing_evidence(
        hours: i128,
        hourly: i128,
        fee: i128,
        identity: [u8; 32],
        period: u64,
        scope: [u8; 32],
        directory_edition: Option<DirectoryEdition>,
    ) -> PricingEvidence {
        PricingEvidence {
            unused_hours: Some(
                ProvenQuantity {
                    amount: hours,
                    unit: ProvenQuantityUnit::BundleHours,
                    evidence_reference: identity,
                    period,
                    scope,
                },
            ),
            workspace_hourly_rate: Some(
                proof_price_quote(
                    hourly,
                    [85, 83, 68],
                    PriceUnit::BundleHour,
                    PriceService::WorkSpaces,
                    proof_price_date(120),
                    scope,
                    period,
                    None,
                ),
            ),
            directory_count: Some(
                ProvenQuantity {
                    amount: 1,
                    unit: ProvenQuantityUnit::DirectoryCount,
                    evidence_reference: identity,
                    period,
                    scope,
                },
            ),
            directory_monthly_rate: Some(proof_price_quote(
                fee,
                [85, 83, 68],
                PriceUnit::DirectoryMonth,
                PriceService::DirectoryService,
                proof_price_date(120),
                scope,
                period,
                directory_edition,
            )),
        }
    }

    #[verifier::opaque]
    pub open spec fn price_quote_well_formed(quote: PriceQuote) -> bool {
        !(quote.source_document_sha256_spec() =~= proof_digest(0))
            && quote.source_date_spec().day >= 0
            && quote.effective_date_spec().day >= 0
            && quote.assessment_date_spec().day >= 0
    }

    closed spec fn quote_service_matches(check: CheckId, quote: PriceQuote) -> bool {
        match check {
            CheckId::IdleWorkspace => quote.parts().3 == PriceService::WorkSpaces,
            CheckId::UnusedDirectory => quote.parts().3 == PriceService::DirectoryService,
        }
    }

    #[verifier::opaque]
    pub open spec fn validate_quote_public(
        quote: PriceQuote,
        expected_unit: PriceUnit,
        expected_service: PriceService,
        as_of: PriceDate,
        scope: [u8; 32],
        period: u64,
    ) -> Option<NotAssessedReason> {
        if quote.amount_micros_spec() < 0 {
            Some(NotAssessedReason::PricingEvidenceMismatch)
        } else if !price_quote_well_formed(quote) {
            Some(NotAssessedReason::PricingEvidenceMismatch)
        } else if !(quote.currency_spec()                 =~= [85, 83, 68]) {
            Some(NotAssessedReason::WrongPriceCurrency)
        } else if quote.unit_spec() != expected_unit || quote.service_spec() != expected_service {
            Some(NotAssessedReason::WrongPriceUnit)
        } else if quote.assessment_date_spec() != as_of {
            Some(NotAssessedReason::StalePriceQuote)
        } else if quote.effective_date_spec().day > as_of.day || as_of.day - quote.effective_date_spec().day > 30 {
            Some(NotAssessedReason::StalePriceQuote)
        } else if quote.source_date_spec().day > as_of.day || as_of.day - quote.source_date_spec().day > 30 {
            Some(NotAssessedReason::StalePriceQuote)
        } else if !(quote.scope_spec() =~= scope) || quote.period_spec() != period {
            Some(NotAssessedReason::UnboundPriceScope)
        } else if !quote.dimension_is_unambiguous_spec() {
            Some(NotAssessedReason::PricingEvidenceMismatch)
        } else {
            None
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
}
#[cfg(inventory_verus)]
verus! {
pub mod verus_defs {
    pub use super::specs::*;
    pub use super::*;

    #[derive(Clone, Copy)]
    pub struct VerifierFixture {
        pub evidence: SubjectEvidence,
        pub rates: ResolvedRates,
    }

    pub fn verifier_fixture(locked: bool) -> (result: VerifierFixture)
        ensures
            result.evidence.kind == SubjectKind::Workspace,
            result.evidence.evidence_reference =~= Some(specs::proof_digest(7)),
            result.evidence.period == Some(1u64),
            result.evidence.pricing_scope =~= Some(specs::proof_digest(9)),
            result.evidence.pricing_as_of == Some(specs::proof_price_date(120)),
            result.evidence.scope == DependencyScope::Unknown,
            result.evidence.workspace_state == WorkspaceState::Stopped,
            result.evidence.retention_locked == locked,
            result.rates.unused_bundle_hours == Some(40i128),
            result.rates.rate_per_hour_month == Some(25i128),
            result.rates.pricing_evidence.is_some(),
            result.rates.pricing_evidence.unwrap().unused_hours.is_some(),
            result.rates.pricing_evidence.unwrap().workspace_hourly_rate.is_some(),
            result.rates.pricing_evidence.unwrap().workspace_hourly_rate.unwrap().amount_micros() == 25,
            result.rates.pricing_evidence.unwrap().workspace_hourly_rate.unwrap().currency()                 =~= [85, 83, 68],
            result.rates.pricing_evidence.unwrap().workspace_hourly_rate.unwrap().unit() == PriceUnit::BundleHour,
            result.rates.pricing_evidence.unwrap().workspace_hourly_rate.unwrap().service() == PriceService::WorkSpaces,
            result.rates.pricing_evidence.unwrap().workspace_hourly_rate.unwrap().source_document_sha256() =~= specs::proof_digest(3),
            result.rates.pricing_evidence.unwrap().workspace_hourly_rate.unwrap().source_date() == specs::proof_price_date(110),
            result.rates.pricing_evidence.unwrap().workspace_hourly_rate.unwrap().effective_date() == specs::proof_price_date(100),
            result.rates.pricing_evidence.unwrap().workspace_hourly_rate.unwrap().assessment_date() == specs::proof_price_date(120),
            result.rates.pricing_evidence.unwrap().workspace_hourly_rate.unwrap().scope() =~= specs::proof_digest(9),
            result.rates.pricing_evidence.unwrap().workspace_hourly_rate.unwrap().period() == 1,
            result.rates.pricing_evidence.unwrap().workspace_hourly_rate.unwrap().dimension_is_unambiguous(),
            result.rates.pricing_evidence.unwrap().directory_count.is_some(),
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.is_some(),
            result.rates.pricing_evidence.unwrap().unused_hours.unwrap().amount == 40,
            result.rates.pricing_evidence.unwrap().unused_hours.unwrap().unit == ProvenQuantityUnit::BundleHours,
            result.rates.pricing_evidence.unwrap().unused_hours.unwrap().evidence_reference =~= specs::proof_digest(7),
            result.rates.pricing_evidence.unwrap().unused_hours.unwrap().period == 1,
            result.rates.pricing_evidence.unwrap().unused_hours.unwrap().scope =~= specs::proof_digest(9),
            result.rates.pricing_evidence.unwrap().workspace_hourly_rate.unwrap().parts().0 == 25,
            result.rates.pricing_evidence.unwrap().directory_count.unwrap().amount == 1,
            result.rates.pricing_evidence.unwrap().directory_count.unwrap().unit == ProvenQuantityUnit::DirectoryCount,
            result.rates.pricing_evidence.unwrap().directory_count.unwrap().evidence_reference =~= specs::proof_digest(7),
            result.rates.pricing_evidence.unwrap().directory_count.unwrap().period == 1,
            result.rates.pricing_evidence.unwrap().directory_count.unwrap().scope =~= specs::proof_digest(9),
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().parts().0 == 1500,
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().parts().12 == Some(DirectoryEdition::SimpleAd),
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().currency()                 =~= [85, 83, 68],
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().unit() == PriceUnit::DirectoryMonth,
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().service() == PriceService::DirectoryService,
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().source_document_sha256() =~= specs::proof_digest(3),
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().source_date() == specs::proof_price_date(110),
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().effective_date() == specs::proof_price_date(100),
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().assessment_date() == specs::proof_price_date(120),
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().scope() =~= specs::proof_digest(9),
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().period() == 1,
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().directory_edition() == Some(DirectoryEdition::SimpleAd),
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().dimension_is_unambiguous(),
    {
        let source_date = PriceDate { day: 110 };
        let effective_date = PriceDate { day: 100 };
        let assessment_date = PriceDate { day: 120 };
        let evidence_identity = [7u8; 32];
        let pricing_scope = [9u8; 32];
        let workspace_quote = PriceQuote {
            amount_micros: 25,
            currency: [85, 83, 68],
            unit: PriceUnit::BundleHour,
            service: PriceService::WorkSpaces,
            source_document_sha256: [3; 32],
            source_date,
            effective_date,
            assessment_date,
            scope: pricing_scope,
            source_offer_ordinal: 0,
            source_rate_ordinal: 0,
            period: 1,
            directory_edition: None,
            source_region_hash: [0; 32],
            dimension_is_unambiguous: true,
        };
        let directory_quote = PriceQuote {
            amount_micros: 1500,
            currency: [85, 83, 68],
            unit: PriceUnit::DirectoryMonth,
            service: PriceService::DirectoryService,
            source_document_sha256: [3; 32],
            source_date,
            effective_date,
            assessment_date,
            scope: pricing_scope,
            source_offer_ordinal: 0,
            source_rate_ordinal: 0,
            period: 1,
            directory_edition: Some(DirectoryEdition::SimpleAd),
            source_region_hash: [0; 32],
            dimension_is_unambiguous: true,
        };
        let pricing_evidence = PricingEvidence {
            unused_hours: Some(ProvenQuantity {
                amount: 40,
                unit: ProvenQuantityUnit::BundleHours,
                evidence_reference: evidence_identity,
                period: 1,
                scope: [9u8; 32],
            }),
            workspace_hourly_rate: Some(workspace_quote),
            directory_count: Some(ProvenQuantity {
                amount: 1,
                unit: ProvenQuantityUnit::DirectoryCount,
                evidence_reference: evidence_identity,
                period: 1,
                scope: [9u8; 32],
            }),
            directory_monthly_rate: Some(directory_quote),
        };
        proof! {
            reveal(specs::proof_pricing_evidence);
            reveal(specs::proof_price_quote);
            reveal(specs::proof_price_date);
            reveal(specs::proof_digest);
            reveal(PriceQuote::from_parts_spec);
            reveal(PriceQuote::parts);
            assert(workspace_quote.parts() =~= specs::proof_price_quote(
                25,
                [85, 83, 68],
                PriceUnit::BundleHour,
                PriceService::WorkSpaces,
                specs::proof_price_date(120),
                specs::proof_digest(9),
                1,
                None,
            ).parts());
            assert(directory_quote.parts() =~= specs::proof_price_quote(
                1500,
                directory_quote.currency,
                PriceUnit::DirectoryMonth,
                PriceService::DirectoryService,
                specs::proof_price_date(120),
                pricing_scope,
                1,
                Some(DirectoryEdition::SimpleAd),
            ).parts());
            assert(directory_quote =~= specs::proof_price_quote(
                1500,
                [85, 83, 68],
                PriceUnit::DirectoryMonth,
                PriceService::DirectoryService,
                specs::proof_price_date(120),
                pricing_scope,
                1,
                Some(DirectoryEdition::SimpleAd),
            ));
            assert(workspace_quote.amount_micros_spec() == 25);
            assert(workspace_quote.currency_spec()                 =~= [85, 83, 68]);
            assert(workspace_quote.unit_spec() == PriceUnit::BundleHour);
            assert(workspace_quote.service_spec() == PriceService::WorkSpaces);
            assert(workspace_quote.source_document_sha256_spec() =~= specs::proof_digest(3));
            assert(workspace_quote.source_date_spec() == specs::proof_price_date(110));
            assert(workspace_quote.effective_date_spec() == specs::proof_price_date(100));
            assert(workspace_quote.assessment_date_spec() == specs::proof_price_date(120));
            assert(workspace_quote.scope_spec() =~= specs::proof_digest(9));
            assert(workspace_quote.period_spec() == 1);
            assert(workspace_quote.dimension_is_unambiguous_spec());
            assert(directory_quote.amount_micros_spec() == 1500);
            assert(directory_quote.currency_spec()                 =~= [85, 83, 68]);
            assert(directory_quote.unit_spec() == PriceUnit::DirectoryMonth);
            assert(directory_quote.service_spec() == PriceService::DirectoryService);
            assert(directory_quote.source_document_sha256_spec() =~= specs::proof_digest(3));
            assert(directory_quote.source_date_spec() == specs::proof_price_date(110));
            assert(directory_quote.effective_date_spec() == specs::proof_price_date(100));
            assert(directory_quote.assessment_date_spec() == specs::proof_price_date(120));
            assert(directory_quote.scope_spec() =~= specs::proof_digest(9));
            assert(directory_quote.period_spec() == 1);
            assert(directory_quote.directory_edition_spec() == Some(DirectoryEdition::SimpleAd));
            assert(directory_quote.dimension_is_unambiguous_spec());
            let expected_pricing = specs::proof_pricing_evidence(
                40,
                25,
                1500,
                specs::proof_digest(7),
                1,
                specs::proof_digest(9),
                Some(DirectoryEdition::SimpleAd),
            );
            assert(pricing_evidence.unused_hours.unwrap().amount == expected_pricing.unused_hours.unwrap().amount);
            assert(pricing_evidence.unused_hours.unwrap().unit == expected_pricing.unused_hours.unwrap().unit);
            assert(pricing_evidence.unused_hours.unwrap().evidence_reference =~= expected_pricing.unused_hours.unwrap().evidence_reference);
            assert(pricing_evidence.unused_hours.unwrap().period == expected_pricing.unused_hours.unwrap().period);
            assert(pricing_evidence.unused_hours.unwrap().scope =~= expected_pricing.unused_hours.unwrap().scope);
            assert(pricing_evidence.workspace_hourly_rate.unwrap().parts()
                == expected_pricing.workspace_hourly_rate.unwrap().parts());
            assert(pricing_evidence.directory_count.unwrap().amount == expected_pricing.directory_count.unwrap().amount);
            assert(pricing_evidence.directory_count.unwrap().unit == expected_pricing.directory_count.unwrap().unit);
            assert(pricing_evidence.directory_count.unwrap().evidence_reference =~= expected_pricing.directory_count.unwrap().evidence_reference);
            assert(pricing_evidence.directory_count.unwrap().period == expected_pricing.directory_count.unwrap().period);
            assert(pricing_evidence.directory_count.unwrap().scope =~= expected_pricing.directory_count.unwrap().scope);
            assert(pricing_evidence.directory_monthly_rate.unwrap().parts()
                == expected_pricing.directory_monthly_rate.unwrap().parts());
            assert(pricing_evidence.unused_hours.unwrap().amount == expected_pricing.unused_hours.unwrap().amount);
            assert(pricing_evidence.unused_hours.unwrap().unit == expected_pricing.unused_hours.unwrap().unit);
            assert(pricing_evidence.unused_hours.unwrap().evidence_reference =~= expected_pricing.unused_hours.unwrap().evidence_reference);
            assert(pricing_evidence.unused_hours.unwrap().period == expected_pricing.unused_hours.unwrap().period);
            assert(pricing_evidence.unused_hours.unwrap().scope =~= expected_pricing.unused_hours.unwrap().scope);
            assert(pricing_evidence.workspace_hourly_rate.unwrap().parts() =~= expected_pricing.workspace_hourly_rate.unwrap().parts());
            assert(pricing_evidence.directory_count.unwrap().amount == expected_pricing.directory_count.unwrap().amount);
            assert(pricing_evidence.directory_count.unwrap().unit == expected_pricing.directory_count.unwrap().unit);
            assert(pricing_evidence.directory_count.unwrap().evidence_reference =~= expected_pricing.directory_count.unwrap().evidence_reference);
            assert(pricing_evidence.directory_count.unwrap().period == expected_pricing.directory_count.unwrap().period);
            assert(pricing_evidence.directory_count.unwrap().scope =~= expected_pricing.directory_count.unwrap().scope);
            assert(pricing_evidence.directory_monthly_rate.unwrap().parts() =~= expected_pricing.directory_monthly_rate.unwrap().parts());
        }
    let evidence = SubjectEvidence {
        kind: SubjectKind::Workspace,
        evidence_reference: Some([7u8; 32]),
        period: Some(1),
        pricing_scope: Some([9u8; 32]),
        pricing_as_of: Some(assessment_date),
        workspace_state: WorkspaceState::Stopped,
        workspace_sessions: None,
        billed_workspace_hours: None,
        directory_state: DirectoryState::Unknown,
        edition: None,
        active_dependencies: Some(0),
        retention_locked: locked,
        scope: DependencyScope::Unknown,
    };
        let rates = ResolvedRates {
            unused_bundle_hours: Some(40),
            rate_per_hour_month: Some(25),
            directory_fee: Some(DirectoryRate {
                edition: DirectoryEdition::SimpleAd,
                fee_per_month: 1500,
            }),
            pricing_evidence: Some(pricing_evidence),
        };
        #[cfg(inventory_verus)]
        proof! {
            reveal(specs::proof_pricing_evidence);
            reveal(specs::proof_price_quote);
            reveal(specs::proof_price_date);
            reveal(specs::proof_digest);
            reveal(PriceQuote::from_parts_spec);
            reveal(PriceQuote::parts);
            assert(workspace_quote.parts() =~= specs::proof_price_quote(
                25,
                [85, 83, 68],
                PriceUnit::BundleHour,
                PriceService::WorkSpaces,
                specs::proof_price_date(120),
                specs::proof_digest(9),
                1,
                None,
            ).parts());
            assert(directory_quote.parts() =~= specs::proof_price_quote(
                1500,
                directory_quote.currency,
                PriceUnit::DirectoryMonth,
                PriceService::DirectoryService,
                specs::proof_price_date(120),
                pricing_scope,
                1,
                Some(DirectoryEdition::SimpleAd),
            ).parts());
        }
        let fixture = VerifierFixture { evidence, rates };
        proof! {
            fixture.rates.pricing_evidence.unwrap().workspace_hourly_rate.unwrap().accessors_match_parts();
            fixture.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().accessors_match_parts();
        }
        fixture
    }

    pub fn verifier_directory_fixture(
        dependencies: i128,
    ) -> (result: VerifierFixture)
        ensures
            result.evidence.kind == SubjectKind::Directory,
            result.evidence.evidence_reference =~= Some(specs::proof_digest(7)),
            result.evidence.period == Some(1u64),
            result.evidence.pricing_scope =~= Some(specs::proof_digest(9)),
            result.evidence.pricing_as_of == Some(specs::proof_price_date(120)),
            result.evidence.scope == DependencyScope::DirectoryScope,
            result.evidence.directory_state == DirectoryState::Active,
            result.evidence.edition == Some(DirectoryEdition::SimpleAd),
            result.evidence.active_dependencies == Some(dependencies),
            result.evidence.retention_locked == false,
            result.rates.unused_bundle_hours == None::<i128>,
            result.rates.rate_per_hour_month == None::<i128>,
            result.rates.directory_fee == Some(DirectoryRate {
                edition: DirectoryEdition::SimpleAd,
                fee_per_month: 1500,
            }),
            result.rates.pricing_evidence.is_some(),
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().amount_micros() == 1500,
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().currency()                 =~= [85, 83, 68],
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().unit() == PriceUnit::DirectoryMonth,
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().service() == PriceService::DirectoryService,
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().source_document_sha256() =~= specs::proof_digest(3),
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().source_date() == specs::proof_price_date(110),
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().effective_date() == specs::proof_price_date(100),
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().assessment_date() == specs::proof_price_date(120),
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().scope() =~= specs::proof_digest(9),
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().period() == 1,
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().directory_edition() == Some(DirectoryEdition::SimpleAd),
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().dimension_is_unambiguous(),
            result.rates.pricing_evidence.unwrap().unused_hours.is_some(),
            result.rates.pricing_evidence.unwrap().workspace_hourly_rate.is_some(),
            result.rates.pricing_evidence.unwrap().workspace_hourly_rate.unwrap().amount_micros() == 25,
            result.rates.pricing_evidence.unwrap().workspace_hourly_rate.unwrap().currency()                 =~= [85, 83, 68],
            result.rates.pricing_evidence.unwrap().workspace_hourly_rate.unwrap().unit() == PriceUnit::BundleHour,
            result.rates.pricing_evidence.unwrap().workspace_hourly_rate.unwrap().service() == PriceService::WorkSpaces,
            result.rates.pricing_evidence.unwrap().workspace_hourly_rate.unwrap().source_document_sha256() =~= specs::proof_digest(3),
            result.rates.pricing_evidence.unwrap().workspace_hourly_rate.unwrap().source_date() == specs::proof_price_date(110),
            result.rates.pricing_evidence.unwrap().workspace_hourly_rate.unwrap().effective_date() == specs::proof_price_date(100),
            result.rates.pricing_evidence.unwrap().workspace_hourly_rate.unwrap().assessment_date() == specs::proof_price_date(120),
            result.rates.pricing_evidence.unwrap().workspace_hourly_rate.unwrap().scope() =~= specs::proof_digest(9),
            result.rates.pricing_evidence.unwrap().workspace_hourly_rate.unwrap().period() == 1,
            result.rates.pricing_evidence.unwrap().workspace_hourly_rate.unwrap().dimension_is_unambiguous(),
            result.rates.pricing_evidence.unwrap().directory_count.is_some(),
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.is_some(),
            result.rates.pricing_evidence.unwrap().unused_hours.unwrap().amount == 40,
            result.rates.pricing_evidence.unwrap().unused_hours.unwrap().unit == ProvenQuantityUnit::BundleHours,
            result.rates.pricing_evidence.unwrap().unused_hours.unwrap().evidence_reference =~= specs::proof_digest(7),
            result.rates.pricing_evidence.unwrap().unused_hours.unwrap().period == 1,
            result.rates.pricing_evidence.unwrap().unused_hours.unwrap().scope =~= specs::proof_digest(9),
            result.rates.pricing_evidence.unwrap().workspace_hourly_rate.unwrap().parts().0 == 25,
            result.rates.pricing_evidence.unwrap().directory_count.unwrap().amount == 1,
            result.rates.pricing_evidence.unwrap().directory_count.unwrap().unit == ProvenQuantityUnit::DirectoryCount,
            result.rates.pricing_evidence.unwrap().directory_count.unwrap().evidence_reference =~= specs::proof_digest(7),
            result.rates.pricing_evidence.unwrap().directory_count.unwrap().period == 1,
            result.rates.pricing_evidence.unwrap().directory_count.unwrap().scope =~= specs::proof_digest(9),
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().parts().0 == 1500,
            result.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().parts().12 == Some(DirectoryEdition::SimpleAd),
    {
        let fixture = verifier_fixture(false);
        let mut evidence = fixture.evidence;
        let rates = fixture.rates;
        evidence.kind = SubjectKind::Directory;
        evidence.workspace_state = WorkspaceState::Unknown;
        evidence.scope = DependencyScope::DirectoryScope;
        evidence.directory_state = DirectoryState::Active;
        evidence.edition = Some(DirectoryEdition::SimpleAd);
        evidence.active_dependencies = Some(dependencies);
        evidence.retention_locked = false;
        let pricing_evidence = rates.pricing_evidence.unwrap();
        #[cfg(inventory_verus)]
        proof! {
            reveal(specs::proof_pricing_evidence);
            reveal(specs::proof_price_quote);
            reveal(specs::proof_price_date);
            reveal(specs::proof_digest);
            reveal(PriceQuote::from_parts_spec);
            reveal(PriceQuote::parts);
            assert(pricing_evidence.directory_monthly_rate.unwrap().parts().12 == Some(DirectoryEdition::SimpleAd));
        }
        let rates = ResolvedRates {
            unused_bundle_hours: None,
            rate_per_hour_month: None,
            directory_fee: Some(DirectoryRate {
                edition: DirectoryEdition::SimpleAd,
                fee_per_month: 1500,
            }),
            pricing_evidence: Some(pricing_evidence),
        };
        let fixture = VerifierFixture { evidence, rates };
        proof! {
            fixture.rates.pricing_evidence.unwrap().workspace_hourly_rate.unwrap().accessors_match_parts();
            fixture.rates.pricing_evidence.unwrap().directory_monthly_rate.unwrap().accessors_match_parts();
        }
        fixture
    }
}
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == specs::quantities_valid_spec(check, evidence)))]
#[must_use]
pub fn quantities_valid(check: CheckId, evidence: SubjectEvidence) -> bool {
    match check {
        CheckId::IdleWorkspace => true,
        CheckId::UnusedDirectory => match evidence.active_dependencies {
            Some(dependencies) => dependencies >= 0,
            None => true,
        },
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == specs::workspace_billing_matches(*evidence, *rates)))]
fn workspace_billing_matches(evidence: &SubjectEvidence, rates: &ResolvedRates) -> bool {
    match evidence.billed_workspace_hours {
        Some(hours) => rates.unused_bundle_hours == Some(hours),
        None => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == specs::check_accepts_kind_spec(check, kind)))]
#[must_use]
pub fn check_accepts_kind(check: CheckId, kind: SubjectKind) -> bool {
    matches!(
        (check, kind),
        (CheckId::IdleWorkspace, SubjectKind::Workspace)
            | (CheckId::UnusedDirectory, SubjectKind::Directory)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == specs::remediation_for_spec(check)))]
#[must_use]
pub fn remediation_for(check: CheckId) -> Remediation {
    match check {
        CheckId::IdleWorkspace => Remediation::StopWorkspace,
        CheckId::UnusedDirectory => Remediation::DeleteDirectory,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == specs::checked_mul_spec(left, right)))]
fn checked_mul(left: i128, right: i128) -> Option<i128> {
    let result = flux_core::checked_mul(left, right);
    #[cfg(inventory_verus)]
    proof! {
        assert(result == specs::checked_mul_spec(left, right));
    }
    result
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(evidence: SubjectEvidence, rates: ResolvedRates, days: i128) -> Classification))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == specs::classify_idle_workspace_spec(evidence, rates, days)))]
#[must_use]
pub fn classify_idle_workspace(
    evidence: SubjectEvidence,
    rates: ResolvedRates,
    days: i128,
) -> Classification {
    let (hours, rate) = match flux_core::workspace_rate_state(
        rates.unused_bundle_hours.is_some(),
        rates.unused_bundle_hours.unwrap_or(0),
        rates.rate_per_hour_month.is_some(),
        rates.rate_per_hour_month.unwrap_or(0),
    ) {
        0 => {
            let result = Classification::NotAssessed(NotAssessedReason::MissingUnusedHours);
            #[cfg(inventory_verus)]
            proof! {
                assert(result == specs::classify_idle_workspace_spec(evidence, rates, days)) by {
                    reveal(specs::classify_idle_workspace_spec);
                }
            }
            return result;
        }
        1 => {
            let result = Classification::NotAssessed(NotAssessedReason::MissingHourRate);
            #[cfg(inventory_verus)]
            proof! {
                assert(result == specs::classify_idle_workspace_spec(evidence, rates, days)) by {
                    reveal(specs::classify_idle_workspace_spec);
                }
            }
            return result;
        }
        2 => {
            let result = Classification::NotAssessed(NotAssessedReason::InvalidRate);
            #[cfg(inventory_verus)]
            proof! {
                assert(result == specs::classify_idle_workspace_spec(evidence, rates, days)) by {
                    reveal(specs::classify_idle_workspace_spec);
                }
            }
            return result;
        }
        3 => match (rates.unused_bundle_hours, rates.rate_per_hour_month) {
            (Some(hours), Some(rate)) => (hours, rate),
            _ => {
                let result = Classification::NotAssessed(NotAssessedReason::PriceQuoteUnresolved);
                #[cfg(inventory_verus)]
                proof! {
                    assert(result == specs::classify_idle_workspace_spec(evidence, rates, days)) by {
                        reveal(specs::classify_idle_workspace_spec);
                    }
                }
                return result;
            }
        },
        _ => {
            let result = Classification::NotAssessed(NotAssessedReason::InvalidRate);
            #[cfg(inventory_verus)]
            proof! {
                assert(result == specs::classify_idle_workspace_spec(evidence, rates, days)) by {
                    reveal(specs::classify_idle_workspace_spec);
                }
            }
            return result;
        }
    };
    let savings = match checked_mul(hours, rate) {
        Some(total) => total,
        None => {
            let result = Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
            #[cfg(inventory_verus)]
            proof! {
                assert(result == specs::classify_idle_workspace_spec(evidence, rates, days)) by {
                    reveal(specs::classify_idle_workspace_spec);
                    reveal(specs::checked_mul_spec);
                }
            }
            return result;
        }
    };
    if savings <= 0 {
        let result = Classification::BelowThreshold { unused_days: days };
        #[cfg(inventory_verus)]
        proof! {
            assert(result == specs::classify_idle_workspace_spec(evidence, rates, days)) by {
                reveal(specs::classify_idle_workspace_spec);
            }
        }
        return result;
    }
    if !workspace_billing_matches(&evidence, &rates) {
        let result = Classification::NotAssessed(NotAssessedReason::PricingEvidenceMismatch);
        #[cfg(inventory_verus)]
        proof! {
            assert(result == specs::classify_idle_workspace_spec(evidence, rates, days)) by {
                reveal(specs::classify_idle_workspace_spec);
            }
        }
        return result;
    }
    let remediation = if evidence.retention_locked {
        None
    } else {
        Some(remediation_for(CheckId::IdleWorkspace))
    };
    let result = Classification::Priced {
        monthly_savings: savings,
        remediation,
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == specs::classify_idle_workspace_spec(evidence, rates, days)) by {
            reveal(specs::classify_idle_workspace_spec);
        }
    }
    result
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(evidence: SubjectEvidence, rates: ResolvedRates) -> Classification))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == specs::classify_unused_directory_spec(evidence, rates)))]
fn classify_unused_directory(evidence: SubjectEvidence, rates: ResolvedRates) -> Classification {
    let Some(evidence_edition) = evidence.edition else {
        let result = Classification::NotAssessed(NotAssessedReason::MissingDirectoryEdition);
        #[cfg(inventory_verus)]
        proof! {
            assert(result == specs::classify_unused_directory_spec(evidence, rates)) by {
                reveal(specs::classify_unused_directory_spec);
            }
        }
        return result;
    };
    let dependency_count = evidence.active_dependencies.unwrap_or(0);
    match flux_core::directory_dependency_state(
        evidence.active_dependencies.is_some(),
        dependency_count,
    ) {
        0 => {
            let result = Classification::NotAssessed(NotAssessedReason::MissingDependencyScope);
            #[cfg(inventory_verus)]
            proof! {
                assert(result == specs::classify_unused_directory_spec(evidence, rates)) by {
                    reveal(specs::classify_unused_directory_spec);
                }
            }
            return result;
        }
        1 => {
            let result = Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            #[cfg(inventory_verus)]
            proof! {
                assert(result == specs::classify_unused_directory_spec(evidence, rates)) by {
                    reveal(specs::classify_unused_directory_spec);
                }
            }
            return result;
        }
        2 => {
            let result = Classification::NotEligible;
            #[cfg(inventory_verus)]
            proof! {
                assert(result == specs::classify_unused_directory_spec(evidence, rates)) by {
                    reveal(specs::classify_unused_directory_spec);
                    assert(evidence.active_dependencies == Some(dependency_count));
                }
            }
            return result;
        }
        3 => dependency_count,
        _ => return Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
    };
    let Some(directory_rate) = rates.directory_fee else {
        let result = Classification::NotAssessed(NotAssessedReason::MissingDirectoryFee);
        #[cfg(inventory_verus)]
        proof! {
            assert(result == specs::classify_unused_directory_spec(evidence, rates)) by {
                reveal(specs::classify_unused_directory_spec);
            }
        }
        return result;
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(rates.directory_fee == Some(directory_rate));
        reveal(specs::classify_unused_directory_spec);
    }
    if directory_rate.edition != evidence_edition {
        let result = Classification::NotAssessed(NotAssessedReason::DirectoryEditionMismatch);
        #[cfg(inventory_verus)]
        proof! {
            assert(result == specs::classify_unused_directory_spec(evidence, rates)) by {
                reveal(specs::classify_unused_directory_spec);
            }
        }
        return result;
    }
    let fee = directory_rate.fee_per_month;
    if !flux_core::directory_fee_admissible(fee) {
        let result = Classification::NotAssessed(NotAssessedReason::InvalidRate);
        #[cfg(inventory_verus)]
        proof! {
            assert(result == specs::classify_unused_directory_spec(evidence, rates)) by {
                reveal(specs::classify_unused_directory_spec);
            }
        }
        return result;
    }
    if !flux_core::directory_priceable(
        fee,
        dependency_count,
        directory_rate.edition == evidence_edition,
    ) {
        let result = Classification::BelowThreshold { unused_days: 0 };
        #[cfg(inventory_verus)]
        proof! {
            reveal(specs::classify_unused_directory_spec);
            assert(fee <= 0 ==> directory_rate.fee_per_month <= 0);
            assert(result == specs::classify_unused_directory_spec(evidence, rates));
        }
        return result;
    }
    let remediation = if evidence.retention_locked {
        None
    } else {
        Some(remediation_for(CheckId::UnusedDirectory))
    };
    let result = Classification::Priced {
        monthly_savings: fee,
        remediation,
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == specs::classify_unused_directory_spec(evidence, rates)) by {
            reveal(specs::classify_unused_directory_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == specs::classify_spec(check, evidence, rates)))]
#[must_use]
pub fn classify(check: CheckId, evidence: SubjectEvidence, rates: ResolvedRates) -> Classification {
    #[cfg(inventory_verus)]
    proof! {
        reveal(specs::classify_spec);
        reveal(specs::check_accepts_kind_spec);
        reveal(specs::classify_idle_workspace_spec);
        reveal(specs::classify_unused_directory_spec);
        reveal(specs::pricing_evidence_reason);
        reveal(specs::pricing_evidence_reason_with_scope);
        reveal(specs::proof_digest);
        reveal(specs::validate_quantity_public);
        reveal(specs::validate_quote_public);
        reveal(specs::price_quote_well_formed);
    }
    if !check_accepts_kind(check, evidence.kind) {
        let result = Classification::NotEligible;
        #[cfg(inventory_verus)]
        proof! {
            reveal(specs::classify_spec);
            reveal(specs::check_accepts_kind_spec);
            reveal(specs::classify_idle_workspace_spec);
            reveal(specs::classify_unused_directory_spec);
            assert(result == specs::classify_spec(check, evidence, rates));
        }
        return result;
    }
    if evidence.evidence_reference.is_none() || evidence.period.is_none() {
        let result = Classification::NotAssessed(NotAssessedReason::MissingEvidenceIdentity);
        #[cfg(inventory_verus)]
        proof! {
            reveal(specs::classify_spec);
            reveal(specs::check_accepts_kind_spec);
            reveal(specs::classify_idle_workspace_spec);
            reveal(specs::classify_unused_directory_spec);
            assert(result == specs::classify_spec(check, evidence, rates));
        }
        return result;
    }
    let classification = match check {
        CheckId::IdleWorkspace => match evidence.workspace_state {
            WorkspaceState::Unknown => {
                Classification::NotAssessed(NotAssessedReason::WorkspaceStateUnknown)
            }
            WorkspaceState::Running => match evidence.workspace_sessions {
                None => {
                    Classification::NotAssessed(NotAssessedReason::MissingWorkspaceSessionEvidence)
                }
                Some(sessions) if sessions.owner_standby.is_none() => {
                    Classification::NotAssessed(NotAssessedReason::MissingWorkspaceSessionEvidence)
                }
                Some(sessions)
                    if sessions.complete_daily_periods < 0
                        || sessions.connection_attempts < 0
                        || sessions.connection_successes < 0 =>
                {
                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                }
                Some(sessions)
                    if !flux_core::workspace_observation_complete(
                        sessions.complete_daily_periods,
                    ) =>
                {
                    Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
                }
                Some(sessions)
                    if sessions.owner_standby == Some(true)
                        || sessions.connection_attempts > 0
                        || sessions.connection_successes > 0 =>
                {
                    Classification::NotEligible
                }
                Some(_) => match evidence.billed_workspace_hours {
                    None => Classification::NotAssessed(
                        NotAssessedReason::MissingWorkspaceBillingEvidence,
                    ),
                    Some(billed) if billed < 0 => {
                        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                    }
                    Some(_) => classify_idle_workspace(evidence, rates, 30),
                },
            },
            WorkspaceState::Stopped => Classification::NotEligible,
        },
        CheckId::UnusedDirectory => {
            if evidence.edition.is_none() {
                let result =
                    Classification::NotAssessed(NotAssessedReason::MissingDirectoryEdition);
                #[cfg(inventory_verus)]
                proof! {
                    reveal(specs::classify_spec);
                    reveal(specs::check_accepts_kind_spec);
                    reveal(specs::classify_idle_workspace_spec);
                    reveal(specs::classify_unused_directory_spec);
                    assert(result == specs::classify_spec(check, evidence, rates));
                }
                return result;
            }
            if evidence.scope != DependencyScope::DirectoryScope
                || evidence.active_dependencies.is_none()
            {
                let result = Classification::NotAssessed(NotAssessedReason::MissingDependencyScope);
                #[cfg(inventory_verus)]
                proof! {
                    reveal(specs::classify_spec);
                    reveal(specs::check_accepts_kind_spec);
                    reveal(specs::classify_idle_workspace_spec);
                    reveal(specs::classify_unused_directory_spec);
                    assert(result == specs::classify_spec(check, evidence, rates));
                }
                return result;
            }
            match evidence.directory_state {
                DirectoryState::Unknown => {
                    let result =
                        Classification::NotAssessed(NotAssessedReason::DirectoryStateUnknown);
                    #[cfg(inventory_verus)]
                    proof! {
                        reveal(specs::classify_spec);
                        reveal(specs::check_accepts_kind_spec);
                        reveal(specs::classify_idle_workspace_spec);
                        reveal(specs::classify_unused_directory_spec);
                        assert(result == specs::classify_spec(check, evidence, rates));
                    }
                    result
                }
                DirectoryState::Deleted => {
                    let result = Classification::NotEligible;
                    #[cfg(inventory_verus)]
                    proof! {
                        reveal(specs::classify_spec);
                        reveal(specs::check_accepts_kind_spec);
                        reveal(specs::classify_idle_workspace_spec);
                        reveal(specs::classify_unused_directory_spec);
                        reveal(specs::pricing_evidence_reason);
                        reveal(specs::pricing_evidence_reason_with_scope);
                        reveal(specs::validate_quantity_public);
                        reveal(specs::validate_quote_public);
                        reveal(specs::price_quote_well_formed);
                        assert(result == specs::classify_spec(check, evidence, rates));
                    }
                    result
                }
                DirectoryState::Active => {
                    if !quantities_valid(CheckId::UnusedDirectory, evidence) {
                        let result =
                            Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
                        #[cfg(inventory_verus)]
                        proof! {
                            reveal(specs::classify_spec);
                            reveal(specs::check_accepts_kind_spec);
                            reveal(specs::classify_idle_workspace_spec);
                            reveal(specs::classify_unused_directory_spec);
                            assert(result == specs::classify_spec(check, evidence, rates));
                        }
                        result
                    } else {
                        classify_unused_directory(evidence, rates)
                    }
                }
            }
        }
    };
    if matches!(classification, Classification::Priced { .. }) {
        return match pricing_evidence_reason_exec(check, evidence, rates) {
            Some(reason) => Classification::NotAssessed(reason),
            None => classification,
        };
    }
    classification
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == specs::pricing_evidence_reason(check, evidence, rates)))]
fn pricing_evidence_reason_exec(
    check: CheckId,
    evidence: SubjectEvidence,
    rates: ResolvedRates,
) -> Option<NotAssessedReason> {
    #[cfg(inventory_verus)]
    proof! {
        reveal(specs::pricing_evidence_reason);
        reveal(specs::pricing_evidence_reason_with_scope);
        reveal(specs::proof_digest);
        reveal(specs::validate_quantity_public);
        reveal(specs::validate_quote_public);
        reveal(specs::price_quote_well_formed);
    }
    let Some(scope) = evidence.pricing_scope else {
        let result = Some(NotAssessedReason::MissingPricingScope);
        #[cfg(inventory_verus)]
        proof! {
            assert(result == specs::pricing_evidence_reason(check, evidence, rates)) by {
                reveal(specs::pricing_evidence_reason);
                reveal(specs::pricing_evidence_reason_with_scope);
            }
        }
        return result;
    };
    if digest_bytes_equal(&scope, &[0; 32]) {
        let result = Some(NotAssessedReason::MissingPricingScope);
        #[cfg(inventory_verus)]
        proof! {
            assert(specs::pricing_evidence_reason_with_scope(check, evidence, rates, scope) == Some(NotAssessedReason::MissingPricingScope)) by {
                reveal(specs::pricing_evidence_reason_with_scope);
            }
        }
        #[cfg(inventory_verus)]
        proof! {
            assert(result == specs::pricing_evidence_reason(check, evidence, rates)) by {
                reveal(specs::pricing_evidence_reason);
                reveal(specs::pricing_evidence_reason_with_scope);
            }
        }
        return result;
    }
    let Some(as_of) = evidence.pricing_as_of else {
        let result = Some(NotAssessedReason::MissingPricingDate);
        #[cfg(inventory_verus)]
        proof! {
            assert(result == specs::pricing_evidence_reason(check, evidence, rates)) by {
                reveal(specs::pricing_evidence_reason);
                reveal(specs::pricing_evidence_reason_with_scope);
            }
        }
        return result;
    };
    let Some(identity) = evidence.evidence_reference else {
        let result = Some(NotAssessedReason::MissingEvidenceIdentity);
        #[cfg(inventory_verus)]
        proof! {
            assert(result == specs::pricing_evidence_reason(check, evidence, rates)) by {
                reveal(specs::pricing_evidence_reason);
                reveal(specs::pricing_evidence_reason_with_scope);
            }
        }
        return result;
    };
    if digest_bytes_equal(&identity, &[0; 32]) {
        let result = Some(NotAssessedReason::MissingEvidenceIdentity);
        #[cfg(inventory_verus)]
        proof! {
            assert(specs::pricing_evidence_reason_with_scope(check, evidence, rates, scope) == Some(NotAssessedReason::MissingEvidenceIdentity)) by {
                reveal(specs::pricing_evidence_reason_with_scope);
            }
        }
        #[cfg(inventory_verus)]
        proof! {
            assert(result == specs::pricing_evidence_reason(check, evidence, rates)) by {
                reveal(specs::pricing_evidence_reason);
                reveal(specs::pricing_evidence_reason_with_scope);
            }
        }
        return result;
    }
    let Some(period) = evidence.period else {
        let result = Some(NotAssessedReason::MissingEvidenceIdentity);
        #[cfg(inventory_verus)]
        proof! {
            assert(result == specs::pricing_evidence_reason(check, evidence, rates)) by {
                reveal(specs::pricing_evidence_reason);
                reveal(specs::pricing_evidence_reason_with_scope);
            }
        }
        return result;
    };
    let Some(pricing) = rates.pricing_evidence else {
        let result = Some(NotAssessedReason::PriceQuoteUnresolved);
        #[cfg(inventory_verus)]
        proof! {
            assert(result == specs::pricing_evidence_reason(check, evidence, rates)) by {
                reveal(specs::pricing_evidence_reason);
                reveal(specs::pricing_evidence_reason_with_scope);
            }
        }
        return result;
    };
    match check {
        CheckId::IdleWorkspace => {
            let Some(quantity) = pricing.unused_hours else {
                let result = Some(NotAssessedReason::MissingProvenQuantity);
                #[cfg(inventory_verus)]
                proof! {
                    assert(result == specs::pricing_evidence_reason(check, evidence, rates)) by {
                        reveal(specs::pricing_evidence_reason);
                        reveal(specs::pricing_evidence_reason_with_scope);
                    }
                }
                return result;
            };
            let Some(quote) = pricing.workspace_hourly_rate else {
                let result = Some(NotAssessedReason::PriceQuoteUnresolved);
                #[cfg(inventory_verus)]
                proof! {
                    assert(result == specs::pricing_evidence_reason(check, evidence, rates)) by {
                        reveal(specs::pricing_evidence_reason);
                        reveal(specs::pricing_evidence_reason_with_scope);
                    }
                }
                return result;
            };
            if let Some(reason) = validate_quantity_exec(
                quantity,
                ProvenQuantityUnit::BundleHours,
                identity,
                period,
                scope,
            ) {
                let result = Some(reason);
                #[cfg(inventory_verus)]
                proof! {
                    assert(result == specs::pricing_evidence_reason(check, evidence, rates)) by {
                        reveal(specs::pricing_evidence_reason);
                        reveal(specs::pricing_evidence_reason_with_scope);
                        reveal(specs::validate_quantity_public);
                    }
                }
                return result;
            }
            if let Some(reason) = validate_quote_exec(
                quote,
                PriceUnit::BundleHour,
                PriceService::WorkSpaces,
                as_of,
                scope,
                period,
            ) {
                let result = Some(reason);
                #[cfg(inventory_verus)]
                proof! {
                    assert(result == specs::pricing_evidence_reason(check, evidence, rates)) by {
                        reveal(specs::pricing_evidence_reason);
                        reveal(specs::pricing_evidence_reason_with_scope);
                        reveal(specs::validate_quote_public);
                        reveal(specs::price_quote_well_formed);
                    }
                }
                return result;
            }
            if Some(quantity.amount) != rates.unused_bundle_hours
                || Some(quote.amount_micros) != rates.rate_per_hour_month
            {
                let result = Some(NotAssessedReason::PricingEvidenceMismatch);
                #[cfg(inventory_verus)]
                proof! {
                    assert(result == specs::pricing_evidence_reason(check, evidence, rates)) by {
                        reveal(specs::pricing_evidence_reason);
                        reveal(specs::pricing_evidence_reason_with_scope);
                        reveal(specs::validate_quantity_public);
                        reveal(specs::validate_quote_public);
                        reveal(specs::price_quote_well_formed);
                    }
                }
                return result;
            }
            let result = None;
            #[cfg(inventory_verus)]
            proof! {
                assert(result == specs::pricing_evidence_reason(check, evidence, rates)) by {
                    reveal(specs::pricing_evidence_reason);
                    reveal(specs::pricing_evidence_reason_with_scope);
                    reveal(specs::validate_quantity_public);
                    reveal(specs::validate_quote_public);
                    reveal(specs::price_quote_well_formed);
                }
            }
            result
        }
        CheckId::UnusedDirectory => {
            let Some(evidence_edition) = evidence.edition else {
                let result = Some(NotAssessedReason::MissingDirectoryEdition);
                #[cfg(inventory_verus)]
                proof! {
                    assert(result == specs::pricing_evidence_reason(check, evidence, rates)) by {
                        reveal(specs::pricing_evidence_reason);
                        reveal(specs::pricing_evidence_reason_with_scope);
                    }
                }
                return result;
            };
            let Some(quantity) = pricing.directory_count else {
                let result = Some(NotAssessedReason::MissingProvenQuantity);
                #[cfg(inventory_verus)]
                proof! {
                    assert(result == specs::pricing_evidence_reason(check, evidence, rates)) by {
                        reveal(specs::pricing_evidence_reason);
                        reveal(specs::pricing_evidence_reason_with_scope);
                    }
                }
                return result;
            };
            let Some(quote) = pricing.directory_monthly_rate else {
                let result = Some(NotAssessedReason::PriceQuoteUnresolved);
                #[cfg(inventory_verus)]
                proof! {
                    assert(result == specs::pricing_evidence_reason(check, evidence, rates)) by {
                        reveal(specs::pricing_evidence_reason);
                        reveal(specs::pricing_evidence_reason_with_scope);
                    }
                }
                return result;
            };
            if let Some(reason) = validate_quantity_exec(
                quantity,
                ProvenQuantityUnit::DirectoryCount,
                identity,
                period,
                scope,
            ) {
                let result = Some(reason);
                #[cfg(inventory_verus)]
                proof! {
                    assert(result == specs::pricing_evidence_reason(check, evidence, rates)) by {
                        reveal(specs::pricing_evidence_reason);
                        reveal(specs::pricing_evidence_reason_with_scope);
                        reveal(specs::validate_quantity_public);
                    }
                }
                return result;
            }
            if let Some(reason) = validate_quote_exec(
                quote,
                PriceUnit::DirectoryMonth,
                PriceService::DirectoryService,
                as_of,
                scope,
                period,
            ) {
                let result = Some(reason);
                #[cfg(inventory_verus)]
                proof! {
                    assert(result == specs::pricing_evidence_reason(check, evidence, rates)) by {
                        reveal(specs::pricing_evidence_reason);
                        reveal(specs::pricing_evidence_reason_with_scope);
                        reveal(specs::validate_quote_public);
                        reveal(specs::price_quote_well_formed);
                    }
                }
                return result;
            }
            let Some(rate) = rates.directory_fee else {
                let result = Some(NotAssessedReason::MissingDirectoryFee);
                #[cfg(inventory_verus)]
                proof! {
                    assert(result == specs::pricing_evidence_reason(check, evidence, rates)) by {
                        reveal(specs::pricing_evidence_reason);
                        reveal(specs::pricing_evidence_reason_with_scope);
                        reveal(specs::validate_quantity_public);
                        reveal(specs::validate_quote_public);
                        reveal(specs::price_quote_well_formed);
                    }
                }
                return result;
            };
            if quantity.amount != 1
                || quote.amount_micros() != rate.fee_per_month
                || rate.edition != evidence_edition
                || quote.directory_edition() != Some(evidence_edition)
            {
                let result = Some(NotAssessedReason::PricingEvidenceMismatch);
                #[cfg(inventory_verus)]
                proof! {
                    assert(result == specs::pricing_evidence_reason(check, evidence, rates)) by {
                        reveal(specs::pricing_evidence_reason);
                        reveal(specs::pricing_evidence_reason_with_scope);
                        reveal(specs::validate_quantity_public);
                        reveal(specs::validate_quote_public);
                        reveal(specs::price_quote_well_formed);
                    }
                }
                return result;
            }
            let result = None;
            #[cfg(inventory_verus)]
            proof! {
                assert(result == specs::pricing_evidence_reason(check, evidence, rates)) by {
                    reveal(specs::pricing_evidence_reason);
                    reveal(specs::pricing_evidence_reason_with_scope);
                    reveal(specs::validate_quantity_public);
                    reveal(specs::validate_quote_public);
                    reveal(specs::price_quote_well_formed);
                }
            }
            result
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (currency[0] == 85 && currency[1] == 83 && currency[2] == 68)))]
fn currency_is_usd(currency: [u8; 3]) -> bool {
    currency[0] == 85 && currency[1] == 83 && currency[2] == 68
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (left@ =~= right@)))]
fn digest_bytes_equal(left: &[u8; 32], right: &[u8; 32]) -> bool {
    #[cfg(not(inventory_verus))]
    {
        left == right
    }
    #[cfg(inventory_verus)]
    {
        proof! {
            assert(left@.len() == 32);
            assert(right@.len() == 32);
        }
        let mut index = 0usize;
        #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= 32,
            forall|i: int| 0 <= i < index ==> left@[i] == right@[i],
        decreases 32 - index,
    ))]
        while index < 32 {
            if left[index] != right[index] {
                #[cfg(inventory_verus)]
                proof! {
                    assert(0 <= index as int);
                    assert((index as int) < 32);
                    assert(left@[index as int] != right@[index as int]);
                    assert(left@ != right@);
                }
                return false;
            }
            index += 1;
        }
        #[cfg(inventory_verus)]
        proof! {
            assert forall|i: int| 0 <= i < 32 implies left@[i] == right@[i] by {
                assert(left@[i] == right@[i]);
            }
            assert(left@ =~= right@);
        }
        true
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == specs::validate_quantity_public(quantity, expected_unit, identity, period, scope)))]
fn validate_quantity_exec(
    quantity: ProvenQuantity,
    expected_unit: ProvenQuantityUnit,
    identity: [u8; 32],
    period: u64,
    scope: [u8; 32],
) -> Option<NotAssessedReason> {
    let result = if quantity.amount < 0
        || quantity.unit != expected_unit
        || !digest_bytes_equal(&quantity.evidence_reference, &identity)
        || quantity.period != period
    {
        Some(NotAssessedReason::PricingEvidenceMismatch)
    } else if !digest_bytes_equal(&quantity.scope, &scope) {
        Some(NotAssessedReason::UnboundPriceScope)
    } else {
        None
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == specs::validate_quantity_public(quantity, expected_unit, identity, period, scope)) by {
            reveal(specs::validate_quantity_public);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == specs::validate_quote_public(quote, expected_unit, expected_service, as_of, scope, period)))]
fn validate_quote_exec(
    quote: PriceQuote,
    expected_unit: PriceUnit,
    expected_service: PriceService,
    as_of: PriceDate,
    scope: [u8; 32],
    period: u64,
) -> Option<NotAssessedReason> {
    let zero_digest: [u8; 32] = [0; 32];
    let amount = quote.amount_micros();
    let source_document_sha256 = quote.source_document_sha256();
    let source_date = quote.source_date();
    let effective_date = quote.effective_date();
    let assessment_date = quote.assessment_date();
    let currency = quote.currency();
    let unit = quote.unit();
    let service = quote.service();
    let quote_scope = quote.scope();
    let quote_period = quote.period();
    let dimension_is_unambiguous = quote.dimension_is_unambiguous();
    let result = if amount < 0
        || digest_bytes_equal(&source_document_sha256, &zero_digest)
        || source_date.day < 0
        || effective_date.day < 0
        || assessment_date.day < 0
    {
        Some(NotAssessedReason::PricingEvidenceMismatch)
    } else if !currency_is_usd(currency) {
        Some(NotAssessedReason::WrongPriceCurrency)
    } else if unit != expected_unit || service != expected_service {
        Some(NotAssessedReason::WrongPriceUnit)
    } else if assessment_date != as_of
        || effective_date.day > as_of.day
        || matches!(
            as_of.day.checked_sub(effective_date.day),
            Some(age) if age > 30
        )
        || source_date.day > as_of.day
        || matches!(
            as_of.day.checked_sub(source_date.day),
            Some(age) if age > 30
        )
    {
        Some(NotAssessedReason::StalePriceQuote)
    } else if !digest_bytes_equal(&quote_scope, &scope) || quote_period != period {
        Some(NotAssessedReason::UnboundPriceScope)
    } else if !dimension_is_unambiguous {
        Some(NotAssessedReason::PricingEvidenceMismatch)
    } else {
        None
    };
    #[cfg(inventory_verus)]
    proof! {
        quote.accessors_match_parts();
        reveal(specs::validate_quote_public);
        reveal(specs::price_quote_well_formed);
        reveal(PriceQuote::parts);
        assert(quote.parts().0 == amount);
        assert(quote.parts().1 == currency);
        assert(quote.parts().2 == unit);
        assert(quote.parts().3 == service);
        assert(quote.parts().4 == source_document_sha256);
        assert(quote.parts().5 == source_date);
        assert(quote.parts().6 == effective_date);
        assert(quote.parts().7 == assessment_date);
        assert(quote.parts().8 == quote_scope);
        assert(quote.parts().11 == quote_period);
        assert(quote.parts().14 == dimension_is_unambiguous);
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
impl CheckId {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result@ == match *self {
            CheckId::IdleWorkspace => "wother04.idle_workspace"@,
            CheckId::UnusedDirectory => "wother04.unused_directory"@,
        },
    ))]
    #[must_use]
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
    #[must_use]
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
    pub lookback_days: i128,
    pub exclusions: &'static str,
    pub remediation: Remediation,
}
#[cfg(not(inventory_verus))]
const IDLE_WORKSPACE_SPEC: CheckSpec = CheckSpec {
    id: CheckId::IdleWorkspace,
    eligible_kind: "AWS::WorkSpaces::Workspace",
    aws_source: "workspaces:DescribeWorkspaces/DescribeWorkspacesConnectionStatus and CloudWatch ConnectionAttempt/ConnectionSuccess daily metrics; CUR billed workspace-hours and owner assignment/standby evidence",
    quantity_unit: "USD-micros per bundle-hour",
    evidenced_signal: "running workspace with complete zero-connection 30-day metrics and no owner standby",
    lookback_days: 30,
    exclusions: "unknown state; running state requires complete connection metrics and owner assignment/standby evidence",
    remediation: Remediation::StopWorkspace,
};
#[cfg(not(inventory_verus))]
const UNUSED_DIRECTORY_SPEC: CheckSpec = CheckSpec {
    id: CheckId::UnusedDirectory,
    eligible_kind: "AWS::DirectoryService::MicrosoftAD|SimpleAD|ADConnector",
    aws_source: "ds:DescribeDirectories plus WorkSpaces/app dependency inventory",
    quantity_unit: "USD-micros per directory-month",
    evidenced_signal: "active directory with zero dependent resources in complete account and region scope",
    lookback_days: 0,
    exclusions: "deleted directory, unknown state, active in-scope dependency or missing dependency scope",
    remediation: Remediation::DeleteDirectory,
};
#[cfg(not(inventory_verus))]
pub const CHECK_TABLE: [CheckSpec; 2] = [IDLE_WORKSPACE_SPEC, UNUSED_DIRECTORY_SPEC];
#[cfg(not(inventory_verus))]
#[must_use]
pub const fn spec_for(check: CheckId) -> CheckSpec {
    match check {
        CheckId::IdleWorkspace => IDLE_WORKSPACE_SPEC,
        CheckId::UnusedDirectory => UNUSED_DIRECTORY_SPEC,
    }
}
#[cfg(not(inventory_verus))]
pub const LOOKBACK_DAYS: i128 = 30;

#[cfg(not(inventory_verus))]
pub const MAX_EVIDENCE_ROWS: usize = 1024;
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assessment<'a> {
    pub resource: &'a inventory_core::inventory::ResourceKey,
    pub subject: &'a str,
    pub kind: SubjectKind,
    pub evidence_reference: Option<[u8; 32]>,
    pub period: Option<u64>,
    pub check: CheckId,
    pub edition: Option<DirectoryEdition>,
    pub classification: Classification,
    pricing_scope: Option<[u8; 32]>,
    quote_scope: Option<[u8; 32]>,
    quote_region_hash: Option<[u8; 32]>,
    quote_dimension_is_unambiguous: bool,
}
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ConsumerError {
    #[error("assessment input exceeds the bounded row limit")]
    TooManyRows,
    #[error("assessment rows span multiple account-region scopes")]
    MixedScope,
    #[error("resource kind does not match its typed observation")]
    ResourceKindMismatch,
    #[error("assessment output allocation failed")]
    AllocationFailed,
}
#[cfg(not(inventory_verus))]
fn push_assessment<'a>(
    out: &mut Vec<Assessment<'a>>,
    row: &'a (inventory_core::inventory::ResourceKey, SubjectEvidence),
    check: CheckId,
    classification: &Classification,
    rates: &ResolvedRates,
) -> Result<(), ConsumerError> {
    let (resource, evidence) = row;
    let quote = rates
        .pricing_evidence
        .as_ref()
        .and_then(|pricing| match check {
            CheckId::IdleWorkspace => pricing.workspace_hourly_rate.as_ref(),
            CheckId::UnusedDirectory => pricing.directory_monthly_rate.as_ref(),
        });
    out.try_reserve(1)
        .map_err(|_| ConsumerError::AllocationFailed)?;
    out.push(Assessment {
        resource,
        subject: resource.id.as_str(),
        kind: evidence.kind,
        evidence_reference: evidence.evidence_reference,
        period: evidence.period,
        check,
        edition: evidence.edition,
        classification: *classification,
        pricing_scope: evidence.pricing_scope,
        quote_scope: quote.map(|price| price.scope),
        quote_region_hash: quote.map(|price| price.source_region_hash),
        quote_dimension_is_unambiguous: quote.is_some_and(|price| price.dimension_is_unambiguous),
    });
    Ok(())
}
#[cfg(not(inventory_verus))]
pub fn assess_other<'a>(
    rows: &'a [(inventory_core::inventory::ResourceKey, SubjectEvidence)],
    rates: ResolvedRates,
) -> Result<Vec<Assessment<'a>>, ConsumerError> {
    if rows.len() > MAX_EVIDENCE_ROWS {
        return Err(ConsumerError::TooManyRows);
    }
    if let Some((first, _)) = rows.first()
        && rows.iter().any(|(resource, _)| {
            resource.account != first.account || resource.region != first.region
        })
    {
        return Err(ConsumerError::MixedScope);
    }
    if rows
        .iter()
        .any(|(resource, evidence)| !resource_kind_matches_evidence(resource, evidence))
    {
        return Err(ConsumerError::ResourceKindMismatch);
    }
    let capacity = rows.len();
    let mut out = Vec::new();
    out.try_reserve_exact(capacity)
        .map_err(|_| ConsumerError::AllocationFailed)?;
    for (index, row) in rows.iter().enumerate() {
        let (resource, evidence) = row;
        if rows.get(..index).is_some_and(|earlier| {
            earlier
                .iter()
                .any(|(seen, previous)| seen == resource && previous.kind == evidence.kind)
        }) {
            continue;
        }
        let conflicting = rows.iter().any(|(seen, other)| {
            seen == resource && other.kind == evidence.kind && other != evidence
        });
        for spec in CHECK_TABLE {
            if !check_accepts_kind(spec.id, evidence.kind) {
                continue;
            }
            let classification = if conflicting {
                Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
            } else {
                classify(spec.id, *evidence, rates)
            };
            push_assessment(&mut out, row, spec.id, &classification, &rates)?;
        }
    }
    Ok(out)
}

#[cfg(not(inventory_verus))]
fn resource_kind_matches_evidence(
    resource: &inventory_core::inventory::ResourceKey,
    evidence: &SubjectEvidence,
) -> bool {
    match evidence.kind {
        SubjectKind::Workspace => resource.kind.as_str() == "AWS::WorkSpaces::Workspace",
        SubjectKind::Directory => match evidence.edition {
            Some(DirectoryEdition::MicrosoftAd) => {
                resource.kind.as_str() == "AWS::DirectoryService::MicrosoftAD"
            }
            Some(DirectoryEdition::SimpleAd) => {
                resource.kind.as_str() == "AWS::DirectoryService::SimpleAD"
            }
            Some(DirectoryEdition::AdConnector) => {
                resource.kind.as_str() == "AWS::DirectoryService::ADConnector"
            }
            None => matches!(
                resource.kind.as_str(),
                "AWS::DirectoryService::MicrosoftAD"
                    | "AWS::DirectoryService::SimpleAD"
                    | "AWS::DirectoryService::ADConnector"
            ),
        },
    }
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

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct BatchReportAmount<'a> {
        pub subject: &'a str,
        pub resource: inventory_core::inventory::ResourceKey,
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

    pub fn assess_other_csv<'view, 'data>(
        rows: &'data [(
            inventory_core::inventory::ResourceKey,
            super::SubjectEvidence,
        )],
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
                    Classification::BelowThreshold { .. }
                    | Classification::NotAssessed(_)
                    | Classification::NotEligible => return Ok(recommendations),
                };
                if monthly_savings <= 0 {
                    return Err(ProjectionError::NotPriced);
                }
                let amount_micros =
                    u64::try_from(monthly_savings).map_err(|_| ProjectionError::AmountTooLarge)?;
                let mut matching = amounts.iter().filter(|entry| {
                    entry.subject == assessment.subject
                        && entry.kind == assessment.kind
                        && &entry.resource == assessment.resource
                        && entry.subject == entry.resource.id.as_str()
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
        assessment: &Assessment<'data>,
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
        .map_err(|_| ProjectionError::UnprovenAmount)?;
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
        let resource = finding.resource();
        let resource_region_hash = *blake3::hash(resource.region.as_str().as_bytes()).as_bytes();
        let expected_kind = super::check_accepts_kind(assessment.check, assessment.kind)
            && resource_kind_matches(assessment, finding.resource().kind.as_str());
        expected_kind
            && finding.coverage_class() == crate::evidence::fact::CoverageClass::Fresh
            && item.rule_id() == expected_rule
            && item.subject_key() == assessment.resource.id.as_str().as_bytes()
            && item.evidence_source() == EVIDENCE_SOURCE
            && context.eligibility() == Eligibility::Eligible
            && (assessment.check == CheckId::IdleWorkspace
                || matches!(context.scope(), ResourceScope::Known(_)))
            && resource == assessment.resource
            && resource.id.as_str() == assessment.resource.id.as_str()
            && assessment.pricing_scope == Some(*resource.digest().as_bytes())
            && assessment.quote_scope == Some(*resource.digest().as_bytes())
            && assessment.quote_region_hash == Some(resource_region_hash)
            && assessment.quote_dimension_is_unambiguous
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
