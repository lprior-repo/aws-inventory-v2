use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use serde_json::{Map, Value};
use std::cmp::Ordering;
use std::ops::Range;
use std::sync::Arc;
use thiserror::Error;
#[cfg(inventory_verus)]
use vstd::prelude::*;

use super::p01::{Currency, DecimalScaled, Money, PriceDate, PriceError};

mod decision;
mod json;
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

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectiveInterval {
    dates: decision::EffectiveDates<PriceDate>,
}

impl EffectiveInterval {
    pub const fn starts_on(self) -> PriceDate {
        self.dates.starts_on()
    }

    pub const fn ends_before(self) -> Option<PriceDate> {
        self.dates.ends_before()
    }

    pub fn contains(self, date: PriceDate) -> bool {
        decision::date_in_interval(
            date_key(date),
            date_key(self.starts_on()),
            self.ends_before().map_or(0, date_key),
        )
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexedRate {
    term_type: String,
    offer_term_code: String,
    term_attributes: Arc<Vec<Attribute>>,
    dimension_code: String,
    description: String,
    unit: String,
    begin_range: String,
    end_range: String,
    applies_to: Arc<Vec<String>>,
    effective: EffectiveInterval,
    amount: Money,
}

impl IndexedRate {
    pub fn term_type(&self) -> &str {
        &self.term_type
    }

    pub fn offer_term_code(&self) -> &str {
        &self.offer_term_code
    }

    pub fn term_attributes(&self) -> &[(String, String)] {
        self.term_attributes.as_slice()
    }

    pub fn dimension_code(&self) -> &str {
        &self.dimension_code
    }

    pub fn rate_code(&self) -> &str {
        &self.dimension_code
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    pub fn unit(&self) -> &str {
        &self.unit
    }

    pub fn begin_range(&self) -> &str {
        &self.begin_range
    }

    pub fn end_range(&self) -> &str {
        &self.end_range
    }

    pub fn applies_to(&self) -> &[String] {
        self.applies_to.as_slice()
    }

    pub const fn effective_interval(&self) -> EffectiveInterval {
        self.effective
    }

    pub const fn amount(&self) -> Money {
        self.amount
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkuOffer {
    sku: String,
    dimensions: Vec<Attribute>,
    rates: Vec<IndexedRate>,
}

impl SkuOffer {
    pub fn sku(&self) -> &str {
        &self.sku
    }

    pub fn dimensions(&self) -> &[(String, String)] {
        &self.dimensions
    }

    pub fn rates(&self) -> &[IndexedRate] {
        &self.rates
    }

    pub fn rates_at(&self, date: PriceDate) -> impl Iterator<Item = &IndexedRate> {
        self.rates.iter().filter(move |rate| rate.effective.contains(date))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PriceIndex {
    partition: Partition,
    region: Region,
    publication_timestamp: String,
    source_date: PriceDate,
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

    pub const fn rate_count(&self) -> usize {
        self.rate_count
    }

    pub fn products(&self) -> &[SkuOffer] {
        &self.products
    }

    pub fn sku(&self, sku: &str, dimensions: &[(&str, &str)]) -> Option<&SkuOffer> {
        let index = self
            .products
            .binary_search_by(|offer| offer.sku.as_str().cmp(sku))
            .ok()?;
        let offer = self.products.get(index)?;
        if dimensions.len() > MAX_DIMENSIONS_PER_PRODUCT
            || offer.dimensions.len() != dimensions.len()
        {
            return None;
        }
        let unique_keys = dimensions.iter().enumerate().all(|(index, (key, _))| {
            dimensions
                .iter()
                .take(index)
                .all(|(previous, _)| previous != key)
        });
        let same_dimensions = unique_keys
            && offer.dimensions.iter().all(|(key, value)| {
                dimensions
                    .iter()
                    .any(|(requested_key, requested_value)| {
                        key.as_str() == *requested_key && value.as_str() == *requested_value
                    })
            });
        same_dimensions.then_some(offer)
    }
}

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
    let document = json::parse(bytes).map_err(|_| OfferListError::Malformed)?;
    parse_document(partition, region, &document.0)
}

pub fn activate_offer_file(
    active: &mut Option<PriceIndex>,
    partition: Partition,
    region: Region,
    bytes: &[u8],
) -> Result<(), OfferListError> {
    decision::publish_validated(active, ingest_offer_file(partition, region, bytes))
}

fn parse_document(
    partition: Partition,
    region: Region,
    document: &Value,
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
        sort_rates(&mut product.rates);
        count
            .checked_add(product.rates.len())
            .ok_or(OfferListError::TooManyEntries)
    })?;
    Ok(PriceIndex {
        partition,
        region,
        publication_timestamp: copy_text(publication_timestamp)?,
        source_date,
        rate_count,
        products,
    })
}

fn parse_products(
    all_products: &Map<String, Value>,
    partition: Partition,
    region: &Region,
    budget: &mut IndexBudget,
) -> Result<Vec<SkuOffer>, OfferListError> {
    validate_collection_size(all_products.len(), MAX_SKUS)?;
    let mut products = Vec::new();
    for (sku_key, product) in all_products {
        let product = object(product)?;
        let sku = text_field(product, "sku")?;
        if sku != sku_key.as_str() || sku.len() > MAX_SKU_BYTES {
            return Err(OfferListError::Malformed);
        }
        let attributes = object_field(product, "attributes")?;
        if let Some(dimensions) = product_attributes(attributes, partition, region, budget)? {
            reserve(&mut products, 1)?;
            products.push(SkuOffer {
                sku: copy_text(sku)?,
                dimensions,
                rates: Vec::new(),
            });
        }
    }
    products.sort_unstable_by(|left, right| left.sku.cmp(&right.sku));
    Ok(products)
}

fn parse_terms(
    terms: &Map<String, Value>,
    all_products: &Map<String, Value>,
    products: &mut [SkuOffer],
    budget: &mut IndexBudget,
) -> Result<(), OfferListError> {
    validate_collection_size(terms.len(), MAX_TERM_TYPES)?;
    let mut keys = RateKeys::default();
    for (term_type, sku_terms_value) in terms {
        validate_text(term_type, MAX_TEXT_BYTES)?;
        let sku_terms = object(sku_terms_value)?;
        validate_collection_size(sku_terms.len(), MAX_SKUS)?;
        for (sku, offer_terms) in sku_terms {
            validate_text(sku, MAX_SKU_BYTES)?;
            let product = match products.binary_search_by(|product| product.sku.as_str().cmp(sku)) {
                Ok(index) => Some(
                    products.get_mut(index).ok_or(OfferListError::InconsistentSku)?,
                ),
                Err(_) if all_products.contains_key(sku) => None,
                Err(_) => return Err(OfferListError::InconsistentSku),
            };
            keys.clear();
            parse_sku_terms(term_type, sku, object(offer_terms)?, product, &mut keys, budget)?;
        }
    }
    Ok(())
}

fn parse_sku_terms<'a>(
    term_type: &'a str,
    sku: &str,
    offer_terms: &'a Map<String, Value>,
    mut product: Option<&mut SkuOffer>,
    keys: &mut RateKeys<'a>,
    budget: &mut IndexBudget,
) -> Result<(), OfferListError> {
    validate_collection_size(offer_terms.len(), MAX_TERMS_PER_SKU)?;
    for (term_code, term_value) in offer_terms {
        validate_text(term_code, MAX_TEXT_BYTES)?;
        let term = object(term_value)?;
        let offer_code = text_field(term, "offerTermCode")?;
        if text_field(term, "sku")? != sku || !aws_term_key_matches(term_code, sku, offer_code) {
            return Err(OfferListError::InconsistentSku);
        }
        let starts_on = parse_effective_date(text_field(term, "effectiveDate")?)?;
        let (attributes, attribute_bytes) =
            keys.read_attributes(object_field(term, "termAttributes")?)?;
        let dimensions = object_field(term, "priceDimensions")?;
        if dimensions.is_empty() {
            return Err(OfferListError::Malformed);
        }
        validate_collection_size(dimensions.len(), MAX_DIMENSIONS_PER_PRODUCT)?;
        let text_bytes =
            checked_sum([term_type.len(), term_code.len(), offer_code.len(), attribute_bytes])?;
        let mut term = RateTerm {
            term_type,
            offer_code,
            starts_on,
            attributes,
            text_bytes,
            indexed_attributes: None,
        };
        for (code, value) in dimensions {
            let dimension = RateDimension::parse(sku, offer_code, code, object(value)?)?;
            dimension.append_rates(&mut term, product.as_deref_mut(), keys, budget)?;
        }
    }
    keys.assign_interval_ends(product.map(|product| product.rates.as_mut_slice()))
}

struct RateTerm<'a> {
    term_type: &'a str,
    offer_code: &'a str,
    starts_on: PriceDate,
    attributes: Range<usize>,
    text_bytes: usize,
    indexed_attributes: Option<Arc<Vec<Attribute>>>,
}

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
    fn parse(
        sku: &str,
        offer_code: &str,
        code: &'a str,
        value: &'a Map<String, Value>,
    ) -> Result<Self, OfferListError> {
        validate_text(code, MAX_TEXT_BYTES)?;
        if code != text_field(value, "rateCode")? {
            return Err(OfferListError::InconsistentSku);
        }
        let identity = aws_rate_dimension_identity(code, sku, offer_code)
            .ok_or(OfferListError::InconsistentSku)?;
        let begin = text_field(value, "beginRange")?;
        let end = text_field(value, "endRange")?;
        let tier = TierRange::parse(begin, end)?;
        let prices = object_field(value, "pricePerUnit")?;
        if prices.is_empty() {
            return Err(OfferListError::Malformed);
        }
        Ok(Self {
            code,
            identity,
            description: text_field(value, "description")?,
            unit: text_field(value, "unit")?,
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
            budget.add_rate(checked_sum([text_bytes, currency_text.len(), amount_text.len()])?)?;
            reserve(&mut keys.rows, 1)?;
            let amount = Money::new(amount, currency);
            let currency = amount.currency();
            let index = match product.as_deref_mut() {
                Some(product) => Some(self.append_indexed_rate(
                    &mut product.rates,
                    term,
                    keys,
                    applies_to.clone(),
                    &mut indexed_applies_to,
                    amount,
                )?),
                None => None,
            };
            keys.rows.push(RateKey {
                attributes: term.attributes.clone(),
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

    fn append_indexed_rate(
        &self,
        rates: &mut Vec<IndexedRate>,
        term: &mut RateTerm<'a>,
        keys: &RateKeys<'a>,
        applies_range: Range<usize>,
        indexed_applies_to: &mut Option<Arc<Vec<String>>>,
        amount: Money,
    ) -> Result<usize, OfferListError> {
        reserve(rates, 1)?;
        let attributes_range = term.attributes.clone();
        let term_attributes = shared_items(&mut term.indexed_attributes, || {
            let items = keys
                .attributes
                .get(attributes_range)
                .ok_or(OfferListError::Malformed)?;
            copy_items(
                items.iter().map(|&(key, value)| Ok((copy_text(key)?, copy_text(value)?))),
            )
        })?;
        let applies_to = shared_items(indexed_applies_to, || {
            let items = keys
                .applies_to
                .get(applies_range)
                .ok_or(OfferListError::Malformed)?;
            copy_items(items.iter().map(|value| copy_text(value)))
        })?;
        let index = rates.len();
        let rate = IndexedRate {
            term_type: copy_text(term.term_type)?,
            offer_term_code: copy_text(term.offer_code)?,
            term_attributes,
            dimension_code: copy_text(self.code)?,
            description: copy_text(self.description)?,
            unit: copy_text(self.unit)?,
            begin_range: copy_text(self.begin)?,
            end_range: copy_text(self.end)?,
            applies_to,
            effective: EffectiveInterval {
                dates: decision::retain_start(term.starts_on),
            },
            amount,
        };
        decision::append_exact(rates, rate);
        Ok(index)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct TierRange {
    begin: u64,
    end: Option<u64>,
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

    fn overlaps_next(self, next: Self) -> bool {
        self.end.is_none_or(|end| next.begin < end)
    }
}

struct RateKey<'a> {
    attributes: Range<usize>,
    identity: &'a str,
    unit: &'a str,
    applies_to: Range<usize>,
    currency: Currency,
    tier: TierRange,
    starts_on: PriceDate,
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
    ) -> Result<(Range<usize>, usize), OfferListError> {
        validate_collection_size(values.len(), MAX_DIMENSIONS_PER_PRODUCT)?;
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
        Ok((start..self.attributes.len(), bytes))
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

    fn assign_interval_ends(
        &mut self,
        mut rates: Option<&mut [IndexedRate]>,
    ) -> Result<(), OfferListError> {
        let attributes = &self.attributes;
        let applies_to = &self.applies_to;
        let group = |left: &RateKey<'a>, right: &RateKey<'a>| {
            left.identity
                .cmp(right.identity)
                .then_with(|| left.unit.cmp(right.unit))
                .then_with(|| left.currency.code().cmp(&right.currency.code()))
                .then_with(|| compare_items(attributes, &left.attributes, &right.attributes))
                .then_with(|| compare_items(applies_to, &left.applies_to, &right.applies_to))
        };
        self.rows.sort_unstable_by(|left, right| {
            group(left, right)
                .then_with(|| left.tier.cmp(&right.tier))
                .then_with(|| left.starts_on.cmp(&right.starts_on))
        });
        for (current, next) in self.rows.iter().zip(self.rows.iter().skip(1)) {
            if group(current, next) != Ordering::Equal {
                continue;
            }
            if current.tier != next.tier {
                if current.tier.overlaps_next(next.tier) {
                    return Err(OfferListError::InvalidRange);
                }
                continue;
            }
            let earlier = date_key(current.starts_on);
            let later = date_key(next.starts_on);
            let accepted = match (rates.as_deref_mut(), current.index) {
                (Some(rates), Some(index)) => {
                    let rate = rates.get_mut(index).ok_or(OfferListError::Malformed)?;
                    decision::close_interval(
                        &mut rate.effective.dates,
                        earlier,
                        later,
                        next.starts_on,
                    )
                }
                _ => decision::effective_interval_end(earlier, later).is_some(),
            };
            if !accepted {
                return Err(OfferListError::DuplicateRate);
            }
        }
        Ok(())
    }
}

fn compare_items<T: Ord>(items: &[T], left: &Range<usize>, right: &Range<usize>) -> Ordering {
    if left == right {
        Ordering::Equal
    } else {
        items.get(left.clone()).cmp(&items.get(right.clone()))
    }
}

fn sort_rates(rates: &mut [IndexedRate]) {
    rates.sort_unstable_by(|left, right| {
        left.effective
            .starts_on()
            .cmp(&right.effective.starts_on())
            .then_with(|| left.term_type.cmp(&right.term_type))
            .then_with(|| left.term_attributes.cmp(&right.term_attributes))
            .then_with(|| left.description.cmp(&right.description))
            .then_with(|| left.dimension_code.cmp(&right.dimension_code))
            .then_with(|| left.unit.cmp(&right.unit))
            .then_with(|| left.begin_range.cmp(&right.begin_range))
            .then_with(|| left.end_range.cmp(&right.end_range))
            .then_with(|| left.applies_to.cmp(&right.applies_to))
            .then_with(|| left.amount.currency().code().cmp(&right.amount.currency().code()))
            .then_with(|| left.offer_term_code.cmp(&right.offer_term_code))
    });
}

fn aws_term_key_matches(key: &str, sku: &str, term_code: &str) -> bool {
    key.strip_prefix(sku)
        .and_then(|suffix| suffix.strip_prefix('.'))
        .is_some_and(|suffix| suffix == term_code)
}

fn aws_rate_dimension_identity<'a>(key: &'a str, sku: &str, term_code: &str) -> Option<&'a str> {
    let suffix = key
        .strip_prefix(sku)?
        .strip_prefix('.')?
        .strip_prefix(term_code)?
        .strip_prefix('.')?;
    let identity = match suffix.strip_prefix(sku).and_then(|remainder| remainder.strip_prefix('.')) {
        Some(remainder) => remainder.strip_prefix(term_code)?.strip_prefix('.')?,
        None => suffix,
    };
    (!identity.is_empty()).then_some(identity)
}

fn parse_publication_date(value: &str) -> Result<PriceDate, OfferListError> {
    parse_utc_timestamp(value)
        .map(|(date, _, _, _)| date)
        .map_err(|_| OfferListError::InvalidPublicationDate)
}

fn parse_effective_date(value: &str) -> Result<PriceDate, OfferListError> {
    if value.len() == 10 {
        return PriceDate::parse(value).map_err(|_| OfferListError::InvalidEffectiveDate);
    }
    match parse_utc_timestamp(value) {
        Ok((date, 0, 0, 0)) => Ok(date),
        _ => Err(OfferListError::InvalidEffectiveDate),
    }
}

fn parse_utc_timestamp(value: &str) -> Result<(PriceDate, u8, u8, u8), ()> {
    let bytes = value.as_bytes();
    if bytes.len() != 20
        || bytes.get(4) != Some(&b'-')
        || bytes.get(7) != Some(&b'-')
        || bytes.get(10) != Some(&b'T')
        || bytes.get(13) != Some(&b':')
        || bytes.get(16) != Some(&b':')
        || bytes.get(19) != Some(&b'Z')
        || bytes.iter().enumerate().any(|(index, byte)| {
            !matches!(index, 4 | 7 | 10 | 13 | 16 | 19) && !byte.is_ascii_digit()
        })
    {
        return Err(());
    }
    let date = PriceDate::parse(value.get(..10).ok_or(())?).map_err(|_| ())?;
    let hour = value.get(11..13).and_then(|part| part.parse::<u8>().ok()).ok_or(())?;
    let minute = value.get(14..16).and_then(|part| part.parse::<u8>().ok()).ok_or(())?;
    let second = value.get(17..19).and_then(|part| part.parse::<u8>().ok()).ok_or(())?;
    if hour >= 24 || minute >= 60 || second >= 60 {
        return Err(());
    }
    Ok((date, hour, minute, second))
}

fn date_key(date: PriceDate) -> u32 {
    u32::from(date.year())
        .saturating_mul(10_000)
        .saturating_add(u32::from(date.month()).saturating_mul(100))
        .saturating_add(u32::from(date.day()))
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
    if value.is_empty() || value.len() > maximum || value.bytes().any(|byte| byte.is_ascii_control()) {
        return Err(OfferListError::Malformed);
    }
    Ok(())
}

fn regional_product_matches(
    partition: Partition,
    requested_region: &Region,
    product_region: &str,
) -> Result<bool, OfferListError> {
    if product_region == "global" {
        return Ok(false);
    }
    if !Region::is_valid(product_region) || !partition.accepts_region(product_region) {
        return Err(OfferListError::InvalidScope);
    }
    Ok(product_region == requested_region.as_str())
}

fn product_attributes(
    values: &Map<String, Value>,
    partition: Partition,
    requested_region: &Region,
    budget: &mut IndexBudget,
) -> Result<Option<Vec<Attribute>>, OfferListError> {
    validate_collection_size(values.len(), MAX_DIMENSIONS_PER_PRODUCT)?;
    let mut product_region = None;
    let mut bytes = 0;
    for (key, value) in values {
        let value = attribute(key, value)?;
        bytes = checked_sum([bytes, key.len(), value.len()])?;
        if key == "regionCode" {
            product_region = Some(value);
        }
    }
    let product_region = product_region.ok_or(OfferListError::InvalidScope)?;
    let matches = regional_product_matches(partition, requested_region, product_region)?;
    charge(&mut budget.dimensions, values.len(), MAX_INDEXED_DIMENSIONS)?;
    charge(&mut budget.text_bytes, bytes, MAX_INDEXED_TEXT_BYTES)?;
    if !decision::regional_offer_matches(matches) {
        return Ok(None);
    }
    let mut dimensions = copy_items(values.iter().map(|(key, value)| {
        Ok((copy_text(key)?, copy_text(string(value)?)?))
    }))?;
    dimensions.sort_unstable();
    Ok(Some(dimensions))
}

fn attribute<'a>(key: &str, value: &'a Value) -> Result<&'a str, OfferListError> {
    validate_text(key, MAX_TEXT_BYTES)?;
    let value = string(value)?;
    if key != "operation" || !value.is_empty() {
        validate_text(value, MAX_TEXT_BYTES)?;
    }
    Ok(value)
}

fn parse_tier_bound(value: &str) -> Result<u64, OfferListError> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(OfferListError::InvalidRange);
    }
    value.parse::<u64>().map_err(|_| OfferListError::InvalidRange)
}

#[derive(Default)]
struct IndexBudget {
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
    *total = total
        .checked_add(amount)
        .filter(|&next| next <= limit)
        .ok_or(OfferListError::TooManyEntries)?;
    Ok(())
}

fn checked_sum(lengths: impl IntoIterator<Item = usize>) -> Result<usize, OfferListError> {
    lengths
        .into_iter()
        .try_fold(0usize, usize::checked_add)
        .ok_or(OfferListError::TooManyEntries)
}

fn reserve<T>(values: &mut Vec<T>, count: usize) -> Result<(), OfferListError> {
    values.try_reserve(count).map_err(|_| OfferListError::TooManyEntries)
}

fn copy_text(value: &str) -> Result<String, OfferListError> {
    let mut result = String::new();
    result.try_reserve_exact(value.len()).map_err(|_| OfferListError::TooManyEntries)?;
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

fn shared_items<T>(
    slot: &mut Option<Arc<Vec<T>>>,
    build: impl FnOnce() -> Result<Vec<T>, OfferListError>,
) -> Result<Arc<Vec<T>>, OfferListError> {
    if let Some(value) = slot {
        return Ok(Arc::clone(value));
    }
    let value = Arc::new(build()?);
    *slot = Some(Arc::clone(&value));
    Ok(value)
}

fn validate_collection_size(length: usize, maximum: usize) -> Result<(), OfferListError> {
    (length <= maximum)
        .then_some(())
        .ok_or(OfferListError::TooManyEntries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn offer(
        early: (&str, &str),
        late: (&str, &str),
        late_date: &str,
        late_amount: &str,
    ) -> Result<Vec<u8>, serde_json::Error> {
        let term = |code: &str, date: &str, (begin, end): (&str, &str), amount: &str| {
            let key = format!("S.{code}.hourly");
            json!({
                "sku": "S", "offerTermCode": code, "effectiveDate": date,
                "termAttributes": {"operation": ""},
                "priceDimensions": {
                    (key.clone()): {
                        "rateCode": key, "description": "Hourly", "unit": "Hrs",
                        "beginRange": begin, "endRange": end, "appliesTo": ["S"],
                        "pricePerUnit": {"USD": amount}
                    }
                }
            })
        };
        serde_json::to_vec(&json!({
            "formatVersion": "v1.0", "publicationDate": "2026-02-01T00:00:00Z",
            "products": {"S": {"sku": "S", "attributes": {"regionCode": "us-east-1"}}},
            "terms": {"OnDemand": {"S": {
                "S.a": term("a", "2026-01-01", early, "0.096"),
                "S.b": term("b", late_date, late, late_amount)
            }}}
        }))
    }

    #[test]
    fn numeric_aliases_are_duplicates_in_both_regions() -> Result<(), Box<dyn std::error::Error>> {
        for (end, end_alias, amount) in [("10", "010", "0.096"), ("Inf", "Inf", "0.104")] {
            let source = offer(("0", end), ("00", end_alias), "2026-01-01", amount)?;
            for region in ["us-east-1", "us-east-2"] {
                assert_eq!(
                    ingest_offer_file(Partition::Aws, Region::parse(region)?, &source),
                    Err(OfferListError::DuplicateRate),
                );
            }
        }
        Ok(())
    }

    #[test]
    fn numeric_aliases_share_cutover_and_keep_source_text() -> Result<(), Box<dyn std::error::Error>> {
        let source = offer(("0", "Inf"), ("00", "Inf"), "2026-02-01", "0.104")?;
        let index = ingest_offer_file(Partition::Aws, Region::parse("us-east-1")?, &source)?;
        let product = index.sku("S", &[("regionCode", "us-east-1")]).ok_or("missing SKU")?;
        let start = PriceDate::parse("2026-01-01")?;
        let before = PriceDate::parse("2026-01-31")?;
        let cutover = PriceDate::parse("2026-02-01")?;
        let retained = |rate: &IndexedRate| {
            let interval = rate.effective_interval();
            (interval.starts_on(), interval.ends_before(), rate.amount())
        };
        assert!(product.rates_at(before).map(retained).eq([(
            start,
            Some(cutover),
            Money::new(960_000_000, Currency::USD),
        )]));
        assert!(product.rates_at(cutover).map(retained).eq([(
            cutover,
            None,
            Money::new(1_040_000_000, Currency::USD),
        )]));
        assert!(product
            .rates()
            .iter()
            .map(|rate| (rate.begin_range(), rate.end_range()))
            .eq([("0", "Inf"), ("00", "Inf")]));
        let other_region = Region::parse("us-east-2")?;
        let miss = ingest_offer_file(Partition::Aws, other_region.clone(), &source)?;
        assert_eq!(miss.rate_count(), 0);
        assert!(miss.sku("S", &[("regionCode", "us-east-1")]).is_none());
        let corrupt = offer(("0", "Inf"), ("00", "Inf"), "2026-02-01", "not-a-decimal")?;
        assert_eq!(
            ingest_offer_file(Partition::Aws, other_region, &corrupt),
            Err(OfferListError::InvalidPrice(PriceError::InvalidDecimal)),
        );
        Ok(())
    }

    #[test]
    fn activation_keeps_the_previous_index_on_rejection() -> Result<(), Box<dyn std::error::Error>> {
        let region = Region::parse("us-east-1")?;
        let source = offer(("0", "Inf"), ("00", "Inf"), "2026-02-01", "0.104")?;
        let prior = ingest_offer_file(Partition::Aws, region.clone(), &source)?;
        let mut active = None;
        activate_offer_file(&mut active, Partition::Aws, region.clone(), &source)?;
        assert_eq!(active.as_ref(), Some(&prior));

        for (date, amount, expected) in [
            (
                "2026-02-01",
                "not-a-decimal",
                OfferListError::InvalidPrice(PriceError::InvalidDecimal),
            ),
            ("2026-01-01", "0.201", OfferListError::DuplicateRate),
        ] {
            let rejected = offer(("000", "Inf"), ("00", "Inf"), date, amount)?;
            assert_eq!(
                activate_offer_file(&mut active, Partition::Aws, region.clone(), &rejected),
                Err(expected),
            );
            assert_eq!(active.as_ref(), Some(&prior));
        }

        let fresh = offer(("0", "Inf"), ("00", "Inf"), "2026-02-01", "0.403")?;
        activate_offer_file(&mut active, Partition::Aws, region, &fresh)?;
        let offer = active
            .as_ref()
            .and_then(|index| index.sku("S", &[("regionCode", "us-east-1")]))
            .ok_or("missing active SKU")?;
        assert!(offer
            .rates_at(PriceDate::parse("2026-02-01")?)
            .map(IndexedRate::amount)
            .eq([Money::new(4_030_000_000, Currency::USD)]));
        Ok(())
    }

    #[test]
    fn numeric_aliases_cannot_form_an_empty_tier() -> Result<(), Box<dyn std::error::Error>> {
        let source = offer(("0", "00"), ("0", "Inf"), "2026-02-01", "0.104")?;
        assert_eq!(
            ingest_offer_file(Partition::Aws, Region::parse("us-east-1")?, &source),
            Err(OfferListError::InvalidRange),
        );
        Ok(())
    }

    #[test]
    fn exact_tiers_allow_touching_bounds_but_reject_overlap() -> Result<(), Box<dyn std::error::Error>> {
        let region = Region::parse("us-east-1")?;
        let max = "18446744073709551615";
        let below_max = "18446744073709551614";
        let touching = offer((below_max, max), (max, "Inf"), "2026-01-01", "0.104")?;
        let index = ingest_offer_file(Partition::Aws, region, &touching)?;
        let product = index.sku("S", &[("regionCode", "us-east-1")]).ok_or("missing SKU")?;
        assert!(product.rates_at(PriceDate::parse("2026-01-01")?)
            .map(IndexedRate::begin_range)
            .eq([below_max, max]));
        for date in ["2026-01-01", "2026-02-01"] {
            let overlap = offer((below_max, max), (below_max, "Inf"), date, "0.104")?;
            for region in ["us-east-1", "us-east-2"] {
                assert_eq!(
                    ingest_offer_file(Partition::Aws, Region::parse(region)?, &overlap),
                    Err(OfferListError::InvalidRange),
                );
            }
        }
        Ok(())
    }
}
