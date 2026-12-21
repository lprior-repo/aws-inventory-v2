use self::json::{Map, Value};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use sha2::{Digest, Sha256};
use std::cmp::Ordering;
use std::ops::Range;
use thiserror::Error;
#[cfg(inventory_verus)]
use vstd::prelude::*;

use super::p01::{Currency, DecimalScaled, Money, PriceDate, PriceError, Rate, Unit};

mod decision;
mod intervals;
mod json;
mod scope;
mod timestamp;
pub use decision::PriceInstant;
use decision::{TierRange, date_key};
use timestamp::parse_publication_date;
#[cfg(kani)]
mod proofs;

pub const MAX_OFFER_FILE_BYTES: usize = 67_108_864;
pub const MAX_PRODUCTS: usize = 100_000;
pub const MAX_SKUS: usize = MAX_PRODUCTS;
pub const MAX_RATES: usize = 250_000;
pub const MAX_DIMENSIONS_PER_PRODUCT: usize = 256;
const MAX_TERM_TYPES: usize = 256;
const MAX_TERMS_PER_SKU: usize = 10_000;
const MAX_SKU_BYTES: usize = 256;
const MAX_TEXT_BYTES: usize = 4_096;
const MAX_INDEXED_TEXT_BYTES: usize = MAX_OFFER_FILE_BYTES;
const MAX_INDEXED_DIMENSIONS: usize = 250_000;
const MAX_INDEXED_APPLIES_TO: usize = MAX_INDEXED_DIMENSIONS;

type Attribute = (String, String);

#[derive(Debug, Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum OfferListError {
    #[error("offer file exceeds the supported byte limit")]
    FileTooLarge,
    #[error("offer file is malformed or has unsupported structure")]
    Malformed,
    #[error("offer publication timestamp is invalid")]
    InvalidPublicationDate,
    #[error("offer term effective date is invalid")]
    InvalidEffectiveDate,
    #[error("offer file does not identify the requested AWS partition and region")]
    InvalidScope,
    #[error("offer file contains too many products or rates")]
    TooManyEntries,
    #[error("offer file allocation failed")]
    AllocationFailed,
    #[error("offer file contains inconsistent SKU references")]
    InconsistentSku,
    #[error("offer file contains duplicate effective rates")]
    DuplicateRate,
    #[error("offer file contains an invalid price value")]
    InvalidPrice(#[from] PriceError),
    #[error("offer file contains a negative price value")]
    NegativePrice,
    #[error("offer file contains an invalid price tier range")]
    InvalidRange,
}

