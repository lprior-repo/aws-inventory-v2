//! ws305 intake — S3 lifecycle waste adapter from observations to savings.
//!
//! Mirrors the shared backup intake's contract with ws305's own rule
//! identities, two checks, and one subject-key encoding. Observations enter
//! through the canonical ledger [`FindingLog::record_observation`] keyed on a
//! canonical [`ResourceKey`] subject and evidence source; one section per
//! check is built with [`ViewBuilder`] (add on first publish, replace
//! afterwards). Savings input is constructed only from the CURRENT published
//! section finding; the generic CSV matcher also searches history, so it is
//! never relied on for currentness. Only typed, complete evidence provenance
//! and source-bound pricing provenance can enter as Fresh and Eligible. Any
//! rejected replacement tombstones the previous section Unavailable, preventing
//! a stale price from remaining current. Each finding log is scoped to one
//! account and region, so ledger subjects use the canonical resource ID.

use inventory_core::inventory::{AccountId, InventoryError, Kind, Region, ResourceId, ResourceKey};
use sha2::{Digest, Sha256};

use super::{
    BucketEvidence, CheckId, Classification,
    amount::{PricedAmountError, exact_classification, priced_amount_micros_from_classification},
    monthly_usage_numerator,
};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, DedupOutcome, Eligibility, EvidenceContext, EvidenceReference,
    FactError, Finding, FindingLog, ObservationInput, ReasonCode, ResourceScope, stable_digest,
};
use crate::evidence::view::{
    FindingResourceBinding, FindingView, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder, ViewError,
};
use crate::prices::p01::Currency;
use crate::prices::p02::{PriceIndex, PriceInstant};
use crate::prices::rate::{RateQuery, resolve_rate};
use crate::report::csv::savings::{BillingPeriod, SavingsRecommendationInput};

/// Domain-specific bucket identity bytes used when binding evidence and price
/// provenance. Ledger finding identity uses the shared scoped resource key.
pub fn bucket_subject_key(resource: &ResourceKey) -> Vec<u8> {
    let mut key = Vec::new();
    for part in [
        resource.account.as_str(),
        resource.region.as_str(),
        resource.kind.as_str(),
        resource.id.as_str(),
    ] {
        key.extend_from_slice(part.as_bytes());
        key.push(0);
    }
    key
}

/// Stable rule identities — one per S3 lifecycle waste check.
pub const TRANSITION_RULE_ID: &[u8] = b"ws305.small_object_transition_overhead";
pub const REPLICATION_RULE_ID: &[u8] = b"ws305.unused_replication_destination";
pub const RULE_VERSION: &[u8] = b"1";
pub const TRANSITION_EVIDENCE_SOURCE: &[u8] = b"s3:GetLifecycleConfiguration+s3:GetBucketInventory";
pub const REPLICATION_EVIDENCE_SOURCE: &[u8] =
    b"s3:GetBucketReplication+s3:GetBucketMetrics+complete destination dependency inventory";
pub const PRICE_EVIDENCE_SOURCE: &[u8] = b"aws:pricing:GetProducts";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceEvidenceSource {
    AwsPriceList,
}

impl PriceEvidenceSource {
    const fn as_bytes(self) -> &'static [u8] {
        match self {
            Self::AwsPriceList => PRICE_EVIDENCE_SOURCE,
        }
    }
}

/// Source identity for an S3 evidence record, restricted to the actual AWS
/// APIs declared by the selected policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BucketEvidenceSource {
    LifecycleAndInventory,
    ReplicationMetricsAndDependencies,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BucketEvidenceCoverage {
    Complete,
    Incomplete,
}

impl BucketEvidenceSource {
    fn as_bytes(self) -> &'static [u8] {
        match self {
            Self::LifecycleAndInventory => TRANSITION_EVIDENCE_SOURCE,
            Self::ReplicationMetricsAndDependencies => REPLICATION_EVIDENCE_SOURCE,
        }
    }

    fn check(self) -> CheckId {
        match self {
            Self::LifecycleAndInventory => CheckId::SmallObjectTransitionOverhead,
            Self::ReplicationMetricsAndDependencies => CheckId::UnusedReplicationDestination,
        }
    }

    fn for_check(check: CheckId) -> Self {
        match check {
            CheckId::SmallObjectTransitionOverhead => Self::LifecycleAndInventory,
            CheckId::UnusedReplicationDestination => Self::ReplicationMetricsAndDependencies,
        }
    }

    fn matches(self, source: &[u8]) -> bool {
        match self {
            Self::LifecycleAndInventory => source == TRANSITION_EVIDENCE_SOURCE,
            Self::ReplicationMetricsAndDependencies => source == REPLICATION_EVIDENCE_SOURCE,
        }
    }
}

/// Dated record provided by offline S3 source ingestion. Measurement values,
/// source window and reported dependency-scope counts are bound together
/// before a separately resolved pricing receipt can be joined. The caller
/// supplies the source record ID from the captured artifact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BucketEvidenceRecord<'a> {
    source: BucketEvidenceSource,
    resource: &'a ResourceKey,
    period: u64,
    observed_at_ms: u64,
    evidence: BucketEvidence,
    measurement: TransitionMeasurement,
    expected_scopes: u32,
    observed_scopes: u32,
    source_record_sha256: [u8; 32],
    source_reference: EvidenceReference,
}

impl<'a> BucketEvidenceRecord<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        source: BucketEvidenceSource,
        resource: &'a ResourceKey,
        period: u64,
        observed_at_ms: u64,
        evidence: BucketEvidence,
        measurement: TransitionMeasurement,
        expected_scopes: u32,
        observed_scopes: u32,
        source_record_id: &[u8],
    ) -> Result<Self, BucketIntakeError> {
        if period == 0 || observed_at_ms == 0 || i64::try_from(observed_at_ms).is_err() {
            return Err(BucketIntakeError::InvalidObservationWindow);
        }
        if resource.kind.as_str() != "AWS::S3::Bucket"
            || resource.id.as_str().is_empty()
            || expected_scopes == 0
            || observed_scopes > expected_scopes
            || source_record_id.is_empty()
            || !evidence_matches_check(source.check(), evidence)
            || !measurement_matches_source(source, measurement)
        {
            return Err(BucketIntakeError::IncompleteEvidenceScope);
        }
        let source_reference =
            EvidenceReference::from_bytes(Sha256::digest(source_record_id).into());
        let mut hasher = Sha256::new();
        hasher.update(b"ws305.captured-measurement.v1\0");
        hasher.update(source.as_bytes());
        hasher.update(bucket_subject_key(resource));
        hasher.update(period.to_le_bytes());
        hasher.update(observed_at_ms.to_le_bytes());
        hasher.update(expected_scopes.to_le_bytes());
        hasher.update(observed_scopes.to_le_bytes());
        hash_evidence(&mut hasher, evidence);
        hash_measurement(&mut hasher, measurement);
        hasher.update(source_record_id);
        let source_record_sha256: [u8; 32] = hasher.finalize().into();
        Ok(Self {
            source,
            resource,
            period,
            observed_at_ms,
            evidence,
            measurement,
            expected_scopes,
            observed_scopes,
            source_record_sha256,
            source_reference,
        })
    }

    pub fn provenance(
        self,
        rate: &RateProvenance<'a>,
    ) -> Result<BucketEvidenceProvenance<'a>, BucketIntakeError> {
        if rate.resource != self.resource
            || rate.check != self.source.check()
            || rate.source != PriceEvidenceSource::AwsPriceList
            || rate.period != self.period
            || rate.observed_at_ms != self.observed_at_ms
            || rate.evidence != self.evidence
            || rate.record_sha256 != self.source_record_sha256
            || rate.measurement != self.measurement
            || rate.query_region.as_str() != self.resource.region.as_str()
            || !price_instant_matches_epoch(self.observed_at_ms, rate.query_at)
            || self.expected_scopes == 0
            || self.observed_scopes > self.expected_scopes
        {
            return Err(BucketIntakeError::ProvenanceBindingMismatch);
        }
        let mut hasher = Sha256::new();
        hasher.update(b"ws305.captured-source-record.v1\0");
        hasher.update(self.source.as_bytes());
        hasher.update(bucket_subject_key(self.resource));
        hasher.update(self.period.to_le_bytes());
        hasher.update(self.observed_at_ms.to_le_bytes());
        hasher.update(self.expected_scopes.to_le_bytes());
        hasher.update(self.observed_scopes.to_le_bytes());
        hasher.update(self.source_reference.as_bytes());
        hasher.update(self.source_record_sha256);
        hash_evidence(&mut hasher, self.evidence);
        hash_measurement(&mut hasher, self.measurement);
        hasher.update(rate.quote_digest);
        hasher.update(rate.monthly_cents.to_le_bytes());
        let digest: [u8; 32] = hasher.finalize().into();
        let reference = EvidenceReference::from_bytes(digest);
        Ok(BucketEvidenceProvenance {
            source: self.source,
            resource: self.resource,
            period: self.period,
            observed_at_ms: self.observed_at_ms,
            evidence: self.evidence,
            price_quote_digest: rate.quote_digest,
            coverage: if self.observed_scopes == self.expected_scopes {
                BucketEvidenceCoverage::Complete
            } else {
                BucketEvidenceCoverage::Incomplete
            },
            evidence_digest: evidence_digest(
                self.source.check(),
                self.evidence,
                self.resource,
                self.period,
                self.observed_at_ms,
            ),
            source_reference: self.source_reference,
            reference,
        })
    }
}

