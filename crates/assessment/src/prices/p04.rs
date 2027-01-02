use super::p01::{Currency, Money, PriceDate, PriceError, Unit, UsageQuantity, decimal_units};
use super::p02::{IndexedRate, PriceIndex, PriceInstant, SkuOffer};
use super::p03::TieredPriceError;
use super::quote::{
    ItemPricingError, ItemRateError, ItemRateQuery, RateCandidate, UnpricedReason,
    price_item_tiered_quantity,
};
use super::rate::ResolvedRate;
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use thiserror::Error;
#[cfg(inventory_verus)]
use vstd::prelude::*;

mod decision;
use self::decision::{CandidateDecision, candidate_decision};

pub const EC2_FAMILY: &str = "Compute Instance";
pub const EC2_SERVICE_CODE: &str = "AmazonEC2";
pub const EC2_TERM: &str = "OnDemand";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperatingSystem {
    Linux,
    Windows,
}

impl OperatingSystem {
    const fn indexed(self) -> &'static str {
        match self {
            Self::Linux => "Linux",
            Self::Windows => "Windows",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Linux,
    Windows,
}

impl Platform {
    const fn indexed(self) -> &'static str {
        match self {
            Self::Linux => "NA",
            Self::Windows => "Windows",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tenancy {
    Shared,
    Dedicated,
    Host,
}

impl Tenancy {
    const fn indexed(self) -> &'static str {
        match self {
            Self::Shared => "Shared",
            Self::Dedicated => "Dedicated",
            Self::Host => "Host",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LicenseModel {
    NoLicenseRequired,
    LicenseIncluded,
    BringYourOwnLicense,
}

impl LicenseModel {
    const fn indexed(self) -> &'static str {
        match self {
            Self::NoLicenseRequired => "No License required",
            Self::LicenseIncluded => "License included",
            Self::BringYourOwnLicense => "Bring your own license",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ec2Query<'a> {
    pub partition: Partition,
    pub family: &'a str,
    pub instance_type: &'a str,
    pub platform: Platform,
    pub region: &'a Region,
    pub operating_system: OperatingSystem,
    pub tenancy: Tenancy,
    pub license_model: LicenseModel,
    pub hours: UsageQuantity,
    pub currency: Currency,
    pub at: PriceInstant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum Ec2PriceError {
    #[error("EC2 family is not supported or is missing from source evidence")]
    MissingFamily,
    #[error("EC2 instance type is missing or unsupported")]
    MissingInstanceType,
    #[error("operating system evidence is missing, conflicting, or unsupported")]
    MissingOperatingSystem,
    #[error("tenancy evidence is missing, conflicting, or unsupported")]
    UnsupportedTenancy,
    #[error("license evidence is missing, conflicting, or unsupported")]
    AmbiguousLicensing,
    #[error("more than one product has the requested EC2 dimensions")]
    AmbiguousProduct,
    #[error("price offer does not identify the requested region and partition")]
    ScopeMismatch,
    #[error("EC2 on-demand rate is not present for the exact request")]
    Unpriced,
    #[error("on-demand rate resolution is ambiguous")]
    AmbiguousRate,
    #[error("on-demand rate is not an hourly scalar price")]
    UnitMismatch,
    #[error("price tier calculation failed: {0}")]
    Tier(#[from] TieredPriceError),
    #[error("price tier allocation failed")]
    AllocationFailure,
}

record! {
    #[derive(Clone, Copy, Debug)]
    pub struct Ec2Price<'a> {
        amount: Money,
        rate: ResolvedRate<'a>,
        priced_rate: Money,
        rate_date: PriceDate => const_take,
        hours: UsageQuantity => const_take,
    }
}

impl<'a> Ec2Price<'a> {
    #[must_use]
    pub const fn amount(self) -> Money {
        self.amount
    }
    #[must_use]
    pub const fn rate(self) -> &'a IndexedRate {
        self.rate.rate()
    }
    #[must_use]
    pub const fn offer(self) -> &'a SkuOffer {
        self.rate.offer()
    }
    #[must_use]
    pub const fn source(self) -> &'a PriceIndex {
        self.rate.source()
    }
    #[must_use]
    pub const fn hourly_rate(self) -> Money {
        self.priced_rate
    }
}

#[cfg_attr(flux, flux::sig(fn(index: &PriceIndex, query: Ec2Query) -> Result<Ec2Price, Ec2PriceError>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(outcome => ensures
    outcome is Ok ==> outcome->Ok_0.source().partition() == query.partition
        && outcome->Ok_0.source().region() == query.region
        && outcome->Ok_0.rate().amount().currency() == query.currency
        && outcome->Ok_0.hours() == query.hours,
))]
pub fn price_ec2_hours<'a>(
    index: &'a PriceIndex,
    query: Ec2Query<'_>,
) -> Result<Ec2Price<'a>, Ec2PriceError> {
    if !decision::hour_unit_admitted(matches!(query.hours.unit(), Unit::Hours)) {
        return Err(Ec2PriceError::UnitMismatch);
    }
    validate_scope(index, &query)?;
    let dimensions = expected_dimensions(&query);
    if !platform_matches_os(query.platform, query.operating_system) {
        return Err(Ec2PriceError::MissingOperatingSystem);
    }
    let offer = unique_offer(index, &query, &dimensions)?;
    reject_ambiguous_license(index, &query)?;
    price_ec2_offer(index, &query, offer)
}