impl From<json::DecodeError> for OfferListError {
    fn from(error: json::DecodeError) -> Self {
        match error {
            json::DecodeError::Allocation(_) => Self::AllocationFailed,
            json::DecodeError::FileBytes => Self::FileTooLarge,
            json::DecodeError::Products
            | json::DecodeError::TermTypes
            | json::DecodeError::SkuTerms
            | json::DecodeError::PriceDimensions
            | json::DecodeError::AppliesTo => Self::TooManyEntries,
            json::DecodeError::Syntax
            | json::DecodeError::DuplicateKey
            | json::DecodeError::Nodes
            | json::DecodeError::Items
            | json::DecodeError::TextBytes
            | json::DecodeError::Depth => Self::Malformed,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectiveInterval {
    dates: decision::EffectiveDates<decision::PriceInstant>,
}

impl EffectiveInterval {
    pub const fn starts_at(self) -> PriceInstant {
        self.dates.starts_on()
    }

    pub const fn ends_at(self) -> Option<PriceInstant> {
        self.dates.ends_before()
    }

    pub const fn starts_on(self) -> PriceDate {
        self.starts_at().date()
    }

    pub const fn ends_before(self) -> Option<PriceDate> {
        match self.ends_at() {
            Some(end) => Some(end.date()),
            None => None,
        }
    }

    pub fn contains(self, date: PriceDate) -> bool {
        self.contains_instant(PriceInstant::midnight(date))
    }

    pub fn contains_instant(self, at: PriceInstant) -> bool {
        decision::date_in_interval(
            date_key(at),
            date_key(self.starts_at()),
            self.ends_at().map_or(0, date_key),
        )
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug)]
pub struct IndexedRate {
    term_type: String,
    identity: String,
    offer_term_code: String,
    term_attributes: Range<usize>,
    dimension_code: String,
    description: String,
    unit: String,
    begin_range: String,
    end_range: String,
    applies_to: Range<usize>,
    shared: bool,
    effective: EffectiveInterval,
    amount: Money,
}

impl IndexedRate {
    fn has_same_rate_values(&self, other: &Self) -> bool {
        self.term_type == other.term_type
            && self.identity == other.identity
            && self.offer_term_code == other.offer_term_code
            && self.dimension_code == other.dimension_code
            && self.description == other.description
            && self.unit == other.unit
            && self.begin_range == other.begin_range
            && self.end_range == other.end_range
            && self.shared == other.shared
            && self.effective == other.effective
            && self.amount == other.amount
    }

    pub fn term_type(&self) -> &str {
        &self.term_type
    }

    pub fn offer_term_code(&self) -> &str {
        &self.offer_term_code
    }

    pub fn dimension_code(&self) -> &str {
        &self.dimension_code
    }

    pub fn rate_code(&self) -> &str {
        &self.dimension_code
    }

    pub fn identity(&self) -> &str {
        &self.identity
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    pub fn unit(&self) -> &str {
        &self.unit
    }

    pub fn fixed_fee(&self) -> Option<Money> {
        (!self.shared
            && self.applies_to.is_empty()
            && self.unit == "Quantity"
            && self.term_type == "Reserved"
            && self.begin_range.is_empty()
            && self.end_range.is_empty())
        .then_some(self.amount)
    }

    pub fn as_rate(&self) -> Option<Rate> {
        if self.shared
            || !matches!(self.term_type.as_str(), "OnDemand" | "Reserved")
            || !self.applies_to.is_empty()
            || self.end_range != "Inf"
            || !self.begin_range.bytes().all(|byte| byte == b'0')
        {
            return None;
        }
        let unit = match self.unit() {
            "Hrs" | "Hours" | "hours" => Unit::Hours,
            "GB-Mo" => Unit::GBMonth,
            "Requests" => Unit::Requests,
            "Concurrency" => Unit::ProvisionedConcurrency,
            "Cache" => Unit::CacheUnits,
            "Inference" => Unit::InferenceUnits,
            "DatabaseThroughput" => Unit::DatabaseThroughputUnits,
            "IOPS" => Unit::IOPS,
            "IOPS-Mo" => Unit::MonthlyIOPS,
            "Throughput" => Unit::Throughput,
            "MBps-Mo" => Unit::MonthlyThroughput,
            "Bytes" => Unit::Bytes,
            "vCPU-hour" => Unit::VcpuHours,
            _ => return None,
        };
        Some(Rate::new(self.amount, unit, self.effective.starts_on()))
    }

    pub fn begin_range(&self) -> &str {
        &self.begin_range
    }

    pub fn end_range(&self) -> &str {
        &self.end_range
    }

    pub(crate) fn tier_identity(&self) -> &str {
        &self.identity
    }

    pub const fn effective_interval(&self) -> EffectiveInterval {
        self.effective
    }

    pub const fn amount(&self) -> Money {
        self.amount
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RateMetadata<'a> {
    term_attributes: &'a [Attribute],
    applies_to: &'a [String],
}

impl<'a> RateMetadata<'a> {
    pub const fn term_attributes(&self) -> &'a [(String, String)] {
        self.term_attributes
    }

    pub const fn applies_to(&self) -> &'a [String] {
        self.applies_to
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct RateGroups {
    term_attributes: Vec<Attribute>,
    applies_to: Vec<String>,
}

impl RateGroups {
    fn metadata(&self, rate: &IndexedRate) -> Option<RateMetadata<'_>> {
        Some(RateMetadata {
            term_attributes: self.term_attributes.get(rate.term_attributes.clone())?,
            applies_to: self.applies_to.get(rate.applies_to.clone())?,
        })
    }
}

#[derive(Clone, Debug)]
pub struct SkuOffer {
    sku: String,
    scope: scope::ProductScope,
    product_family: Option<String>,
    dimensions: Vec<Attribute>,
    rates: Vec<IndexedRate>,
    rate_groups: RateGroups,
}

impl PartialEq for SkuOffer {
    fn eq(&self, other: &Self) -> bool {
        if self.sku != other.sku
            || self.product_family != other.product_family
            || self.dimensions != other.dimensions
            || self.rates.len() != other.rates.len()
        {
            return false;
        }
        let same_storage = self.rate_groups == other.rate_groups;
        self.rates.iter().zip(&other.rates).all(|(left, right)| {
            left.has_same_rate_values(right)
                && ((same_storage
                    && left.term_attributes == right.term_attributes
                    && left.applies_to == right.applies_to)
                    || self.rate_groups.metadata(left) == other.rate_groups.metadata(right))
        })
    }
}

impl Eq for SkuOffer {}

impl SkuOffer {
    pub fn sku(&self) -> &str {
        &self.sku
    }

    pub fn product_family(&self) -> Option<&str> {
        self.product_family.as_deref()
    }

    pub fn service_code(&self) -> Option<&str> {
        self.dimensions
            .iter()
            .find(|(key, _)| key == "servicecode")
            .map(|(_, value)| value.as_str())
    }

    pub fn dimensions(&self) -> &[(String, String)] {
        &self.dimensions
    }

    pub fn rates(&self) -> &[IndexedRate] {
        &self.rates
    }

    pub fn rate_metadata(&self, position: usize) -> Option<RateMetadata<'_>> {
        self.rate_groups.metadata(self.rates.get(position)?)
    }

    pub fn rates_at(&self, date: PriceDate) -> impl Iterator<Item = &IndexedRate> {
        self.rate_positions_at(date).map(|(_, rate)| rate)
    }

    pub fn rates_at_instant(&self, at: PriceInstant) -> impl Iterator<Item = &IndexedRate> {
        self.rates
            .iter()
            .filter(move |rate| rate.effective.contains_instant(at))
    }

    pub fn rate_positions_at(
        &self,
        date: PriceDate,
    ) -> impl Iterator<Item = (usize, &IndexedRate)> {
        self.rates
            .iter()
            .enumerate()
            .filter(move |(_, rate)| rate.effective.contains(date))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PriceIndex {
    partition: Partition,
    region: Region,
    publication_timestamp: String,
    source_date: PriceDate,
    source_sha256: [u8; 32],
    rate_count: usize,
    products: Vec<SkuOffer>,
}

impl PriceIndex {
    pub const fn partition(&self) -> Partition {
        self.partition
    }

    pub fn region(&self) -> &Region {
        &self.region
    }

    pub fn publication_timestamp(&self) -> &str {
        &self.publication_timestamp
    }

    pub const fn source_date(&self) -> PriceDate {
        self.source_date
    }

    pub const fn source_sha256(&self) -> &[u8; 32] {
        &self.source_sha256
    }

    pub const fn rate_count(&self) -> usize {
        self.rate_count
    }

    pub fn products(&self) -> &[SkuOffer] {
        &self.products
    }

    pub fn sku(&self, sku: &str, dimensions: &[(&str, &str)]) -> Option<&SkuOffer> {
        if sku.len() > MAX_SKU_BYTES || dimensions.len() > MAX_DIMENSIONS_PER_PRODUCT {
            return None;
        }
        let index = self
            .products
            .binary_search_by(|offer| offer.sku.as_str().cmp(sku))
            .ok()?;
        let offer = self.products.get(index)?;
        if offer.dimensions.len() != dimensions.len() {
            return None;
        }
        let mut seen = [false; MAX_DIMENSIONS_PER_PRODUCT];
        for &(key, value) in dimensions {
            if key.len() > MAX_TEXT_BYTES || value.len() > MAX_TEXT_BYTES {
                return None;
            }
            let position = offer
                .dimensions
                .binary_search_by(|(indexed_key, _)| indexed_key.as_str().cmp(key))
                .ok()?;
            let matched = seen.get_mut(position)?;
            if *matched || offer.dimensions.get(position)?.1.as_str() != value {
                return None;
            }
            *matched = true;
        }
        Some(offer)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(outcome => ensures
    bytes.len() > MAX_OFFER_FILE_BYTES ==> outcome == Err(OfferListError::FileTooLarge),
    bytes.len() <= MAX_OFFER_FILE_BYTES
        && !decision::scope_admitted(
            partition.accepts_region(region.as_str()),
            !matches!(region, Region::Global),
        )
        ==> outcome == Err(OfferListError::InvalidScope),
    match outcome {
        Ok(index) => index.partition == partition && index.region == region,
        Err(_) => true,
    },
))]
pub fn ingest_offer_file(
    partition: Partition,
    region: Region,
    bytes: &[u8],
) -> Result<PriceIndex, OfferListError> {
    if bytes.len() > MAX_OFFER_FILE_BYTES {
        return Err(OfferListError::FileTooLarge);
    }
    let request_admitted = decision::scope_admitted(
        partition.accepts_region(region.as_str()),
        !matches!(region, Region::Global),
    );
    if !request_admitted {
        return Err(OfferListError::InvalidScope);
    }
    let document = json::parse(bytes)?;
    parse_document(partition, region, &document.0, bytes)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(outcome => ensures
    match outcome {
        Ok(()) => match final(active).as_ref() {
            Some(index) => index.partition == partition && index.region == region,
            None => false,
        },
        Err(error) => outcome == Err(error) && *final(active) == *old(active),
    },
    bytes.len() > MAX_OFFER_FILE_BYTES
        ==> outcome == Err(OfferListError::FileTooLarge),
    bytes.len() <= MAX_OFFER_FILE_BYTES
        && (region == Region::Global || !partition.accepts_region(region.as_str()))
        ==> outcome == Err(OfferListError::InvalidScope),
))]
pub fn activate_offer_file(
    active: &mut Option<PriceIndex>,
    partition: Partition,
    region: Region,
    bytes: &[u8],
) -> Result<(), OfferListError> {
    let parsed: Result<PriceIndex, OfferListError> = ingest_offer_file(partition, region, bytes);
    decision::publish_price_index_parse(active, parsed)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(outcome => ensures
    match outcome {
        Ok(index) => index.partition == partition && index.region == region,
        Err(_) => true,
    },
))]
fn parse_document(
    partition: Partition,
    region: Region,
    document: &Value,
    source_bytes: &[u8],
) -> Result<PriceIndex, OfferListError> {
    let root = object(document)?;
    let format = text_field(root, "formatVersion")?;
    let publication_timestamp = text_field(root, "publicationDate")?;
    let source_date = parse_publication_date(publication_timestamp)?;
    if format != "v1.0" {
        return Err(OfferListError::Malformed);
    }
    let all_products = object_field(root, "products")?;
    let mut budget = IndexBudget::default();
    let mut products = parse_products(all_products, partition, &region, &mut budget)?;
    let terms = object_field(root, "terms")?;
    parse_terms(terms, all_products, &mut products, &mut budget)?;
    let rate_count = products.iter_mut().try_fold(0usize, |count, product| {
        if product.rates.is_empty() {
            return Err(OfferListError::Malformed);
        }
        sort_rates(&mut product.rates, &product.rate_groups);
        count
            .checked_add(product.rates.len())
            .ok_or(OfferListError::TooManyEntries)
    })?;
    Ok(PriceIndex {
        partition,
        region,
        publication_timestamp: copy_text(publication_timestamp)?,
        source_date,
        source_sha256: Sha256::digest(source_bytes).into(),
        rate_count,
        products,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_verify)]
fn parse_products(
    all_products: &Map<String, Value>,
    partition: Partition,
    region: &Region,
    budget: &mut IndexBudget,
) -> Result<Vec<SkuOffer>, OfferListError> {
    validate_collection_size(all_products.len(), MAX_SKUS)?;
    let mut products = Vec::new();
    for (sku_key, product) in all_products {
        if sku_key.len() > MAX_SKU_BYTES {
            return Err(OfferListError::Malformed);
        }
        let product = object(product)?;
        let sku = string(product.get("sku").ok_or(OfferListError::Malformed)?)?;
        if sku.len() > MAX_SKU_BYTES {
            return Err(OfferListError::Malformed);
        }
        validate_text(sku, MAX_TEXT_BYTES)?;
        if sku != sku_key.as_str() {
            return Err(OfferListError::Malformed);
        }
        let attributes = object_field(product, "attributes")?;
        if let Some(scoped) = scope::product_attributes(attributes, partition, region, budget)? {
            let product_family = match product.get("productFamily") {
                Some(family) => {
                    let family = string(family)?;
                    validate_text(family, MAX_TEXT_BYTES)?;
                    Some(family)
                }
                None => None,
            };
            charge(&mut budget.text_bytes, sku.len(), MAX_INDEXED_TEXT_BYTES)?;
            if let Some(family) = product_family {
                charge(&mut budget.text_bytes, family.len(), MAX_INDEXED_TEXT_BYTES)?;
            }
            reserve(&mut products, 1)?;
            products.push(SkuOffer {
                sku: copy_text(sku)?,
                scope: scoped.scope,
                product_family: product_family.map(copy_text).transpose()?,
                dimensions: scoped.dimensions,
                rates: Vec::new(),
                rate_groups: RateGroups::default(),
            });
        }
    }
    if !budget.partition_bound && !products.is_empty() {
        return Err(OfferListError::InvalidScope);
    }
    products.sort_unstable_by(|left, right| left.sku.cmp(&right.sku));
    Ok(products)
}

fn admit_term_keys<'a>(
    terms: &'a Map<String, Value>,
    products: &Map<String, Value>,
) -> Result<Vec<Vec<&'a str>>, OfferListError> {
    validate_collection_size(terms.len(), MAX_TERM_TYPES)?;
    let mut by_type = Vec::new();
    reserve(&mut by_type, terms.len())?;
    let mut total = 0;
    let mut dispatches = 0;
    let mut covered = Vec::new();
    reserve(&mut covered, products.len())?;
    covered.resize(products.len(), false);
    for (term_type, sku_terms) in terms {
        validate_text(term_type, MAX_TEXT_BYTES)?;
        let sku_terms = object(sku_terms)?;
        validate_collection_size(sku_terms.len(), MAX_SKUS)?;
        charge(&mut dispatches, sku_terms.len(), MAX_RATES)?;
        let mut keys = Vec::new();
        for (sku, offer_terms) in sku_terms {
            let offers = object(offer_terms)?;
            charge(&mut total, offers.len(), MAX_RATES)?;
            validate_text(sku, MAX_SKU_BYTES)?;
            let index = products
                .position(sku)
                .ok_or(OfferListError::InconsistentSku)?;
            if !offers.is_empty() {
                *covered
                    .get_mut(index)
                    .ok_or(OfferListError::InconsistentSku)? = true;
            }
            admit_sku_term_keys(sku, offers, &mut keys)?;
        }
        keys.sort_unstable();
        keys.dedup();
        by_type.push(keys);
    }
    if covered.contains(&false) {
        return Err(OfferListError::Malformed);
    }
    Ok(by_type)
}

fn admit_sku_term_keys<'a>(
    sku: &str,
    offer_terms: &'a Map<String, Value>,
    keys: &mut Vec<&'a str>,
) -> Result<(), OfferListError> {
    validate_collection_size(offer_terms.len(), MAX_TERMS_PER_SKU)?;
    reserve(keys, offer_terms.len())?;
    for (key, value) in offer_terms {
        validate_text(key, MAX_TEXT_BYTES)?;
        let term = object(value)?;
        let offer_code = text_field(term, "offerTermCode")?;
        let term_sku = text_field(term, "sku")?;
        validate_text(term_sku, MAX_SKU_BYTES)?;
        if term_sku != sku || aws_term_code(key, sku) != Some(offer_code) {
            return Err(OfferListError::InconsistentSku);
        }
        keys.push(key.as_str());
    }
    Ok(())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_verify)]