/// Validated binding from an offline S3 record to the same resource, check,
/// time window and separately resolved Price List quote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BucketEvidenceProvenance<'a> {
    source: BucketEvidenceSource,
    resource: &'a ResourceKey,
    period: u64,
    observed_at_ms: u64,
    evidence: BucketEvidence,
    price_quote_digest: [u8; 32],
    coverage: BucketEvidenceCoverage,
    evidence_digest: [u8; 32],
    source_reference: EvidenceReference,
    reference: EvidenceReference,
}

/// A price quote contains the components required by one check. In
/// particular, a storage GB-Mo rate is not a transition-overhead quote.
#[derive(Clone, Copy, Debug)]
#[allow(clippy::large_enum_variant)] // quotes are short-lived stack values; boxing would allocate per lookup
pub enum BucketPriceQuote<'a> {
    DestinationStorage(RateQuery<'a>),
    Transition(TransitionPriceQuote<'a>),
}

impl<'a> From<RateQuery<'a>> for BucketPriceQuote<'a> {
    fn from(query: RateQuery<'a>) -> Self {
        Self::DestinationStorage(query)
    }
}

/// Measured usage for the same captured transition observation. `None` means
/// that the source artifact did not prove the quantity; it is never zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TransitionMeasurement {
    /// Request and retrieval totals measured over this many days. Monthly
    /// normalization uses a documented 30-day billing-month convention.
    pub observation_days: Option<u32>,
    pub request_count: Option<u64>,
    pub retrieval_gib: Option<i128>,
}

/// Independent Price List queries needed to price a transition. Measured
/// usage comes only from the original [`BucketEvidenceRecord`]; optional
/// queries make incomplete captured quotes representable at the trust boundary.
#[derive(Clone, Copy, Debug)]
pub struct TransitionPriceQuote<'a> {
    pub source_storage: Option<RateQuery<'a>>,
    pub destination_storage: Option<RateQuery<'a>>,
    pub transition_requests: Option<RateQuery<'a>>,
    pub retrieval: Option<RateQuery<'a>>,
}

/// AWS Price List quote binding all resolved components to the originating
/// captured record, including its bucket, period, observation, evidence and
/// measured usage. The exact monthly amount, rather than a caller-supplied
/// RateTable, is authoritative for publication.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RateProvenance<'a> {
    source: PriceEvidenceSource,
    check: CheckId,
    resource: &'a ResourceKey,
    period: u64,
    observed_at_ms: u64,
    query_region: Region,
    query_at: PriceInstant,
    quote_digest: [u8; 32],
    evidence: BucketEvidence,
    record_sha256: [u8; 32],
    measurement: TransitionMeasurement,
    evidence_digest: [u8; 32],
    monthly_cents: i128,
    source_reference: EvidenceReference,
    source_sha256: [u8; 32],
}

impl<'a> RateProvenance<'a> {
    /// Resolve every required component through the indexed pricing API.
    /// No caller-supplied amount, rate, or digest is accepted.
    pub fn resolve<'q, Q>(
        index: &PriceIndex,
        check: CheckId,
        record: &BucketEvidenceRecord<'a>,
        quote: Q,
    ) -> Result<Self, BucketIntakeError>
    where
        Q: Into<BucketPriceQuote<'q>>,
    {
        let resource = record.resource;
        let period = record.period;
        let observed_at_ms = record.observed_at_ms;
        let evidence = record.evidence;
        let measurement = record.measurement;
        if record.source.check() != check
            || period == 0
            || observed_at_ms == 0
            || i64::try_from(observed_at_ms).is_err()
            || resource.kind.as_str() != "AWS::S3::Bucket"
            || index.partition() != inventory_fleet_core::Partition::Aws
            || index.source_sha256().iter().all(|byte| *byte == 0)
            || !evidence_matches_check(check, evidence)
            || !evidence_quantities_valid(evidence)
            || !measurement_matches_source(record.source, measurement)
        {
            return Err(BucketIntakeError::InvalidPriceQuote);
        }
        let query_at = price_instant_from_unix_millis(observed_at_ms)
            .ok_or(BucketIntakeError::InvalidPriceQuote)?;
        let mut hasher = Sha256::new();
        hasher.update(b"ws305.component-price-quote.v1\0");
        hasher.update(check.as_str().as_bytes());
        hasher.update(bucket_subject_key(resource));
        hasher.update(period.to_le_bytes());
        hasher.update(observed_at_ms.to_le_bytes());
        hasher.update(record.source_reference.as_bytes());
        hasher.update(record.source_record_sha256);
        hash_evidence(&mut hasher, evidence);
        hash_measurement(&mut hasher, measurement);
        hasher.update(index.source_sha256());
        let monthly_cents = match (check, quote.into()) {
            (
                CheckId::UnusedReplicationDestination,
                BucketPriceQuote::DestinationStorage(query),
            ) => {
                let rate = resolve_component(
                    index,
                    query,
                    resource,
                    observed_at_ms,
                    ComponentKind::Storage,
                    b"destination-storage\0",
                    &mut hasher,
                )?;
                let gib = evidence
                    .destination_gib
                    .as_option()
                    .ok_or(BucketIntakeError::IncompletePriceComponents)?;
                storage_charge(rate.scaled_units, gib)?.round()?
            }
            (CheckId::SmallObjectTransitionOverhead, BucketPriceQuote::Transition(quote)) => {
                transition_monthly_cents(
                    index,
                    resource,
                    observed_at_ms,
                    evidence,
                    measurement,
                    quote,
                    &mut hasher,
                )?
            }
            (CheckId::SmallObjectTransitionOverhead, BucketPriceQuote::DestinationStorage(_)) => {
                return Err(BucketIntakeError::IncompletePriceComponents);
            }
            (CheckId::UnusedReplicationDestination, BucketPriceQuote::Transition(_)) => {
                return Err(BucketIntakeError::PriceComponentMismatch);
            }
        };
        hasher.update(monthly_cents.to_le_bytes());
        Ok(Self {
            source: PriceEvidenceSource::AwsPriceList,
            check,
            resource,
            period,
            observed_at_ms,
            query_region: resource.region.clone(),
            query_at,
            quote_digest: hasher.finalize().into(),
            evidence,
            record_sha256: record.source_record_sha256,
            measurement,
            evidence_digest: evidence_digest(check, evidence, resource, period, observed_at_ms),
            monthly_cents,
            source_reference: EvidenceReference::from_bytes(*index.source_sha256()),
            source_sha256: *index.source_sha256(),
        })
    }

    pub const fn monthly_cents(&self) -> i128 {
        self.monthly_cents
    }

    pub const fn source_sha256(&self) -> &[u8; 32] {
        &self.source_sha256
    }
}

fn hash_field(hasher: &mut Sha256, value: &[u8]) {
    hasher.update(value.len().to_le_bytes());
    hasher.update(value);
}

fn hash_query(hasher: &mut Sha256, query: RateQuery<'_>) {
    hash_field(hasher, query.region.as_str().as_bytes());
    hash_field(hasher, query.sku.as_bytes());
    hasher.update(query.dimensions.len().to_le_bytes());
    for (key, value) in query.dimensions {
        hash_field(hasher, key.as_bytes());
        hash_field(hasher, value.as_bytes());
    }
    hash_field(hasher, query.term_type.as_bytes());
    hash_field(hasher, query.dimension_code.as_bytes());
    hasher.update(query.currency.code());
    hasher.update(query.tier.to_le_bytes());
    hasher.update(query.at.date().year().to_le_bytes());
    hasher.update(query.at.date().month().to_le_bytes());
    hasher.update(query.at.date().day().to_le_bytes());
    hasher.update(query.at.second_of_day().to_le_bytes());
}

fn has_dimension(query: &RateQuery<'_>, key: &str, value: &str) -> bool {
    query
        .dimensions
        .iter()
        .any(|(candidate, candidate_value)| *candidate == key && *candidate_value == value)
}

fn dimension_value<'a>(query: &RateQuery<'a>, key: &str) -> Option<&'a str> {
    query.dimensions.iter().find_map(|(candidate, value)| {
        if *candidate == key {
            Some(*value)
        } else {
            None
        }
    })
}