fn validate_scope(index: &PriceIndex, query: &Ec2Query<'_>) -> Result<(), Ec2PriceError> {
    if index.partition() != query.partition || index.region() != query.region {
        return Err(Ec2PriceError::ScopeMismatch);
    }
    if query.family != EC2_FAMILY || query.family.is_empty() {
        return Err(Ec2PriceError::MissingFamily);
    }
    if query.instance_type.is_empty() {
        return Err(Ec2PriceError::MissingInstanceType);
    }
    Ok(())
}

#[cfg(inventory_verus)]
verus! {
    open spec fn platform_matches_os_spec(
        platform: Platform,
        operating_system: OperatingSystem,
    ) -> bool {
        match (platform, operating_system) {
            (Platform::Linux, OperatingSystem::Linux)
            | (Platform::Windows, OperatingSystem::Windows) => true,
            _ => false,
        }
    }
}

#[cfg_attr(flux, flux::sig(fn(platform: Platform, operating_system: OperatingSystem) -> bool[
    (platform == Platform::Linux && operating_system == OperatingSystem::Linux)
        || (platform == Platform::Windows && operating_system == OperatingSystem::Windows)
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == platform_matches_os_spec(platform, operating_system),
))]
fn platform_matches_os(platform: Platform, operating_system: OperatingSystem) -> bool {
    matches!(
        (platform, operating_system),
        (Platform::Linux, OperatingSystem::Linux) | (Platform::Windows, OperatingSystem::Windows)
    )
}

fn expected_dimensions<'a>(query: &Ec2Query<'a>) -> [(&'static str, &'a str); 7] {
    [
        ("instanceType", query.instance_type),
        ("operatingSystem", query.operating_system.indexed()),
        ("platform", query.platform.indexed()),
        ("regionCode", query.region.as_str()),
        ("tenancy", query.tenancy.indexed()),
        ("licenseModel", query.license_model.indexed()),
        ("servicecode", EC2_SERVICE_CODE),
    ]
}

fn unique_offer<'a>(
    index: &'a PriceIndex,
    query: &Ec2Query<'_>,
    dimensions: &[(&str, &str)],
) -> Result<&'a SkuOffer, Ec2PriceError> {
    let mut selected = None;
    let mut family_mismatch = false;
    for offer in index.products() {
        let dimension_match = offer_matches(offer, dimensions);
        let family_match = offer.product_family() == Some(query.family);
        match candidate_decision(dimension_match, family_match, selected.is_some()) {
            CandidateDecision::Skip => continue,
            CandidateDecision::FamilyMismatch => family_mismatch = true,
            CandidateDecision::Ambiguous => return Err(Ec2PriceError::AmbiguousProduct),
            CandidateDecision::Select => selected = Some(offer),
        }
    }
    if let Some(offer) = selected {
        Ok(offer)
    } else if family_mismatch {
        Err(Ec2PriceError::MissingFamily)
    } else {
        Err(infer_missing_dimension(index, query))
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(indexed: &[(String, String)], key: &str, value: &str) -> bool))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == (exists|position: int| 0 <= position < indexed@.len()
        && indexed@[position].0 == key && indexed@[position].1 == value)
        && forall|left: int, right: int| 0 <= left < indexed@.len()
            && 0 <= right < indexed@.len()
            && indexed@[left].0 == key && indexed@[right].0 == key
            ==> left == right,
))]
fn unique_dimension_matches(indexed: &[(String, String)], key: &str, value: &str) -> bool {
    let mut position = 0usize;
    let mut found = false;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            position <= indexed.len(),
            found ==> exists|matched: int| 0 <= matched < position
                && indexed@[matched].0 == key
                && indexed@[matched].1 == value
                && forall|previous: int| 0 <= previous < position
                    && indexed@[previous].0 == key
                    ==> previous == matched,
            !found ==> forall|previous: int| 0 <= previous < position
                ==> indexed@[previous].0 != key,
        decreases indexed.len() - position,
    ))]
    while position < indexed.len() {
        let Some((indexed_key, indexed_value)) = indexed.get(position) else {
            return false;
        };
        if indexed_key == key && (found || indexed_value != value) {
            return false;
        }
        if indexed_key == key {
            found = true;
        }
        position = match position.checked_add(1) {
            Some(next_position) => next_position,
            None => return false,
        };
    }
    found
}