fn parse_terms(
    terms: &Map<String, Value>,
    all_products: &Map<String, Value>,
    products: &mut [SkuOffer],
    budget: &mut IndexBudget,
) -> Result<(), OfferListError> {
    let admitted = admit_term_keys(terms, all_products)?;
    if admitted.iter().all(Vec::is_empty) {
        return Err(OfferListError::Malformed);
    }
    let mut keys = RateKeys::default();
    for ((term_type, sku_terms), admitted) in terms.iter().zip(admitted) {
        for (sku, offer_terms) in object(sku_terms)? {
            let product = products
                .binary_search_by(|product| product.sku.as_str().cmp(sku))
                .ok()
                .and_then(|index| products.get_mut(index));
            let offer_terms = object(offer_terms)?;
            keys.clear();
            parse_sku_terms(
                term_type,
                sku,
                offer_terms,
                &admitted,
                product,
                &mut keys,
                budget,
            )?;
        }
    }
    Ok(())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_verify)]
fn parse_sku_terms<'a>(
    term_type: &'a str,
    sku: &str,
    offer_terms: &'a Map<String, Value>,
    admitted_keys: &[&str],
    mut product: Option<&mut SkuOffer>,
    keys: &mut RateKeys<'a>,
    budget: &mut IndexBudget,
) -> Result<(), OfferListError> {
    for (term_key, term_value) in offer_terms {
        let offer_code = aws_term_code(term_key, sku).ok_or(OfferListError::InconsistentSku)?;
        let term = object(term_value)?;
        let starts_on = PriceInstant::parse(text_field(term, "effectiveDate")?)?;
        let attributes = keys.read_attributes(object_field(term, "termAttributes")?, budget)?;
        let dimensions = object_field(term, "priceDimensions")?;
        if dimensions.is_empty() {
            return Err(OfferListError::Malformed);
        }
        validate_collection_size(dimensions.len(), MAX_DIMENSIONS_PER_PRODUCT)?;
        let text_bytes = checked_sum([term_type.len(), offer_code.len()])?;
        let mut term = RateTerm {
            term_type,
            offer_code,
            starts_on,
            attributes,
            text_bytes,
            indexed_attributes: None,
        };
        for (code, value) in dimensions {
            let dimension = RateDimension::parse(
                term_type,
                sku,
                term_key,
                code,
                object(value)?,
                admitted_keys,
            )?;
            dimension.append_rates(&mut term, product.as_deref_mut(), keys, budget)?;
        }
    }
    keys.assign_interval_ends(product.map(|product| product.rates.as_mut_slice()))
}