fn storage_class_rank(value: &str) -> Option<u8> {
    match value {
        "Standard" => Some(0),
        "Intelligent-Tiering" => Some(1),
        "Standard-IA" => Some(2),
        "OneZone-IA" | "One Zone-IA" => Some(3),
        "Glacier Instant Retrieval" => Some(4),
        "Glacier Flexible Retrieval" | "Glacier" => Some(5),
        "Glacier Deep Archive" => Some(6),
        _ => None,
    }
}

#[derive(Clone, Copy)]
struct TransitionComponentNames {
    request_operation: &'static str,
    request_usage: &'static str,
    retrieval_operation: &'static str,
    retrieval_usage: &'static str,
}

fn transition_component_names(destination_class: &str) -> Option<TransitionComponentNames> {
    match destination_class {
        "Standard-IA" => Some(TransitionComponentNames {
            request_operation: "S3-SIATransition",
            request_usage: "Requests-Tier4",
            retrieval_operation: "",
            retrieval_usage: "Retrieval-SIA",
        }),
        "OneZone-IA" | "One Zone-IA" => Some(TransitionComponentNames {
            request_operation: "S3-ZIATransition",
            request_usage: "Requests-Tier4",
            retrieval_operation: "",
            retrieval_usage: "Retrieval-ZIA",
        }),
        "Glacier Instant Retrieval" => Some(TransitionComponentNames {
            request_operation: "S3-GIRTransition",
            request_usage: "Requests-Tier4",
            retrieval_operation: "",
            retrieval_usage: "Retrieval-GIR",
        }),
        "Glacier Flexible Retrieval" | "Glacier" => Some(TransitionComponentNames {
            request_operation: "S3-GlacierTransition",
            request_usage: "Requests-Tier3",
            retrieval_operation: "RestoreObject",
            retrieval_usage: "Standard-Retrieval-Bytes",
        }),
        "Glacier Deep Archive" => Some(TransitionComponentNames {
            request_operation: "S3-GDATransition",
            request_usage: "Requests-Tier3",
            retrieval_operation: "DeepArchiveRestoreObject",
            retrieval_usage: "Standard-Retrieval-Bytes",
        }),
        // Intelligent-Tiering archive access versus deep archive access is not
        // captured by destination_storage, so no single retrieval SKU is exact.
        _ => None,
    }
}

fn usage_type_matches(value: &str, expected: &str) -> bool {
    if value == expected {
        return true;
    }
    let Some(prefix) = value
        .strip_suffix(expected)
        .and_then(|value| value.strip_suffix('-'))
    else {
        return false;
    };
    !prefix.is_empty()
        && prefix
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'-')
}

fn component_matches(query: &RateQuery<'_>, operation: &str, usage: &str) -> bool {
    dimension_value(query, "operation") == Some(operation)
        && dimension_value(query, "usagetype").is_some_and(|value| usage_type_matches(value, usage))
}