#[cfg_attr(inventory_verus, verus_verify)]
fn offer_matches(offer: &SkuOffer, dimensions: &[(&str, &str)]) -> bool {
    let indexed = offer.dimensions();
    for (key, value) in dimensions {
        if !unique_dimension_matches(indexed, key, value) {
            return false;
        }
    }
    true
}

fn infer_missing_dimension(index: &PriceIndex, query: &Ec2Query<'_>) -> Ec2PriceError {
    let mut has_type = false;
    let mut has_os = false;
    let mut has_tenancy = false;
    let mut has_license = false;
    for offer in index.products() {
        let dimensions = offer.dimensions();
        has_type |= has_value(dimensions, "instanceType", query.instance_type);
        has_os |= has_value(
            dimensions,
            "operatingSystem",
            query.operating_system.indexed(),
        );
        has_tenancy |= has_value(dimensions, "tenancy", query.tenancy.indexed());
        has_license |= has_value(dimensions, "licenseModel", query.license_model.indexed());
    }
    if !has_type {
        return Ec2PriceError::MissingInstanceType;
    }
    if !has_os {
        return Ec2PriceError::MissingOperatingSystem;
    }
    if !has_tenancy {
        return Ec2PriceError::UnsupportedTenancy;
    }
    if !has_license {
        return Ec2PriceError::AmbiguousLicensing;
    }
    Ec2PriceError::Unpriced
}

fn reject_ambiguous_license(index: &PriceIndex, query: &Ec2Query<'_>) -> Result<(), Ec2PriceError> {
    let mut licenses: [Option<&str>; 2] = [None, None];
    for offer in index.products() {
        let dimensions = offer.dimensions();
        if offer.product_family() != Some(query.family) || !same_base_dimensions(dimensions, query)
        {
            continue;
        }
        let Some(license) = dimension_value(dimensions, "licenseModel") else {
            return Err(Ec2PriceError::AmbiguousLicensing);
        };
        if licenses[0] == Some(license) || licenses[1] == Some(license) {
            continue;
        }
        if licenses[0].is_none() {
            licenses[0] = Some(license);
            continue;
        }
        if licenses[1].is_none() {
            licenses[1] = Some(license);
            continue;
        }
        return Err(Ec2PriceError::AmbiguousLicensing);
    }
    decision::license_set_admitted(licenses[0].is_some(), licenses[1].is_some())
        .then_some(())
        .ok_or(Ec2PriceError::AmbiguousLicensing)
}

fn same_base_dimensions(dimensions: &[(String, String)], query: &Ec2Query<'_>) -> bool {
    has_value(dimensions, "instanceType", query.instance_type)
        && has_value(
            dimensions,
            "operatingSystem",
            query.operating_system.indexed(),
        )
        && has_value(dimensions, "platform", query.platform.indexed())
        && has_value(dimensions, "regionCode", query.region.as_str())
        && has_value(dimensions, "tenancy", query.tenancy.indexed())
        && has_value(dimensions, "servicecode", EC2_SERVICE_CODE)
}

fn dimension_value<'a>(dimensions: &'a [(String, String)], key: &str) -> Option<&'a str> {
    let mut value = None;
    for (candidate, actual) in dimensions {
        if candidate != key {
            continue;
        }
        if value.is_some() {
            return None;
        }
        value = Some(actual.as_str());
    }
    value
}

fn price_ec2_offer<'a>(
    index: &'a PriceIndex,
    query: &Ec2Query<'_>,
    offer: &'a SkuOffer,
) -> Result<Ec2Price<'a>, Ec2PriceError> {
    let candidate = hourly_anchor(offer, query)?;
    price_ec2_item_tiers(index, query, offer, candidate)
}

fn hourly_anchor<'offer>(
    offer: &'offer SkuOffer,
    query: &Ec2Query<'_>,
) -> Result<RateCandidate<'offer>, Ec2PriceError> {
    let offer_matches_os = has_value(
        offer.dimensions(),
        "operatingSystem",
        query.operating_system.indexed(),
    ) && has_value(offer.dimensions(), "platform", query.platform.indexed());
    let mut anchor_candidate = None;
    let mut hourly_rate = false;
    for rate in offer.rates() {
        if !eligible_ec2_hourly_rate(rate, query) {
            continue;
        }
        hourly_rate = true;
        if !decision::selected_os_rate(
            platform_matches_os(query.platform, query.operating_system),
            offer_matches_os,
        ) {
            return Err(Ec2PriceError::MissingOperatingSystem);
        }
        let begin = decimal_units(rate.begin_range()).map_err(|_| Ec2PriceError::Unpriced)?;
        if begin != 0 {
            continue;
        }
        if anchor_candidate.is_some() {
            return Err(Ec2PriceError::AmbiguousRate);
        }
        anchor_candidate = Some(RateCandidate {
            sku: offer.sku(),
            dimension_code: rate.dimension_code(),
        });
    }
    anchor_candidate.ok_or_else(|| missing_hourly_anchor_error(offer, query, hourly_rate))
}