#[cfg_attr(inventory_verus, verus_verify)]
struct RateTerm<'a> {
    term_type: &'a str,
    offer_code: &'a str,
    starts_on: PriceInstant,
    attributes: Range<usize>,
    text_bytes: usize,
    indexed_attributes: Option<Range<usize>>,
}

#[cfg_attr(inventory_verus, verus_verify)]
struct RateDimension<'a> {
    code: &'a str,
    identity: &'a str,
    description: &'a str,
    unit: &'a str,
    begin: &'a str,
    end: &'a str,
    tier: TierRange,
    applies_to: &'a [Value],
    prices: &'a Map<String, Value>,
}

impl<'a> RateDimension<'a> {
    #[cfg_attr(inventory_verus, verus_verify)]
    fn parse(
        term_type: &str,
        sku: &str,
        term_key: &str,
        code: &'a str,
        value: &'a Map<String, Value>,
        admitted_keys: &[&str],
    ) -> Result<Self, OfferListError> {
        validate_text(code, MAX_TEXT_BYTES)?;
        if code != text_field(value, "rateCode")? {
            return Err(OfferListError::InconsistentSku);
        }
        let identity = aws_rate_dimension_identity(code, sku, term_key, admitted_keys)
            .ok_or(OfferListError::InconsistentSku)?;
        let unit = text_field(value, "unit")?;
        let (begin, end, tier) = if term_type == "Reserved"
            && unit == "Quantity"
            && !value.contains_key("beginRange")
            && !value.contains_key("endRange")
        {
            (
                "",
                "",
                TierRange {
                    begin: 0,
                    end: None,
                },
            )
        } else {
            let begin = text_field(value, "beginRange")?;
            let end = text_field(value, "endRange")?;
            (begin, end, TierRange::parse(begin, end)?)
        };
        let prices = object_field(value, "pricePerUnit")?;
        if prices.is_empty() {
            return Err(OfferListError::Malformed);
        }
        Ok(Self {
            code,
            identity,
            description: text_field(value, "description")?,
            unit,
            begin,
            end,
            tier,
            applies_to: value
                .get("appliesTo")
                .and_then(Value::as_array)
                .ok_or(OfferListError::Malformed)?,
            prices,
        })
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    fn append_rates(
        &self,
        term: &mut RateTerm<'a>,
        mut product: Option<&mut SkuOffer>,
        keys: &mut RateKeys<'a>,
        budget: &mut IndexBudget,
    ) -> Result<(), OfferListError> {
        let applies_to = keys.read_applies_to(self.applies_to, budget)?;
        let mut indexed_applies_to = None;
        let text_bytes = checked_sum([
            term.text_bytes,
            self.code.len(),
            self.description.len(),
            self.unit.len(),
            self.begin.len(),
            self.end.len(),
        ])?;
        for (currency_text, amount_value) in self.prices {
            let currency = Currency::parse(currency_text)?;
            let amount_text = string(amount_value)?;
            let amount = DecimalScaled::parse(amount_text)?.scaled_units();
            if !decision::price_amount_valid(amount) {
                return Err(OfferListError::NegativePrice);
            }
            budget.add_rate(checked_sum([
                text_bytes,
                currency_text.len(),
                amount_text.len(),
            ])?)?;
            reserve(&mut keys.rows, 1)?;
            let amount = Money::new(amount, currency);
            let currency = amount.currency();
            let index = match product.as_deref_mut() {
                Some(product) => Some(self.append_indexed_rate(
                    product,
                    term,
                    keys,
                    &applies_to,
                    &mut indexed_applies_to,
                    amount,
                )?),
                None => None,
            };
            keys.rows.push(RateKey {
                attributes: term.attributes.clone(),
                term_type: term.term_type,
                identity: self.identity,
                unit: self.unit,
                applies_to: applies_to.clone(),
                currency,
                tier: self.tier,
                starts_on: term.starts_on,
                index,
            });
        }
        Ok(())
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(index => ensures
        index.is_ok() ==> {
            let position = index.unwrap();
            &&& position == old(product).rates@.len()
            &&& final(product).rates@.len() == old(product).rates@.len() + 1
            &&& final(product).rates@[position as int].effective.dates.bounds()
                == (term.starts_on, None)
        },
    ))]
    fn append_indexed_rate(
        &self,
        product: &mut SkuOffer,
        term: &mut RateTerm<'a>,
        keys: &RateKeys<'a>,
        applies_range: &Range<usize>,
        indexed_applies_to: &mut Option<Range<usize>>,
        amount: Money,
    ) -> Result<usize, OfferListError> {
        reserve(&mut product.rates, 1)?;
        let term_attributes = store_group(
            &mut product.rate_groups.term_attributes,
            &mut term.indexed_attributes,
            &keys.attributes,
            &term.attributes,
            |&(key, value)| Ok((copy_text(key)?, copy_text(value)?)),
        )?;
        let applies_to = store_group(
            &mut product.rate_groups.applies_to,
            indexed_applies_to,
            &keys.applies_to,
            applies_range,
            |value| copy_text(value),
        )?;
        let index = product.rates.len();
        let rate = IndexedRate {
            term_type: copy_text(term.term_type)?,
            identity: copy_text(self.identity)?,
            offer_term_code: copy_text(term.offer_code)?,
            term_attributes,
            dimension_code: copy_text(self.code)?,
            description: copy_text(self.description)?,
            unit: copy_text(self.unit)?,
            begin_range: copy_text(self.begin)?,
            end_range: copy_text(self.end)?,
            applies_to,
            shared: product.scope == scope::ProductScope::Shared,
            effective: EffectiveInterval {
                dates: decision::retain_start(term.starts_on),
            },
            amount,
        };
        decision::append_exact(&mut product.rates, rate);
        Ok(index)
    }
}