fn measurement_matches_source(
    source: BucketEvidenceSource,
    measurement: TransitionMeasurement,
) -> bool {
    match source {
        BucketEvidenceSource::LifecycleAndInventory => {
            measurement.observation_days.is_some_and(|days| days > 0)
                && measurement.request_count.is_some()
                && measurement.retrieval_gib.is_some_and(|gib| gib >= 0)
        }
        BucketEvidenceSource::ReplicationMetricsAndDependencies => {
            measurement == TransitionMeasurement::default()
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ComponentKind {
    Storage,
    Requests,
    Retrieval,
}

#[derive(Clone, Copy)]
struct ResolvedComponent {
    scaled_units: i128,
}

fn resolve_component(
    index: &PriceIndex,
    query: RateQuery<'_>,
    resource: &ResourceKey,
    observed_at_ms: u64,
    kind: ComponentKind,
    role: &[u8],
    hasher: &mut Sha256,
) -> Result<ResolvedComponent, BucketIntakeError> {
    if query.region.as_str() != resource.region.as_str()
        || query.currency != Currency::USD
        || query.tier != 0
        || query.term_type != "OnDemand"
        || query.sku.is_empty()
        || query.dimension_code.is_empty()
        || !price_instant_matches_epoch(observed_at_ms, query.at)
        || index.source_date() > query.at.date()
        || !has_dimension(&query, "regionCode", query.region.as_str())
        || !has_dimension(&query, "servicecode", "AmazonS3")
    {
        return Err(BucketIntakeError::InvalidPriceQuote);
    }
    let resolved = resolve_rate(index, query).map_err(|_| BucketIntakeError::InvalidPriceQuote)?;
    let rate = resolved.rate();
    let role_matches = match kind {
        ComponentKind::Storage => {
            resolved.offer().product_family() == Some("Storage")
                && dimension_value(&query, "storageClass")
                    .and_then(storage_class_rank)
                    .is_some()
        }
        ComponentKind::Requests => resolved.offer().product_family() == Some("API Request"),
        ComponentKind::Retrieval => resolved.offer().product_family() == Some("Data Transfer"),
    };
    // Structured AWS units are authoritative. `Requests` pricePerUnit is
    // already normalized to one request; descriptions never define a batch.
    match (kind, rate.unit()) {
        (ComponentKind::Storage, "GB-Mo")
        | (ComponentKind::Requests, "Requests")
        | (ComponentKind::Retrieval, "GB") => {}
        _ => return Err(BucketIntakeError::InvalidPriceQuote),
    }
    if rate.amount().currency() != Currency::USD
        || rate.amount().scaled_units() < 0
        || rate.end_range() != "Inf"
        || rate.begin_range().bytes().any(|byte| byte != b'0')
        || !role_matches
    {
        return Err(BucketIntakeError::InvalidPriceQuote);
    }
    hasher.update(role);
    hash_query(hasher, query);
    hash_field(hasher, resolved.offer().sku().as_bytes());
    hasher.update(resolved.offer().dimensions().len().to_le_bytes());
    for (key, value) in resolved.offer().dimensions() {
        hash_field(hasher, key.as_bytes());
        hash_field(hasher, value.as_bytes());
    }
    hash_field(hasher, rate.dimension_code().as_bytes());
    hash_field(hasher, rate.unit().as_bytes());
    hasher.update(rate.amount().scaled_units().to_le_bytes());
    Ok(ResolvedComponent {
        scaled_units: rate.amount().scaled_units(),
    })
}

fn transition_monthly_cents(
    index: &PriceIndex,
    resource: &ResourceKey,
    observed_at_ms: u64,
    evidence: BucketEvidence,
    measurement: TransitionMeasurement,
    quote: TransitionPriceQuote<'_>,
    hasher: &mut Sha256,
) -> Result<i128, BucketIntakeError> {
    let source_query = quote
        .source_storage
        .ok_or(BucketIntakeError::IncompletePriceComponents)?;
    let destination_query = quote
        .destination_storage
        .ok_or(BucketIntakeError::IncompletePriceComponents)?;
    let request_query = quote
        .transition_requests
        .ok_or(BucketIntakeError::IncompletePriceComponents)?;
    let retrieval_query = quote
        .retrieval
        .ok_or(BucketIntakeError::IncompletePriceComponents)?;
    let request_count = measurement
        .request_count
        .ok_or(BucketIntakeError::IncompletePriceComponents)?;
    let retrieval_gib = measurement
        .retrieval_gib
        .filter(|gib| *gib >= 0)
        .ok_or(BucketIntakeError::IncompletePriceComponents)?;
    let small_object_gib = evidence
        .small_object_gib
        .as_option()
        .ok_or(BucketIntakeError::IncompletePriceComponents)?;
    let source_class = dimension_value(&source_query, "storageClass")
        .and_then(storage_class_rank)
        .ok_or(BucketIntakeError::PriceComponentMismatch)?;
    let destination_name = dimension_value(&destination_query, "storageClass")
        .ok_or(BucketIntakeError::PriceComponentMismatch)?;
    let destination_class =
        storage_class_rank(destination_name).ok_or(BucketIntakeError::PriceComponentMismatch)?;
    let component_names = transition_component_names(destination_name)
        .ok_or(BucketIntakeError::PriceComponentMismatch)?;
    if destination_class <= source_class
        || !component_matches(
            &request_query,
            component_names.request_operation,
            component_names.request_usage,
        )
        || !component_matches(
            &retrieval_query,
            component_names.retrieval_operation,
            component_names.retrieval_usage,
        )
    {
        return Err(BucketIntakeError::PriceComponentMismatch);
    }
    let source_rate = resolve_component(
        index,
        source_query,
        resource,
        observed_at_ms,
        ComponentKind::Storage,
        b"transition-source-storage\0",
        hasher,
    )?;
    let destination_rate = resolve_component(
        index,
        destination_query,
        resource,
        observed_at_ms,
        ComponentKind::Storage,
        b"transition-destination-storage\0",
        hasher,
    )?;
    if destination_rate.scaled_units >= source_rate.scaled_units {
        return Err(BucketIntakeError::PriceComponentMismatch);
    }
    let request_rate = resolve_component(
        index,
        request_query,
        resource,
        observed_at_ms,
        ComponentKind::Requests,
        b"transition-requests\0",
        hasher,
    )?;
    let retrieval_rate = resolve_component(
        index,
        retrieval_query,
        resource,
        observed_at_ms,
        ComponentKind::Retrieval,
        b"transition-retrieval\0",
        hasher,
    )?;
    hasher.update(request_count.to_le_bytes());
    hasher.update(retrieval_gib.to_le_bytes());
    let storage_difference = source_rate
        .scaled_units
        .checked_sub(destination_rate.scaled_units)
        .ok_or(BucketIntakeError::InvalidPriceQuote)?;
    let storage_savings = storage_charge(storage_difference, small_object_gib)?;
    let request_charge = request_charge(request_rate.scaled_units, request_count)?;
    let retrieval_charge = storage_charge(retrieval_rate.scaled_units, retrieval_gib)?;
    let observation_days = i128::from(
        measurement
            .observation_days
            .filter(|days| *days > 0)
            .ok_or(BucketIntakeError::IncompletePriceComponents)?,
    );
    let observed_usage_charge = request_charge.checked_add(retrieval_charge)?;
    let monthly_numerator = monthly_usage_numerator(observed_usage_charge.numerator)
        .ok_or(BucketIntakeError::InvalidPriceQuote)?;
    let monthly_usage_charge =
        ChargeFraction::new(monthly_numerator, observed_usage_charge.denominator)?
            .checked_div(observation_days)?;
    monthly_usage_charge.checked_sub(storage_savings)?.round()
}

#[derive(Clone, Copy)]
struct ChargeFraction {
    numerator: i128,
    denominator: i128,
}

impl ChargeFraction {
    fn new(numerator: i128, denominator: i128) -> Result<Self, BucketIntakeError> {
        if denominator <= 0 {
            return Err(BucketIntakeError::InvalidPriceQuote);
        }
        let divisor = gcd(
            numerator.unsigned_abs(),
            u128::try_from(denominator).map_err(|_| BucketIntakeError::InvalidPriceQuote)?,
        );
        let divisor = i128::try_from(divisor).map_err(|_| BucketIntakeError::InvalidPriceQuote)?;
        let numerator = numerator
            .checked_div(divisor)
            .ok_or(BucketIntakeError::InvalidPriceQuote)?;
        let denominator = denominator
            .checked_div(divisor)
            .ok_or(BucketIntakeError::InvalidPriceQuote)?;
        Ok(Self {
            numerator,
            denominator,
        })
    }

    fn checked_mul(self, value: i128) -> Result<Self, BucketIntakeError> {
        Self::new(
            self.numerator
                .checked_mul(value)
                .ok_or(BucketIntakeError::InvalidPriceQuote)?,
            self.denominator,
        )
    }

    fn checked_div(self, value: i128) -> Result<Self, BucketIntakeError> {
        if value <= 0 {
            return Err(BucketIntakeError::InvalidPriceQuote);
        }
        Self::new(
            self.numerator,
            self.denominator
                .checked_mul(value)
                .ok_or(BucketIntakeError::InvalidPriceQuote)?,
        )
    }

    fn checked_add(self, other: Self) -> Result<Self, BucketIntakeError> {
        let left = self
            .numerator
            .checked_mul(other.denominator)
            .ok_or(BucketIntakeError::InvalidPriceQuote)?;
        let right = other
            .numerator
            .checked_mul(self.denominator)
            .ok_or(BucketIntakeError::InvalidPriceQuote)?;
        Self::new(
            left.checked_add(right)
                .ok_or(BucketIntakeError::InvalidPriceQuote)?,
            self.denominator
                .checked_mul(other.denominator)
                .ok_or(BucketIntakeError::InvalidPriceQuote)?,
        )
    }

    fn checked_sub(self, other: Self) -> Result<Self, BucketIntakeError> {
        let numerator = other
            .numerator
            .checked_neg()
            .ok_or(BucketIntakeError::InvalidPriceQuote)?;
        self.checked_add(Self::new(numerator, other.denominator)?)
    }

    /// Round once, after all components are combined, half away from zero.
    fn round(self) -> Result<i128, BucketIntakeError> {
        let denominator =
            u128::try_from(self.denominator).map_err(|_| BucketIntakeError::InvalidPriceQuote)?;
        let magnitude = self.numerator.unsigned_abs();
        let quotient = magnitude
            .checked_div(denominator)
            .ok_or(BucketIntakeError::InvalidPriceQuote)?;
        let remainder = magnitude
            .checked_rem(denominator)
            .ok_or(BucketIntakeError::InvalidPriceQuote)?;
        let complement = denominator
            .checked_sub(remainder)
            .ok_or(BucketIntakeError::InvalidPriceQuote)?;
        let rounded = if remainder >= complement {
            quotient
                .checked_add(1)
                .ok_or(BucketIntakeError::InvalidPriceQuote)?
        } else {
            quotient
        };
        let rounded = i128::try_from(rounded).map_err(|_| BucketIntakeError::InvalidPriceQuote)?;
        if self.numerator < 0 {
            rounded
                .checked_neg()
                .ok_or(BucketIntakeError::InvalidPriceQuote)
        } else {
            Ok(rounded)
        }
    }
}

// `right != 0` guards every `%`, so the remainder cannot panic.
#[allow(clippy::arithmetic_side_effects)]
fn gcd(mut left: u128, mut right: u128) -> u128 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left
}

/// USD scaled by 10^10, decimal GB, and binary GiB are converted exactly;
/// the denominator includes USD-to-cents (100) and GB-to-GiB (10^9).
fn storage_charge(rate_scaled: i128, gib: i128) -> Result<ChargeFraction, BucketIntakeError> {
    ChargeFraction::new(rate_scaled, 100_000_000)?
        .checked_mul(gib)?
        .checked_mul(1_073_741_824)?
        .checked_div(1_000_000_000)
}

fn request_charge(
    rate_scaled: i128,
    request_count: u64,
) -> Result<ChargeFraction, BucketIntakeError> {
    ChargeFraction::new(rate_scaled, 100_000_000)?.checked_mul(i128::from(request_count))
}

/// Bounded observation for one S3 bucket at one period. A monthly USD micros
/// amount is present only after evidence is fully priced; `None` stays absent
/// and can never become a zero savings claim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BucketObservation<'a> {
    pub rule_id: &'a [u8],
    pub rule_version: &'a [u8],
    pub resource: &'a ResourceKey,
    pub evidence_source: &'a [u8],
    pub evidence_reference: EvidenceReference,
    pub period: u64,
    pub observed_at_ms: u64,
    pub monthly_savings_micros: Option<u64>,
}

/// Errors surfaced by the intake adapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClassifiedBucketOutcome {
    pub classification: Classification,
    pub publication: BucketIntakeOutcome,
}

#[derive(Debug, thiserror::Error)]
pub enum BucketIntakeError {
    #[error("observation rejected by finding log: {0}")]
    Fact(#[from] FactError),
    #[error("observation rule ID is not a ws305 check")]
    UnknownRule,
    #[error("priced ws305 observations require an explicit positive amount")]
    InvalidPricedAmount,
    #[error("evidence source does not match the selected check's policy source")]
    EvidenceSourceMismatch,
    #[error("observation period and time must both be non-zero")]
    InvalidObservationWindow,
    #[error("evidence reference must contain a non-zero stable identity")]
    EmptyEvidenceReference,
    #[error("evidence or pricing provenance is missing or invalid")]
    InvalidProvenance,
    #[error("no resolved USD/GiB-month Price List quote matches this bucket and period")]
    InvalidPriceQuote,
    #[error("one or more required price components or measured quantities are missing")]
    IncompletePriceComponents,
    #[error("price components do not match the selected check")]
    PriceComponentMismatch,
    #[error("evidence or pricing provenance does not bind the selected bucket and period")]
    ProvenanceBindingMismatch,
    #[error("evidence source is incomplete or does not match the selected check")]
    IncompleteEvidenceScope,
    #[error("only complete, eligible priced classifications can be published")]
    UnpricedObservation,
    #[error("section rejected by view builder: {0}")]
    View(#[from] ViewError),
}

/// Outcome of one intake turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BucketIntakeOutcome {
    /// First observation for this subject/period; section published.
    Published,
    /// Identical re-observation; the current section stays as published.
    Duplicate,
    /// Newer observation superseded the prior one; section replaced and the
    /// previous one retired to history as unavailable.
    Replaced,
}

/// Owned ws305 section records. No view is stored: `view` rebuilds one from the
/// finding log and these records, so the log is free for the next intake turn
/// while no builder borrows it.
#[derive(Debug, Default)]
pub struct BucketSections {
    sections: Vec<BucketSection>,
}

#[derive(Debug)]
struct BucketSection {
    id: String,
    resource: ResourceKey,
    evidence_source: &'static [u8],
    observed_at_ms: u64,
    state: BucketSectionState,
}

#[derive(Debug)]
enum BucketSectionState {
    /// Current finding for this subject, rule and period.
    Published { rule_id: &'static [u8], period: u64 },
    /// Retired section: unavailable with no finding, so no old claim stays current.
    Unavailable,
}

impl BucketSections {
    pub fn new() -> Self {
        Self::default()
    }