fn missing_hourly_anchor_error(
    offer: &SkuOffer,
    query: &Ec2Query<'_>,
    hourly_rate: bool,
) -> Ec2PriceError {
    if hourly_rate {
        return Ec2PriceError::Unpriced;
    }
    if offer.rates().iter().any(|rate| {
        rate.term_type() == EC2_TERM
            && rate.amount().currency() == query.currency
            && rate.effective_interval().contains_instant(query.at)
    }) {
        return Ec2PriceError::UnitMismatch;
    }
    Ec2PriceError::Unpriced
}

fn eligible_ec2_hourly_rate(rate: &IndexedRate, query: &Ec2Query<'_>) -> bool {
    rate.term_type() == EC2_TERM
        && rate.amount().currency() == query.currency
        && rate.effective_interval().contains_instant(query.at)
        && matches!(rate.unit(), "Hrs" | "Hours" | "hours")
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(priced => ensures
    match priced {
        Ok(result) => result.hours() == query.hours
            && result.amount().currency() == query.currency
            && result.source().partition() == query.partition
            && result.source().region() == query.region,
        Err(_) => true,
    },
))]
fn price_ec2_item_tiers<'a>(
    index: &'a PriceIndex,
    query: &Ec2Query<'_>,
    offer: &'a SkuOffer,
    candidate: RateCandidate<'_>,
) -> Result<Ec2Price<'a>, Ec2PriceError> {
    if !expected_dimensions(query)
        .iter()
        .all(|(key, value)| unique_dimension_matches(offer.dimensions(), key, value))
    {
        return Err(Ec2PriceError::Unpriced);
    }
    let mut dimensions = Vec::new();
    dimensions
        .try_reserve_exact(offer.dimensions().len())
        .map_err(|_| Ec2PriceError::AllocationFailure)?;
    for (key, value) in offer.dimensions() {
        dimensions.push((key.as_str(), value.as_str()));
    }
    let candidates = [candidate];
    let item_query = ItemRateQuery {
        partition: query.partition,
        region: query.region,
        service_code: EC2_SERVICE_CODE,
        dimensions: &dimensions,
        candidates: &candidates,
        term_attributes: &[],
        applicable_to: &[],
        term_type: EC2_TERM,
        currency: query.currency,
        at: query.at,
        tier: 0,
    };
    let priced = price_item_tiered_quantity(index, item_query, query.hours)
        .map_err(map_item_pricing_error)?;
    let representative = priced.selected().resolved();
    let representative_rate = representative.rate();
    Ok(Ec2Price {
        amount: priced.priced().total(),
        rate: representative,
        priced_rate: representative_rate.amount(),
        rate_date: representative_rate.effective_interval().starts_on(),
        hours: query.hours,
    })
}

fn map_item_pricing_error(error: ItemPricingError) -> Ec2PriceError {
    match error {
        ItemPricingError::Selection(
            ItemRateError::PartitionMismatch | ItemRateError::RegionAbsent,
        ) => Ec2PriceError::ScopeMismatch,
        ItemPricingError::Selection(ItemRateError::UnitMismatch)
        | ItemPricingError::Tiered(TieredPriceError::UnitMismatch) => Ec2PriceError::UnitMismatch,
        ItemPricingError::Selection(ItemRateError::Unpriced(UnpricedReason::AmbiguousRate)) => {
            Ec2PriceError::AmbiguousRate
        }
        ItemPricingError::Tiered(TieredPriceError::AllocationFailed) => {
            Ec2PriceError::AllocationFailure
        }
        ItemPricingError::Tiered(tiered_error) => Ec2PriceError::Tier(tiered_error),
        ItemPricingError::Calculation(PriceError::UnitMismatch) => Ec2PriceError::UnitMismatch,
        ItemPricingError::Calculation(calculation_error) => {
            Ec2PriceError::Tier(TieredPriceError::Price(calculation_error))
        }
        ItemPricingError::Selection(_)
        | ItemPricingError::ProgressiveTierTotalRequired
        | ItemPricingError::UnsupportedRate => Ec2PriceError::Unpriced,
    }
}

fn has_value(dimensions: &[(String, String)], key: &str, value: &str) -> bool {
    dimensions
        .iter()
        .any(|(candidate, actual)| candidate == key && actual == value)
}