impl TierRange {
    fn parse(begin: &str, end: &str) -> Result<Self, OfferListError> {
        let begin = parse_tier_bound(begin)?;
        let infinite = end == "Inf";
        let finite_end = if infinite { 0 } else { parse_tier_bound(end)? };
        decision::tier_bounds_valid(begin, infinite, finite_end)
            .then_some(Self {
                begin,
                end: (!infinite).then_some(finite_end),
            })
            .ok_or(OfferListError::InvalidRange)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
struct RateKey<'a> {
    attributes: Range<usize>,
    term_type: &'a str,
    identity: &'a str,
    unit: &'a str,
    applies_to: Range<usize>,
    currency: Currency,
    tier: TierRange,
    starts_on: PriceInstant,
    index: Option<usize>,
}

#[derive(Default)]
struct RateKeys<'a> {
    attributes: Vec<(&'a str, &'a str)>,
    applies_to: Vec<&'a str>,
    applies_scratch: Vec<&'a str>,
    rows: Vec<RateKey<'a>>,
}

impl<'a> RateKeys<'a> {
    fn clear(&mut self) {
        self.attributes.clear();
        self.applies_to.clear();
        self.rows.clear();
    }

    fn read_attributes(
        &mut self,
        values: &'a Map<String, Value>,
        budget: &mut IndexBudget,
    ) -> Result<Range<usize>, OfferListError> {
        validate_collection_size(values.len(), MAX_DIMENSIONS_PER_PRODUCT)?;
        charge(&mut budget.dimensions, values.len(), MAX_INDEXED_DIMENSIONS)?;
        reserve(&mut self.attributes, values.len())?;
        let start = self.attributes.len();
        let mut bytes = 0;
        for (key, value) in values {
            let value = attribute(key, value)?;
            bytes = checked_sum([bytes, key.len(), value.len()])?;
            self.attributes.push((key, value));
        }
        self.attributes
            .get_mut(start..)
            .ok_or(OfferListError::Malformed)?
            .sort_unstable();
        charge(&mut budget.text_bytes, bytes, MAX_INDEXED_TEXT_BYTES)?;
        Ok(start..self.attributes.len())
    }