    /// Rebuild the assessment view from the finding log and these records. The
    /// returned builder borrows both, so drop it before the next intake turn.
    pub fn view<'s>(&'s self, log: &'s FindingLog) -> Result<ViewBuilder<'s>, BucketIntakeError> {
        build_view(log, self.sections.iter())
    }

    /// Validate the full view with the candidate in place, then commit it. A
    /// rejected candidate leaves every stored section untouched.
    fn store(
        &mut self,
        log: &FindingLog,
        candidate: BucketSection,
    ) -> Result<(), BucketIntakeError> {
        let slot = self
            .sections
            .iter()
            .position(|section| section.id == candidate.id);
        let next = self
            .sections
            .iter()
            .enumerate()
            .map(|(index, section)| {
                if Some(index) == slot {
                    &candidate
                } else {
                    section
                }
            })
            .chain(slot.is_none().then_some(&candidate));
        build_view(log, next)?;
        match self
            .sections
            .iter_mut()
            .find(|section| section.id == candidate.id)
        {
            Some(existing) => *existing = candidate,
            None => self.sections.push(candidate),
        }
        Ok(())
    }
}

fn build_view<'s>(
    log: &'s FindingLog,
    sections: impl Iterator<Item = &'s BucketSection>,
) -> Result<ViewBuilder<'s>, BucketIntakeError> {
    let mut builder = ViewBuilder::new();
    for section in sections {
        add_bucket_section(log, section, &mut builder)?;
    }
    Ok(builder)
}

/// Add one section to the view. A published section carries only findings for
/// its own subject, rule and period, so a sibling check's finding for the same
/// subject is never published.
fn add_bucket_section<'s>(
    log: &'s FindingLog,
    section: &'s BucketSection,
    builder: &mut ViewBuilder<'s>,
) -> Result<(), BucketIntakeError> {
    let resource = &section.resource;
    let evidence_source = section.evidence_source;
    let links = [(resource, evidence_source)];
    match section.state {
        BucketSectionState::Published { rule_id, period } => {
            let subject_key = resource.id.as_str().as_bytes();
            let findings: Vec<&Finding> = log
                .entries()
                .iter()
                .filter(|finding| {
                    finding.subject_key() == subject_key
                        && finding.rule_id() == rule_id
                        && finding.rule_version() == RULE_VERSION
                        && finding.period() == period
                })
                .collect();
            let resource_coverage = [ResourceCoverageEvidence::new(
                resource,
                Eligibility::Eligible,
                true,
                evidence_source,
            )];
            let bindings: Vec<FindingResourceBinding<'s>> = findings
                .iter()
                .map(|finding| FindingResourceBinding::new(finding, resource))
                .collect();
            let input = SectionInput {
                id: section.id.as_str(),
                status: SectionStatus::Complete,
                findings: &findings,
                eligible_resources: ResourceDenominator::Known {
                    eligible: 1,
                    observed: 1,
                },
                default_resources: ResourceDenominator::Known {
                    eligible: 0,
                    observed: 0,
                },
                resource_coverage: &resource_coverage,
                expected_scopes: ScopeDenominator::Known { expected: 0 },
                scope_outcomes: &[],
                source_links: &links,
                scope_explanations: &[],
                observed_at_ms: section.observed_at_ms,
            };
            builder.add_section_with_finding_resources(input, &bindings)?;
        }
        BucketSectionState::Unavailable => {
            let resource_coverage = [ResourceCoverageEvidence::new(
                resource,
                Eligibility::Unknown,
                false,
                evidence_source,
            )];
            let input = SectionInput {
                id: section.id.as_str(),
                status: SectionStatus::Unavailable,
                findings: &[],
                eligible_resources: ResourceDenominator::Unknown,
                default_resources: ResourceDenominator::Unknown,
                resource_coverage: &resource_coverage,
                expected_scopes: ScopeDenominator::Unknown,
                scope_outcomes: &[],
                source_links: &links,
                scope_explanations: &[],
                observed_at_ms: section.observed_at_ms,
            };
            builder.add_section_with_finding_resources(input, &[])?;
        }
    }
    Ok(())
}

/// Retire the section as unavailable so an old recommendation can never remain
/// current after a rejected or unpriced observation. A section that was never
/// published becomes an explicit unavailable section at the rejected observation's
/// time, so consumers see the insufficient evidence instead of a missing section.
fn invalidate_bucket_section(
    log: &FindingLog,
    sections: &mut BucketSections,
    resource: &ResourceKey,
    evidence_source: &'static [u8],
    rejected_observed_at_ms: u64,
    section_id: &str,
) -> Result<(), BucketIntakeError> {
    let observed_at_ms = sections
        .sections
        .iter()
        .find(|section| section.id == section_id)
        .map_or(rejected_observed_at_ms, |section| section.observed_at_ms);
    sections.store(
        log,
        BucketSection {
            id: section_id.to_owned(),
            resource: resource.clone(),
            evidence_source,
            observed_at_ms,
            state: BucketSectionState::Unavailable,
        },
    )
}

fn price_instant_from_unix_millis(value: u64) -> Option<PriceInstant> {
    let seconds = i64::try_from(value / 1_000).ok()?;
    let days = seconds.div_euclid(86_400);
    let minimum_days = days_from_civil(1, 1, 1)?;
    let maximum_days = days_from_civil(9_999, 12, 31)?;
    if days < minimum_days || days > maximum_days {
        return None;
    }
    let second = u32::try_from(seconds.rem_euclid(86_400)).ok()?;
    let shifted_days = days.checked_add(719_468)?;
    let era = shifted_days.div_euclid(146_097);
    let day_of_era = shifted_days.rem_euclid(146_097);
    let year_of_era = day_of_era
        .checked_sub(day_of_era / 1_460)?
        .checked_add(day_of_era / 36_524)?
        .checked_sub(day_of_era / 146_096)?
        / 365;
    let mut year = era.checked_mul(400)?.checked_add(year_of_era)?;
    let prior_days = year_of_era
        .checked_mul(365)?
        .checked_add(year_of_era / 4)?
        .checked_sub(year_of_era / 100)?;
    let day_of_year = day_of_era.checked_sub(prior_days)?;
    let month_part = day_of_year.checked_mul(5)?.checked_add(2)? / 153;
    let month_days = month_part.checked_mul(153)?.checked_add(2)? / 5;
    let day = day_of_year.checked_sub(month_days)?.checked_add(1)?;
    let month = if month_part < 10 {
        month_part.checked_add(3)?
    } else {
        month_part.checked_sub(9)?
    };
    if month <= 2 {
        year = year.checked_add(1)?;
    }
    let year = u16::try_from(year).ok()?;
    if year > 9_999 {
        return None;
    }
    let month = u8::try_from(month).ok()?;
    let day = u8::try_from(day).ok()?;

    let hour = u8::try_from(second / 3_600).ok()?;
    let minute = u8::try_from((second % 3_600) / 60).ok()?;
    let second = u8::try_from(second % 60).ok()?;
    let mut timestamp = [b'0'; 20];
    *timestamp.get_mut(4)? = b'-';
    *timestamp.get_mut(7)? = b'-';
    *timestamp.get_mut(10)? = b'T';
    *timestamp.get_mut(13)? = b':';
    *timestamp.get_mut(16)? = b':';
    *timestamp.get_mut(19)? = b'Z';
    *timestamp.get_mut(0)? = b'0'.checked_add(u8::try_from(year / 1_000).ok()?)?;
    *timestamp.get_mut(1)? = b'0'.checked_add(u8::try_from(year / 100 % 10).ok()?)?;
    *timestamp.get_mut(2)? = b'0'.checked_add(u8::try_from(year / 10 % 10).ok()?)?;
    *timestamp.get_mut(3)? = b'0'.checked_add(u8::try_from(year % 10).ok()?)?;
    write_two_digits(&mut timestamp, 5, month)?;
    write_two_digits(&mut timestamp, 8, day)?;
    write_two_digits(&mut timestamp, 11, hour)?;
    write_two_digits(&mut timestamp, 14, minute)?;
    write_two_digits(&mut timestamp, 17, second)?;
    PriceInstant::parse(core::str::from_utf8(&timestamp).ok()?).ok()
}

fn days_from_civil(year: i64, month: i64, day: i64) -> Option<i64> {
    let adjusted_year = year.checked_sub(i64::from(month <= 2))?;
    let era = adjusted_year.div_euclid(400);
    let year_of_era = adjusted_year.rem_euclid(400);
    let adjusted_month = if month > 2 {
        month.checked_sub(3)?
    } else {
        month.checked_add(9)?
    };
    let day_of_year = adjusted_month.checked_mul(153)?.checked_add(2)? / 5;
    let day_of_year = day_of_year.checked_add(day)?.checked_sub(1)?;
    let day_of_era = year_of_era
        .checked_mul(365)?
        .checked_add(year_of_era / 4)?
        .checked_sub(year_of_era / 100)?
        .checked_add(day_of_year)?;
    era.checked_mul(146_097)?
        .checked_add(day_of_era)?
        .checked_sub(719_468)
}

fn write_two_digits(output: &mut [u8; 20], offset: usize, value: u8) -> Option<()> {
    let end = offset.checked_add(2)?;
    let digits = output.get_mut(offset..end)?;
    *digits.first_mut()? = b'0'.checked_add(value / 10)?;
    *digits.get_mut(1)? = b'0'.checked_add(value % 10)?;
    Some(())
}

fn price_instant_matches_epoch(value: u64, instant: PriceInstant) -> bool {
    price_instant_from_unix_millis(value) == Some(instant)
}

fn evidence_digest(
    check: CheckId,
    evidence: BucketEvidence,
    resource: &ResourceKey,
    period: u64,
    observed_at_ms: u64,
) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"ws305.validated-evidence.v1\0");
    hasher.update(check.as_str().as_bytes());
    hasher.update(bucket_subject_key(resource));
    hasher.update(period.to_le_bytes());
    hasher.update(observed_at_ms.to_le_bytes());
    hash_evidence(&mut hasher, evidence);
    hasher.finalize().into()
}

fn evidence_quantities_valid(evidence: BucketEvidence) -> bool {
    !evidence
        .small_object_gib
        .as_option()
        .is_some_and(|gib| gib < 0)
        && !evidence
            .oldest_small_object_age_days
            .is_some_and(|age| age < 0)
        && !evidence
            .destination_gib
            .as_option()
            .is_some_and(|gib| gib < 0)
        && !evidence.days_unused.is_some_and(|days| days < 0)
        && !evidence
            .object_billing
            .small_object_count
            .is_some_and(|count| count < 0)
        && !evidence
            .object_billing
            .small_object_bytes
            .is_some_and(|bytes| bytes < 0)
        && !evidence
            .object_billing
            .consumer_count
            .is_some_and(|count| count < 0)
        && !evidence
            .object_billing
            .reads_90d
            .is_some_and(|reads| reads < 0)
}

fn evidence_matches_check(check: CheckId, evidence: BucketEvidence) -> bool {
    match check {
        CheckId::SmallObjectTransitionOverhead => {
            evidence.transition_rule == super::TransitionRule::Observed
                && evidence
                    .object_billing
                    .minimum_billable_size_bytes
                    .is_some()
                && !evidence
                    .object_billing
                    .minimum_billable_size_bytes
                    .is_some_and(|size| size < 0)
                && evidence.object_billing.small_object_count.is_some()
                && evidence.object_billing.small_object_bytes.is_some()
                && evidence.small_object_gib.as_option().is_some()
                && evidence.oldest_small_object_age_days.is_some()
                && evidence.replication == super::ReplicationConfig::NotConfigured
                && evidence.replication_scope.is_none()
                && evidence.destination_gib.as_option().is_none()
                && evidence.days_unused.is_none()
        }
        CheckId::UnusedReplicationDestination => {
            evidence.transition_rule == super::TransitionRule::NotObserved
                && evidence.object_billing.access_log_coverage == super::AccessLogCoverage::Complete
                && evidence.object_billing.consumer_count.is_some()
                && evidence.object_billing.reads_90d.is_some()
                && evidence.small_object_gib.as_option().is_none()
                && evidence.oldest_small_object_age_days.is_none()
                && evidence.replication == super::ReplicationConfig::Configured
                && evidence.replication_scope == Some(super::ReplicationScope::ReplicationOnly)
                && evidence.destination_gib.as_option().is_some()
                && evidence.days_unused.is_some()
        }
    }
}

fn hash_measurement(hasher: &mut Sha256, measurement: TransitionMeasurement) {
    match measurement.request_count {
        Some(value) => {
            hasher.update([1]);
            hasher.update(value.to_le_bytes());
        }
        None => hasher.update([0]),
    }
    hash_optional_amount(hasher, measurement.retrieval_gib);
    match measurement.observation_days {
        Some(days) => {
            hasher.update([1]);
            hasher.update(days.to_le_bytes());
        }
        None => hasher.update([0]),
    }
}

fn hash_optional_amount(hasher: &mut Sha256, value: Option<i128>) {
    match value {
        Some(value) => {
            hasher.update([1]);
            hasher.update(value.to_le_bytes());
        }
        None => hasher.update([0]),
    }
}

fn hash_evidence(hasher: &mut Sha256, evidence: BucketEvidence) {
    hasher.update([match evidence.transition_rule {
        super::TransitionRule::NotObserved => 0,
        super::TransitionRule::Observed => 1,
    }]);
    hash_optional_amount(hasher, evidence.small_object_gib.as_option());
    hash_optional_amount(hasher, evidence.oldest_small_object_age_days);
    hasher.update([match evidence.replication {
        super::ReplicationConfig::NotConfigured => 0,
        super::ReplicationConfig::Configured => 1,
    }]);
    hasher.update([match evidence.replication_scope {
        None => 0,
        Some(super::ReplicationScope::ReplicationOnly) => 1,
        Some(super::ReplicationScope::OtherDependencies) => 2,
    }]);
    hasher.update([
        u8::from(evidence.cleanup_protected),
        u8::from(evidence.retention_active),
    ]);
    hash_optional_amount(hasher, evidence.destination_gib.as_option());
    hash_optional_amount(hasher, evidence.days_unused);
    hash_optional_amount(hasher, evidence.object_billing.minimum_billable_size_bytes);
    hash_optional_amount(hasher, evidence.object_billing.small_object_count);
    hash_optional_amount(hasher, evidence.object_billing.small_object_bytes);
    hash_optional_amount(hasher, evidence.object_billing.consumer_count);
    hash_optional_amount(hasher, evidence.object_billing.reads_90d);
    hasher.update([match evidence.object_billing.access_log_coverage {
        super::AccessLogCoverage::Complete => 0,
        super::AccessLogCoverage::Incomplete => 1,
        super::AccessLogCoverage::Missing => 2,
    }]);
}
#[allow(clippy::too_many_arguments)]
fn bucket_evidence_reference(
    check: CheckId,
    evidence: BucketEvidence,
    price_quote_digest: [u8; 32],
    resource: &ResourceKey,
    period: u64,
    observed_at_ms: u64,
    evidence_reference: EvidenceReference,
    rate_reference: EvidenceReference,
    rate_source_sha256: &[u8; 32],
) -> EvidenceReference {
    let mut hasher = Sha256::new();
    hasher.update(b"ws305.bucket-evidence.v1\0");
    hasher.update(check.as_str().as_bytes());
    hasher.update(bucket_subject_key(resource));
    hasher.update(period.to_le_bytes());
    hasher.update(observed_at_ms.to_le_bytes());
    hasher.update(evidence_reference.as_bytes());
    hasher.update(rate_reference.as_bytes());
    hasher.update(rate_source_sha256);
    hash_evidence(&mut hasher, evidence);
    hasher.update(price_quote_digest);
    EvidenceReference::from_bytes(hasher.finalize().into())
}