    fn read_applies_to(
        &mut self,
        values: &'a [Value],
        budget: &mut IndexBudget,
    ) -> Result<Range<usize>, OfferListError> {
        charge(&mut budget.applies_to, values.len(), MAX_INDEXED_APPLIES_TO)?;
        reserve(&mut self.applies_scratch, values.len())?;
        for value in values {
            let value = string(value)?;
            validate_text(value, MAX_TEXT_BYTES)?;
            charge(&mut budget.text_bytes, value.len(), MAX_INDEXED_TEXT_BYTES)?;
            self.applies_scratch.push(value);
        }
        self.applies_scratch.sort_unstable();
        self.applies_scratch.dedup();
        let start = self.applies_to.len();
        reserve(&mut self.applies_to, self.applies_scratch.len())?;
        self.applies_to.append(&mut self.applies_scratch);
        Ok(start..self.applies_to.len())
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
fn compare_items<T: Ord>(items: &[T], left: &Range<usize>, right: &Range<usize>) -> Ordering {
    if left == right {
        Ordering::Equal
    } else {
        items.get(left.clone()).cmp(&items.get(right.clone()))
    }
}

fn sort_rates(rates: &mut [IndexedRate], groups: &RateGroups) {
    rates.sort_unstable_by(|left, right| {
        left.effective
            .starts_at()
            .cmp(&right.effective.starts_at())
            .then_with(|| left.term_type.cmp(&right.term_type))
            .then_with(|| {
                compare_items(
                    &groups.term_attributes,
                    &left.term_attributes,
                    &right.term_attributes,
                )
            })
            .then_with(|| left.description.cmp(&right.description))
            .then_with(|| left.dimension_code.cmp(&right.dimension_code))
            .then_with(|| left.unit.cmp(&right.unit))
            .then_with(|| left.begin_range.cmp(&right.begin_range))
            .then_with(|| left.end_range.cmp(&right.end_range))
            .then_with(|| compare_items(&groups.applies_to, &left.applies_to, &right.applies_to))
            .then_with(|| {
                left.amount
                    .currency()
                    .code()
                    .cmp(&right.amount.currency().code())
            })
            .then_with(|| left.offer_term_code.cmp(&right.offer_term_code))
    });
}

fn aws_term_code<'a>(key: &'a str, sku: &str) -> Option<&'a str> {
    if !valid_dimension_identity(key) {
        return None;
    }
    let code = key.strip_prefix(sku)?.strip_prefix('.')?;
    code.split('.').all(aws_term_component).then_some(code)
}