fn record_bucket_observation(
    log: &mut FindingLog,
    builder: &mut BucketSections,
    observation: BucketObservation<'_>,
    section_id: &str,
) -> Result<BucketIntakeOutcome, BucketIntakeError> {
    let expected_rule = match observation.rule_id {
        TRANSITION_RULE_ID => TRANSITION_RULE_ID,
        REPLICATION_RULE_ID => REPLICATION_RULE_ID,
        _ => return Err(BucketIntakeError::UnknownRule),
    };
    if observation.rule_version != RULE_VERSION || observation.rule_id != expected_rule {
        return Err(BucketIntakeError::UnknownRule);
    }
    if observation.period == 0
        || observation.observed_at_ms == 0
        || i64::try_from(observation.observed_at_ms).is_err()
    {
        return Err(BucketIntakeError::InvalidObservationWindow);
    }
    let expected_source = match observation.rule_id {
        TRANSITION_RULE_ID => TRANSITION_EVIDENCE_SOURCE,
        REPLICATION_RULE_ID => REPLICATION_EVIDENCE_SOURCE,
        _ => return Err(BucketIntakeError::UnknownRule),
    };
    if observation.evidence_source != expected_source {
        return Err(BucketIntakeError::EvidenceSourceMismatch);
    }
    if observation
        .evidence_reference
        .as_bytes()
        .iter()
        .all(|byte| *byte == 0)
    {
        return Err(BucketIntakeError::EmptyEvidenceReference);
    }
    let Some(monthly_savings_micros) = observation.monthly_savings_micros else {
        return Err(BucketIntakeError::UnpricedObservation);
    };
    if monthly_savings_micros == 0 {
        return Err(BucketIntakeError::InvalidPricedAmount);
    }
    let subject_key = observation.resource.id.as_str().as_bytes();
    let mut account_scope = [0_u8; 16];
    account_scope[..4].copy_from_slice(b"aws/");
    account_scope[4..].copy_from_slice(observation.resource.account.as_str().as_bytes());
    let amount_basis = AmountBasis::Gross {
        usd_micros: monthly_savings_micros,
    };
    let context = EvidenceContext::known(Eligibility::Eligible, &account_scope)?;
    let input = ObservationInput {
        rule_id: observation.rule_id,
        rule_version: observation.rule_version,
        subject_key,
        evidence_source: observation.evidence_source,
        evidence_reference: observation.evidence_reference,
        period: observation.period,
        context,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: observation.observed_at_ms,
        confidence_permille: 1000,
        amount_basis,
    };
    let dedup = log.record_observation(input)?;
    let outcome = match dedup {
        DedupOutcome::Added => BucketIntakeOutcome::Published,
        DedupOutcome::Duplicate { .. } => BucketIntakeOutcome::Duplicate,
        DedupOutcome::Replaced { .. } => BucketIntakeOutcome::Replaced,
    };
    publish_section(
        log,
        builder,
        observation,
        expected_rule,
        expected_source,
        section_id,
    )?;
    Ok(outcome)
}

/// Classify offline-ingested S3 measurements, then record only the core's
/// priced component. Unpriced or invalid evidence is rejected before mutation;
/// any existing section is tombstoned unavailable so an old recommendation
/// cannot remain current. Rule ID and source are bound to the selected check.
#[allow(clippy::too_many_arguments)]
pub fn classify_and_record_bucket(
    log: &mut FindingLog,
    builder: &mut BucketSections,
    check: CheckId,
    evidence: BucketEvidence,
    evidence_provenance: Option<BucketEvidenceProvenance<'_>>,
    rate_provenance: Option<RateProvenance<'_>>,
    resource: &ResourceKey,
    period: u64,
    observed_at_ms: u64,
    section_id: &str,
) -> Result<ClassifiedBucketOutcome, BucketIntakeError> {
    let rule_id = match check {
        CheckId::SmallObjectTransitionOverhead => TRANSITION_RULE_ID,
        CheckId::UnusedReplicationDestination => REPLICATION_RULE_ID,
    };
    let expected_source = match check {
        CheckId::SmallObjectTransitionOverhead => TRANSITION_EVIDENCE_SOURCE,
        CheckId::UnusedReplicationDestination => REPLICATION_EVIDENCE_SOURCE,
    };
    if period == 0 || observed_at_ms == 0 || i64::try_from(observed_at_ms).is_err() {
        invalidate_bucket_section(
            log,
            builder,
            resource,
            expected_source,
            observed_at_ms,
            section_id,
        )?;
        return Err(BucketIntakeError::InvalidObservationWindow);
    }
    let (Some(evidence_provenance), Some(rate_provenance)) = (evidence_provenance, rate_provenance)
    else {
        invalidate_bucket_section(
            log,
            builder,
            resource,
            expected_source,
            observed_at_ms,
            section_id,
        )?;
        return Err(BucketIntakeError::InvalidProvenance);
    };
    if !evidence_provenance.source.matches(expected_source)
        || rate_provenance.source.as_bytes() != PRICE_EVIDENCE_SOURCE
    {
        invalidate_bucket_section(
            log,
            builder,
            resource,
            expected_source,
            observed_at_ms,
            section_id,
        )?;
        return Err(BucketIntakeError::EvidenceSourceMismatch);
    }
    if evidence_provenance.resource != resource
        || rate_provenance.resource != resource
        || evidence_provenance.period != period
        || rate_provenance.period != period
        || evidence_provenance.observed_at_ms != observed_at_ms
        || rate_provenance.observed_at_ms != observed_at_ms
        || rate_provenance.check != check
        || rate_provenance.query_region.as_str() != resource.region.as_str()
        || !price_instant_matches_epoch(observed_at_ms, rate_provenance.query_at)
        || evidence_provenance.evidence != evidence
        || evidence_provenance.price_quote_digest != rate_provenance.quote_digest
        || evidence_provenance.evidence_digest
            != evidence_digest(check, evidence, resource, period, observed_at_ms)
        || rate_provenance.evidence != evidence
        || rate_provenance.evidence_digest != evidence_provenance.evidence_digest
        || rate_provenance.source != PriceEvidenceSource::AwsPriceList
        || rate_provenance.query_region.as_str() != resource.region.as_str()
        || evidence_provenance.source != BucketEvidenceSource::for_check(check)
    {
        invalidate_bucket_section(
            log,
            builder,
            resource,
            expected_source,
            observed_at_ms,
            section_id,
        )?;
        return Err(BucketIntakeError::ProvenanceBindingMismatch);
    }
    if evidence_provenance.coverage != BucketEvidenceCoverage::Complete {
        invalidate_bucket_section(
            log,
            builder,
            resource,
            expected_source,
            observed_at_ms,
            section_id,
        )?;
        return Err(BucketIntakeError::IncompleteEvidenceScope);
    }
    if evidence_provenance
        .reference
        .as_bytes()
        .iter()
        .all(|byte| *byte == 0)
        || rate_provenance
            .source_reference
            .as_bytes()
            .iter()
            .all(|byte| *byte == 0)
        || rate_provenance.source_sha256.iter().all(|byte| *byte == 0)
        || evidence_provenance
            .source_reference
            .as_bytes()
            .iter()
            .all(|byte| *byte == 0)
    {
        invalidate_bucket_section(
            log,
            builder,
            resource,
            expected_source,
            observed_at_ms,
            section_id,
        )?;
        return Err(BucketIntakeError::EmptyEvidenceReference);
    }
    let evidence_reference = bucket_evidence_reference(
        check,
        evidence,
        rate_provenance.quote_digest,
        resource,
        period,
        observed_at_ms,
        evidence_provenance.reference,
        rate_provenance.source_reference,
        &rate_provenance.source_sha256,
    );
    let evidence_source = expected_source;
    let classification = exact_classification(check, evidence, rate_provenance.monthly_cents);
    let monthly_savings_micros = match priced_amount_micros_from_classification(classification) {
        Ok(Some(amount)) => amount,
        Ok(None) => {
            invalidate_bucket_section(
                log,
                builder,
                resource,
                expected_source,
                observed_at_ms,
                section_id,
            )?;
            return Err(BucketIntakeError::UnpricedObservation);
        }
        Err(PricedAmountError::InvalidPricedAmount) => {
            invalidate_bucket_section(
                log,
                builder,
                resource,
                expected_source,
                observed_at_ms,
                section_id,
            )?;
            return Err(BucketIntakeError::InvalidPricedAmount);
        }
    };
    let observation = BucketObservation {
        rule_id,
        rule_version: RULE_VERSION,
        resource,
        evidence_source,
        evidence_reference,
        period,
        observed_at_ms,
        monthly_savings_micros: Some(monthly_savings_micros),
    };
    let publication = match record_bucket_observation(log, builder, observation, section_id) {
        Ok(publication) => publication,
        Err(error) => {
            invalidate_bucket_section(
                log,
                builder,
                resource,
                expected_source,
                observed_at_ms,
                section_id,
            )?;
            return Err(error);
        }
    };
    Ok(ClassifiedBucketOutcome {
        classification,
        publication,
    })
}

/// Publish or replace the current section for this observation. The candidate is
/// validated as a full view before it is stored, so a failure leaves the
/// previously published section current.
fn publish_section(
    log: &FindingLog,
    sections: &mut BucketSections,
    observation: BucketObservation<'_>,
    rule_id: &'static [u8],
    evidence_source: &'static [u8],
    section_id: &str,
) -> Result<(), BucketIntakeError> {
    sections.store(
        log,
        BucketSection {
            id: section_id.to_owned(),
            resource: observation.resource.clone(),
            evidence_source,
            observed_at_ms: observation.observed_at_ms,
            state: BucketSectionState::Published {
                rule_id,
                period: observation.period,
            },
        },
    )
}

/// Projection error for savings input construction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BucketProjectionError {
    #[error("current section is not published; no recommendation is current")]
    SectionNotCurrent,
    #[error("finding carries no priced amount; no savings claim is made")]
    NoPricedAmount,
    #[error("current section carries no finding for the bound rule/subject identity")]
    IdentityNotBound,
    #[error("savings amount text allocation failed")]
    Allocation,
    #[error("priced amount is not whole cents; no savings claim is made")]
    NotWholeCents,
}

/// The exact current finding identity a section/projection serves: one rule
/// (id + version) for one subject (resource key) at one period. Sections and
/// recommendations bind to this identity, never to an arbitrary first entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BucketFindingIdentity<'a> {
    pub rule_id: &'a [u8],
    pub rule_version: &'a [u8],
    pub resource: &'a ResourceKey,
    pub period: u64,
}

impl BucketFindingIdentity<'_> {
    /// The ledger's stable digest for exactly this rule/subject/evidence
    /// triple; the caller's observation supplies the evidence source.
    pub fn stable_digest_of(
        &self,
        evidence_source: &[u8],
    ) -> Result<[u8; crate::evidence::fact::STABLE_ID_BYTES], FactError> {
        stable_digest(
            self.rule_id,
            self.rule_version,
            self.resource.id.as_str().as_bytes(),
            evidence_source,
        )
    }

    fn matches(&self, finding: &Finding) -> bool {
        finding.rule_id() == self.rule_id
            && finding.rule_version() == self.rule_version
            && finding.period() == self.period
            && finding.subject_key() == self.resource.id.as_str().as_bytes()
            && matches!(
                finding.envelope().context().scope(),
                ResourceScope::Known(_)
            )
            && finding.envelope().context().eligibility() == Eligibility::Eligible
    }
}

/// Savings recommendation built ONLY from the current published section, for
/// exactly one bound [`BucketFindingIdentity`]. The section is located by id
/// and then filtered to the finding whose rule id/version, subject key,
/// period and known-eligible scope all match the identity; any other entry in
/// that section is never selected, and no arbitrary first finding is ever
/// published. Returns [`BucketProjectionError::SectionNotCurrent`] when the
/// section has never been published or is no longer current, and
/// [`BucketProjectionError::IdentityNotBound`] when the section exists but
/// carries no finding for exactly this identity. The generic CSV matcher also
/// searches history, so this projection never falls back to a historical
/// finding — callers must treat the error as "no current claim".
/// `amount_buffer` receives the bounded decimal amount text; the caller owns
/// it so the returned [`SavingsRecommendationInput`] can borrow it without
/// tying that lifetime to this function. Pass a fresh buffer per call.
pub fn current_savings_recommendation<'a>(
    builder: &ViewBuilder<'a>,
    identity: &BucketFindingIdentity<'_>,
    section_id: &str,
    amount_buffer: &'a mut String,
    currency: &'a str,
    billing_period: BillingPeriod,
) -> Result<SavingsRecommendationInput<'a>, BucketProjectionError> {
    let section = builder
        .section(section_id)
        .filter(|section| section.status() == SectionStatus::Complete)
        .ok_or(BucketProjectionError::SectionNotCurrent)?;
    let finding: FindingView<'a> = *section
        .findings()
        .iter()
        .find(|finding| identity.matches(finding.finding()))
        .ok_or(BucketProjectionError::IdentityNotBound)?;
    let amount =
        priced_amount_micros(finding.finding()).ok_or(BucketProjectionError::NoPricedAmount)?;
    write_dollars(amount_buffer, amount)?;
    SavingsRecommendationInput::new(
        finding,
        Some(amount_buffer.as_str()),
        currency,
        billing_period,
    )
    .map_err(|_| BucketProjectionError::NoPricedAmount)
}

fn priced_amount_micros(finding: &Finding) -> Option<u64> {
    let envelope = finding.envelope();
    let eligible = envelope.context().eligibility() == Eligibility::Eligible;
    let known_scope = matches!(envelope.context().scope(), ResourceScope::Known(_));
    if envelope.coverage_class() != CoverageClass::Fresh
        || envelope.reason_code() != ReasonCode::None
        || !eligible
        || !known_scope
    {
        return None;
    }
    match envelope.amount_basis() {
        AmountBasis::Gross { usd_micros } => Some(usd_micros),
        _ => None,
    }
}

/// Writes a micro-dollar amount as the decimal dollars the savings CSV carries
/// (`12.50`). Priced amounts are whole cents, so a sub-cent remainder is a
/// projection error rather than a silent truncation.
fn write_dollars(text: &mut String, micros: u64) -> Result<(), BucketProjectionError> {
    if !micros.is_multiple_of(10_000) {
        return Err(BucketProjectionError::NotWholeCents);
    }
    let cents = micros / 10_000;
    write_unsigned(text, cents / 100)?;
    text.push('.');
    let fraction = cents % 100;
    for digit in [fraction / 10, fraction % 10] {
        let digit = u8::try_from(digit).map_err(|_| BucketProjectionError::Allocation)?;
        let byte = b'0'
            .checked_add(digit)
            .ok_or(BucketProjectionError::Allocation)?;
        text.push(char::from(byte));
    }
    Ok(())
}

/// Bounded decimal rendering of a non-negative integer into a caller-owned
/// buffer: at most 20 ASCII digits for `u64`, no sign, no exponent. The buffer
/// is cleared first, so a stale value can never leak through a reused buffer.
fn write_unsigned(text: &mut String, value: u64) -> Result<(), BucketProjectionError> {
    const MAX_DIGITS: usize = 20;
    text.clear();
    text.try_reserve_exact(MAX_DIGITS)
        .map_err(|_| BucketProjectionError::Allocation)?;
    if value == 0 {
        text.push('0');
        return Ok(());
    }
    let mut reversed = [0u8; MAX_DIGITS];
    let mut len = 0usize;
    let mut remaining = value;
    while remaining > 0 {
        let digit = u8::try_from(remaining % 10).map_err(|_| BucketProjectionError::Allocation)?;
        let slot = reversed
            .get_mut(len)
            .ok_or(BucketProjectionError::Allocation)?;
        *slot = b'0'
            .checked_add(digit)
            .ok_or(BucketProjectionError::Allocation)?;
        len = len
            .checked_add(1)
            .ok_or(BucketProjectionError::Allocation)?;
        remaining /= 10;
    }
    for index in (0..len).rev() {
        let byte = reversed
            .get(index)
            .copied()
            .ok_or(BucketProjectionError::Allocation)?;
        let character = char::from_u32(u32::from(byte)).ok_or(BucketProjectionError::Allocation)?;
        text.push(character);
    }
    Ok(())
}

/// Convenience for constructing a canonical [`ResourceKey`] from string parts.
pub fn resource_key(
    account: &str,
    region: &str,
    kind: &str,
    id: &str,
) -> Result<ResourceKey, InventoryError> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoch_conversion_preserves_utc_date_and_time() -> Result<(), Box<dyn std::error::Error>> {
        let instant = PriceInstant::parse("2026-03-01T00:00:00Z")?;
        assert!(price_instant_matches_epoch(1_772_323_200_000, instant));
        assert!(!price_instant_matches_epoch(1_772_323_199_000, instant));
        assert!(price_instant_matches_epoch(1_772_323_200_999, instant));
        assert_eq!(price_instant_from_unix_millis(u64::MAX), None);
        Ok(())
    }

    fn key() -> Result<ResourceKey, InventoryError> {
        resource_key("123456789012", "us-east-1", "AWS::S3::Bucket", "bucket-1")
    }

    #[test]
    fn subject_key_is_canonical_and_repeatable() -> Result<(), InventoryError> {
        let key = key()?;
        let first = bucket_subject_key(&key);
        let second = bucket_subject_key(&key);
        assert_eq!(first, second);
        assert!(!first.is_empty());
        assert!(first.ends_with(&[0u8]));
        Ok(())
    }

    #[test]
    fn rule_ids_are_stable_per_check() {
        assert_eq!(
            TRANSITION_RULE_ID,
            b"ws305.small_object_transition_overhead"
        );
        assert_eq!(REPLICATION_RULE_ID, b"ws305.unused_replication_destination");
        assert_ne!(TRANSITION_RULE_ID, REPLICATION_RULE_ID);
    }

    #[test]
    fn write_dollars_is_exact_bounded_and_reuses_the_buffer() -> Result<(), BucketProjectionError> {
        let mut buffer = String::new();
        write_dollars(&mut buffer, 0)?;
        assert_eq!(buffer, "0.00");
        write_dollars(&mut buffer, 1_230_000)?;
        assert_eq!(buffer, "1.23");
        write_dollars(&mut buffer, 9_950_000)?;
        assert_eq!(buffer, "9.95");
        write_dollars(&mut buffer, 18_446_744_073_709_550_000)?;
        assert_eq!(buffer, "18446744073709.55");
        // Sub-cent micros are rejected, never truncated into a savings claim.
        assert!(matches!(
            write_dollars(&mut buffer, 5),
            Err(BucketProjectionError::NotWholeCents)
        ));
        Ok(())
    }
}