fn aws_rate_dimension_identity<'a>(
    key: &'a str,
    sku: &str,
    term_key: &str,
    admitted_keys: &[&str],
) -> Option<&'a str> {
    if !valid_dimension_identity(key) || !valid_dimension_identity(term_key) {
        return None;
    }
    let suffix = key.strip_prefix(term_key)?.strip_prefix('.')?;
    let after_owner = admitted_keys.partition_point(|key| *key <= term_key);
    let longer = admitted_keys.get(after_owner..)?;
    if has_admitted_term_prefix(longer, key) {
        return None;
    }
    let identity = match suffix
        .strip_prefix(term_key)
        .and_then(|rest| rest.strip_prefix('.'))
    {
        Some(_) if has_admitted_term_prefix(longer, suffix) => return None,
        Some(leaf) => leaf,
        None => suffix,
    };
    if let Some((inner_sku, remainder)) = identity.split_once('.') {
        let term_code = aws_term_code(term_key, sku)?;
        let inner_term = remainder
            .split_once('.')
            .map_or(remainder, |(term, _)| term);
        if identity
            .split_at_checked(sku.len())
            .is_some_and(|(prefix, rest)| prefix.eq_ignore_ascii_case(sku) && rest.starts_with('.'))
            || remainder
                .split_at_checked(term_code.len())
                .is_some_and(|(code, rest)| {
                    code.eq_ignore_ascii_case(term_code)
                        && (rest.is_empty() || rest.starts_with('.'))
                })
            || ((inner_sku.len() == 16 || inner_sku.contains('-'))
                && aws_term_component(inner_sku)
                && aws_term_component(inner_term))
            || has_admitted_term_prefix(admitted_keys, identity)
        {
            return None;
        }
    }
    valid_dimension_identity(identity).then_some(identity)
}

fn has_admitted_term_prefix(mut keys: &[&str], suffix: &str) -> bool {
    for (offset, byte) in suffix.bytes().enumerate() {
        match keys {
            [] => return false,
            [key] => {
                return suffix
                    .strip_prefix(*key)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'));
            }
            [first, ..] if byte == b'.' && first.len() == offset => return true,
            _ => {}
        }
        let at_offset = |key: &&str| key.as_bytes().get(offset).copied();
        let start = keys.partition_point(|key| at_offset(key) < Some(byte));
        let end = keys.partition_point(|key| at_offset(key) <= Some(byte));
        let Some(matching) = keys.get(start..end) else {
            return false;
        };
        keys = matching;
    }
    keys.first().is_some_and(|key| key.len() == suffix.len())
}

fn valid_dimension_identity(identity: &str) -> bool {
    !identity.is_empty() && identity.split('.').all(|part| !part.is_empty())
}

fn aws_term_component(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

fn object(value: &Value) -> Result<&Map<String, Value>, OfferListError> {
    value.as_object().ok_or(OfferListError::Malformed)
}

fn object_field<'a>(
    values: &'a Map<String, Value>,
    key: &str,
) -> Result<&'a Map<String, Value>, OfferListError> {
    object(values.get(key).ok_or(OfferListError::Malformed)?)
}

fn string(value: &Value) -> Result<&str, OfferListError> {
    value.as_str().ok_or(OfferListError::Malformed)
}

fn text_field<'a>(object: &'a Map<String, Value>, key: &str) -> Result<&'a str, OfferListError> {
    let value = object
        .get(key)
        .and_then(Value::as_str)
        .ok_or(OfferListError::Malformed)?;
    validate_text(value, MAX_TEXT_BYTES)?;
    Ok(value)
}

fn validate_text(value: &str, maximum: usize) -> Result<(), OfferListError> {
    if value.is_empty()
        || value.len() > maximum
        || value.bytes().any(|byte| byte.is_ascii_control())
    {
        return Err(OfferListError::Malformed);
    }
    Ok(())
}

fn attribute<'a>(key: &str, value: &'a Value) -> Result<&'a str, OfferListError> {
    validate_text(key, MAX_TEXT_BYTES)?;
    let value = string(value)?;
    if key != "operation" || !value.is_empty() {
        validate_text(value, MAX_TEXT_BYTES)?;
    }
    Ok(value)
}

fn parse_tier_bound(value: &str) -> Result<i128, OfferListError> {
    DecimalScaled::parse(value)
        .map(DecimalScaled::scaled_units)
        .map_err(|_| OfferListError::InvalidRange)
}

#[derive(Default)]
struct IndexBudget {
    partition_bound: bool,
    text_bytes: usize,
    dimensions: usize,
    applies_to: usize,
    rates: usize,
}

impl IndexBudget {
    fn add_rate(&mut self, text_bytes: usize) -> Result<(), OfferListError> {
        charge(&mut self.rates, 1, MAX_RATES)?;
        charge(&mut self.dimensions, 1, MAX_INDEXED_DIMENSIONS)?;
        charge(&mut self.text_bytes, text_bytes, MAX_INDEXED_TEXT_BYTES)
    }
}

fn charge(total: &mut usize, amount: usize, limit: usize) -> Result<(), OfferListError> {
    *total =
        decision::charge_within(*total, amount, limit).ok_or(OfferListError::TooManyEntries)?;
    Ok(())
}

fn checked_sum(lengths: impl IntoIterator<Item = usize>) -> Result<usize, OfferListError> {
    lengths
        .into_iter()
        .try_fold(0usize, usize::checked_add)
        .ok_or(OfferListError::TooManyEntries)
}

fn reserve<T>(values: &mut Vec<T>, count: usize) -> Result<(), OfferListError> {
    values
        .try_reserve(count)
        .map_err(|_| OfferListError::AllocationFailed)
}

fn copy_text(value: &str) -> Result<String, OfferListError> {
    let mut result = String::new();
    result
        .try_reserve_exact(value.len())
        .map_err(|_| OfferListError::AllocationFailed)?;
    result.push_str(value);
    Ok(result)
}

fn copy_items<T>(
    items: impl ExactSizeIterator<Item = Result<T, OfferListError>>,
) -> Result<Vec<T>, OfferListError> {
    let mut result = Vec::new();
    reserve(&mut result, items.len())?;
    for item in items {
        result.push(item?);
    }
    Ok(result)
}

fn store_group<S, T>(
    arena: &mut Vec<T>,
    slot: &mut Option<Range<usize>>,
    source: &[S],
    source_range: &Range<usize>,
    mut to_owned: impl FnMut(&S) -> Result<T, OfferListError>,
) -> Result<Range<usize>, OfferListError> {
    if let Some(range) = slot {
        return Ok(range.clone());
    }
    let items = source
        .get(source_range.clone())
        .ok_or(OfferListError::Malformed)?;
    reserve(arena, items.len())?;
    let start = arena.len();
    for item in items {
        arena.push(to_owned(item)?);
    }
    let range = start..arena.len();
    *slot = Some(range.clone());
    Ok(range)
}

fn validate_collection_size(length: usize, maximum: usize) -> Result<(), OfferListError> {
    (length <= maximum)
        .then_some(())
        .ok_or(OfferListError::TooManyEntries)
}

#[cfg(kani)]
mod intake_boundary_proofs {
    use super::{OfferListError, ingest_offer_file};
    use inventory_core::inventory::Region;
    use inventory_fleet_core::Partition;

    const OFFERED_REGION_FILE: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{"S":{"sku":"S","attributes":{"regionCode":"us-east-1"}}},"terms":{"OnDemand":{"S":{"S.VALID":{"sku":"S","offerTermCode":"VALID","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"S.VALID.hourly":{"rateCode":"S.VALID.hourly","description":"hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.01"}}}}}}}}"#;

    #[kani::proof]
    #[kani::unwind(32)]
    fn invalid_raw_region_is_rejected_before_typed_intake_and_unoffered_typed_region_stays_unpriced()
     {
        let invalid_raw_region: bool = kani::any();
        let raw_region = if invalid_raw_region {
            "not-a-region"
        } else {
            "us-east-1"
        };
        let typed_region = Region::parse(raw_region);
        if invalid_raw_region {
            assert!(typed_region.is_err());
            kani::cover!(
                typed_region.is_err(),
                "invalid raw region is rejected before typed intake"
            );
            return;
        }
        assert!(typed_region.is_ok());
        kani::cover!(
            typed_region.is_ok(),
            "valid raw region reaches typed intake"
        );
        let index = ingest_offer_file(
            Partition::Aws,
            Region::parse("us-east-2").unwrap(),
            OFFERED_REGION_FILE,
        )
        .unwrap();
        assert!(index.products().is_empty());
        assert_eq!(index.rate_count(), 0);
        kani::cover!(
            index.rate_count() == 0,
            "unoffered typed region remains unpriced"
        );
        assert!(index.sku("S", &[("regionCode", "us-east-2")]).is_none());
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn global_request_region_is_rejected_by_public_intake() {
        let result = ingest_offer_file(Partition::Aws, Region::Global, b"{}");
        assert_eq!(result, Err(OfferListError::InvalidScope));
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod rate_code_grammar_tests {
    use super::{aws_rate_dimension_identity, aws_term_code};

    const ADMITTED: &[&str] = &["S.t1", "X.t2", "other.v2", "rate.other", "sku.part.term.v2"];

    #[test]
    fn dimension_identity_distinguishes_dotted_leaves_from_nested_term_keys() {
        for (suffix, expected) in [
            ("hourly", Some("hourly")),
            ("usage.rate", Some("usage.rate")),
            ("m5.large-Hrs", Some("m5.large-Hrs")),
            ("rate.v2", Some("rate.v2")),
            ("rate.v2.patch", Some("rate.v2.patch")),
            ("RATE.V2.PATCH", Some("RATE.V2.PATCH")),
            ("S.t1.rate.v2.patch", Some("rate.v2.patch")),
            ("S.t1.hourly", Some("hourly")),
            ("S.t1.", None),
            ("S.t1..hourly", None),
            ("S.t1.hourly.", None),
            ("S.t1.hourly..special", None),
            ("X.t2x.hourly", Some("X.t2x.hourly")),
            ("WRONG-SKU.WRONG-TERM", None),
            ("WRONG-SKU.WRONG-TERM.hourly", None),
            ("wrong-sku.wrong-term.hourly", None),
            ("wrong-sku.WRONG-TERM.SharedRate", None),
            ("WRONG-SKU.t1.hourly", None),
            ("x.t1", None),
            ("S.WRONG-TERM.hourly", None),
            ("X.t2", None),
            ("X.t2.hourly", None),
            ("sku.part.term.v2.hourly", None),
        ] {
            let key = format!("S.t1.{suffix}");
            let identity = aws_rate_dimension_identity(&key, "S", "S.t1", ADMITTED);
            assert_eq!(identity, expected, "dimension key {key:?}");
        }
    }

    #[test]
    fn term_codes_require_nonempty_components_and_allow_dotted_codes() {
        assert_eq!(aws_term_code("S.t1.X", "S"), Some("t1.X"));
        for key in ["S.", "S..t1", "S.t1.", "S.t1..X"] {
            assert_eq!(aws_term_code(key, "S"), None, "term key {key:?}");
        }
        assert_eq!(aws_term_code("S..t1", "S."), None);
        assert_eq!(
            aws_rate_dimension_identity("S..t1.hourly", "S", "S..t1", ADMITTED),
            None
        );
    }

    #[test]
    fn repeated_exact_owner_survives_shorter_prefix_but_not_longer_competitor() {
        let term_key = "S.t1.X";
        let code = "S.t1.X.S.t1.X.hourly";
        let shorter_prefix_and_owner = ["S.t1", "S.t1.X"];
        assert_eq!(
            aws_rate_dimension_identity(code, "S", term_key, &shorter_prefix_and_owner),
            Some("hourly")
        );

        let longer_competing_owner = ["S.t1", "S.t1.X", "S.t1.X.hourly"];
        assert_eq!(
            aws_rate_dimension_identity(code, "S", term_key, &longer_competing_owner),
            None
        );
    }
}
