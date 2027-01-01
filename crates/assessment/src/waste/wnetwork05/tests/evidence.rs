#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use super::super::*;
use crate::prices::{
    p01::{Currency, DecimalScaled},
    p02::{PriceInstant, ingest_offer_file},
    p06::{
        ComponentCharge, ComponentRateSpec, NetworkingFixedQuery, NetworkingResource,
        price_networking_fixed,
    },
};
use crate::snapshot::{SnapshotIdentity, snap::SnapshotManifest};
use inventory_core::{
    inventory::{AccountId, Kind, Observation, Region, ResourceId, ResourceKey},
    record::{Exclusions, FieldId, Key, Record, Value},
};
use inventory_fleet_core::Partition;
use inventory_read::StoredResource;
use std::collections::BTreeMap;

const OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{"NAT-SKU":{"sku":"NAT-SKU","attributes":{"regionCode":"us-east-1","servicecode":"AmazonNAT"}},"ENDPOINT-SKU":{"sku":"ENDPOINT-SKU","attributes":{"regionCode":"us-east-1","servicecode":"AmazonVPC"}}},"terms":{"OnDemand":{"NAT-SKU":{"NAT-SKU.T1":{"sku":"NAT-SKU","offerTermCode":"T1","effectiveDate":"2025-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"NAT-SKU.T1.SharedRate":{"rateCode":"NAT-SKU.T1.SharedRate","description":"nat hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"2.0"}}}}},"ENDPOINT-SKU":{"ENDPOINT-SKU.T1":{"sku":"ENDPOINT-SKU","offerTermCode":"T1","effectiveDate":"2025-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"ENDPOINT-SKU.T1.SharedRate":{"rateCode":"ENDPOINT-SKU.T1.SharedRate","description":"endpoint hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"1.0"}}}}}}}}"#;

const EXPIRING_OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{"ENDPOINT-SKU":{"sku":"ENDPOINT-SKU","attributes":{"regionCode":"us-east-1","servicecode":"AmazonVPC"}}},"terms":{"OnDemand":{"ENDPOINT-SKU":{"ENDPOINT-SKU.T1":{"sku":"ENDPOINT-SKU","offerTermCode":"T1","effectiveDate":"2025-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"ENDPOINT-SKU.T1.SharedRate":{"rateCode":"ENDPOINT-SKU.T1.SharedRate","description":"endpoint hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"1.0"}}}},"ENDPOINT-SKU.T2":{"sku":"ENDPOINT-SKU","offerTermCode":"T2","effectiveDate":"2025-06-01T00:00:00Z","termAttributes":{},"priceDimensions":{"ENDPOINT-SKU.T2.SharedRate":{"rateCode":"ENDPOINT-SKU.T2.SharedRate","description":"endpoint hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"1.0"}}}}}}}}"#;

fn observation(
    kind: &str,
    id: &str,
    fields: BTreeMap<Key, Value>,
) -> Result<Observation, Box<dyn std::error::Error>> {
    let key = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    };
    let record = Record::encode(&Value::Map(fields))?;
    Ok(Observation::new(key, record, &Exclusions::none(), None)?)
}

fn stored(
    kind: &str,
    id: &str,
    fields: BTreeMap<Key, Value>,
    first_seen_ms: i64,
    last_changed_ms: i64,
) -> Result<StoredResource, Box<dyn std::error::Error>> {
    let key = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    };
    let record = Record::encode(&Value::Map(fields))?;
    let content_hash = record.content_hash(&Exclusions::none())?;
    Ok(StoredResource {
        key,
        name: None,
        content_hash,
        record,
        first_seen_ms,
        last_changed_ms,
        tags: vec![],
        tags_truncated: false,
        tag_observation: None,
    })
}

fn manifest(finished_at_ms: i64) -> SnapshotManifest<'static, 'static> {
    SnapshotManifest {
        major: 1,
        identity: SnapshotIdentity {
            partition: Partition::Aws,
            catalog_digest: &[0; 32],
        },
        finished_at_ms,
        frames: &[],
    }
}

fn endpoint_fields() -> Result<NetworkEvidenceFields, Box<dyn std::error::Error>> {
    Ok(NetworkEvidenceFields::InterfaceEndpoint {
        endpoint_type: FieldId::new(1)?,
        state: FieldId::new(2)?,
        network_interface_ids: FieldId::new(3)?,
    })
}

fn endpoint_scope(snapshot: &SnapshotManifest<'_, '_>) -> NetworkScopeEvidence<'static> {
    let end_ms = u64::try_from(snapshot.finished_at_ms).unwrap_or_default();
    let start_ms = end_ms.saturating_sub(LOOKBACK_MS);
    NetworkScopeEvidence {
        account: "123456789012",
        region: "us-east-1",
        subject: "vpce-1",
        vpc_id: "vpc-1",
        interval: Interval {
            start_ms,
            end_ms,
            as_of_ms: end_ms,
        },
        routes: ScopeCompleteness::Complete,
        dns: ScopeCompleteness::Complete,
        service_consumers: ScopeCompleteness::Complete,
        evidence_reference: [1; 32],
        routes_consumer: false,
        dns_consumer: false,
        service_consumer: false,
        shared: false,
        private_dns_enabled: false,
        data_bytes: Some(0),
    }
}

fn endpoint_resource(
    state: &str,
    enis: &[&str],
    last_changed_ms: i64,
) -> Result<StoredResource, Box<dyn std::error::Error>> {
    let endpoint_type = FieldId::new(1)?;
    let state_field = FieldId::new(2)?;
    let network_interface_ids = FieldId::new(3)?;
    let fields = BTreeMap::from([
        (
            Key::Field(endpoint_type),
            Value::Text("interface".to_owned()),
        ),
        (Key::Field(state_field), Value::Text(state.to_owned())),
        (
            Key::Field(network_interface_ids),
            Value::List(
                enis.iter()
                    .map(|id| Value::Text((*id).to_owned()))
                    .collect(),
            ),
        ),
    ]);
    stored(
        "AWS::EC2::VPCEndpoint",
        "vpce-1",
        fields,
        0,
        last_changed_ms,
    )
}

const QUERY_AT: &str = "2025-06-01T00:00:00Z";
const TEST_END_MS: i64 = 1_748_822_400_000;
const EXPIRY_MS: u64 = 1_748_736_000_000;
const EXPIRY_MS_I64: i64 = 1_748_736_000_000;
const HOUR_MS_I64: i64 = 3_600_000;
const TWO_HOUR_MS_I64: i64 = 7_200_000;
const TWO_HOUR_MS_U64: u64 = 7_200_000;
const LOOKBACK_PLUS_HOUR_MS_I64: i64 = 2_595_600_000;

fn endpoint_quote() -> Result<PriceQuote, Box<dyn std::error::Error>> {
    endpoint_quote_from(OFFER, QUERY_AT, "ENDPOINT-SKU.T1.SharedRate")
}

fn endpoint_quote_from(
    offer: &[u8],
    at: &str,
    dimension_code: &str,
) -> Result<PriceQuote, Box<dyn std::error::Error>> {
    let region = Region::parse("us-east-1")?;
    let index = ingest_offer_file(Partition::Aws, region.clone(), offer)?;
    let dimensions = [("regionCode", "us-east-1"), ("servicecode", "AmazonVPC")];
    let specs = quote_specs(&dimensions, dimension_code);
    let query = NetworkingFixedQuery {
        partition: Partition::Aws,
        region: &region,
        currency: Currency::USD,
        at: PriceInstant::parse(at)?,
        components: specs,
    };
    let resources = [NetworkingResource {
        component: NetworkingComponent::VpcEndpoint,
        hours: DecimalScaled::from_scaled(10_000_000_000),
        shared_address: None,
    }];
    let priced = price_networking_fixed(&index, query, &resources, None, None)?;
    assert!(std::ptr::eq(priced.source(), &index));
    let charge = priced
        .charges()
        .iter()
        .find_map(|charge| match charge {
            ComponentCharge::Priced(priced_charge)
                if priced_charge.component() == NetworkingComponent::VpcEndpoint =>
            {
                Some(*priced_charge)
            }
            _ => None,
        })
        .ok_or("real endpoint component charge")?;
    Ok(PriceQuote::from_p06(
        PolicyId::OrphanedInterfaceEndpoint,
        charge,
        &index,
        query,
    )?)
}

fn quote_specs<'a>(
    dimensions: &'a [(&'a str, &'a str)],
    dimension_code: &'a str,
) -> [ComponentRateSpec<'a>; 4] {
    [
        spec(
            NetworkingComponent::PublicIpv4,
            "MISSING",
            "AmazonEC2",
            dimensions,
            "MISSING.T1.SharedRate",
        ),
        spec(
            NetworkingComponent::NatGateway,
            "MISSING",
            "AmazonNAT",
            dimensions,
            "MISSING.T1.SharedRate",
        ),
        spec(
            NetworkingComponent::VpcEndpoint,
            "ENDPOINT-SKU",
            "AmazonVPC",
            dimensions,
            dimension_code,
        ),
        spec(
            NetworkingComponent::LoadBalancer,
            "MISSING",
            "AWSAppELB",
            dimensions,
            "MISSING.T1.SharedRate",
        ),
    ]
}

fn spec<'a>(
    component: NetworkingComponent,
    sku: &'a str,
    service_code: &'a str,
    dimensions: &'a [(&'a str, &'a str)],
    dimension_code: &'a str,
) -> ComponentRateSpec<'a> {
    ComponentRateSpec {
        component,
        sku,
        service_code,
        dimensions,
        dimension_code,
        term_type: "OnDemand",
        term_attributes: &[],
        applicable_to: &[],
    }
}

#[test]
fn price_quote_requires_a_matching_real_p06_component() -> Result<(), Box<dyn std::error::Error>> {
    let region = Region::parse("us-east-1")?;
    let index = ingest_offer_file(Partition::Aws, region.clone(), OFFER)?;
    let dimensions = [("regionCode", "us-east-1"), ("servicecode", "AmazonNAT")];
    let endpoint_dimensions = [("regionCode", "us-east-1"), ("servicecode", "AmazonVPC")];
    let specs = [
        spec(
            NetworkingComponent::PublicIpv4,
            "MISSING",
            "AmazonEC2",
            &dimensions,
            "MISSING.T1.SharedRate",
        ),
        spec(
            NetworkingComponent::NatGateway,
            "NAT-SKU",
            "AmazonNAT",
            &dimensions,
            "NAT-SKU.T1.SharedRate",
        ),
        spec(
            NetworkingComponent::VpcEndpoint,
            "ENDPOINT-SKU",
            "AmazonVPC",
            &endpoint_dimensions,
            "ENDPOINT-SKU.T1.SharedRate",
        ),
        spec(
            NetworkingComponent::LoadBalancer,
            "MISSING",
            "AWSAppELB",
            &dimensions,
            "MISSING.T1.SharedRate",
        ),
    ];
    let query = NetworkingFixedQuery {
        partition: Partition::Aws,
        region: &region,
        currency: Currency::USD,
        at: PriceInstant::parse("2025-06-01T00:00:00Z")?,
        components: specs,
    };
    let resources = [
        NetworkingResource {
            component: NetworkingComponent::NatGateway,
            hours: DecimalScaled::from_scaled(10_000_000_000),
            shared_address: None,
        },
        NetworkingResource {
            component: NetworkingComponent::VpcEndpoint,
            hours: DecimalScaled::from_scaled(10_000_000_000),
            shared_address: None,
        },
    ];
    let priced = price_networking_fixed(&index, query, &resources, None, None)?;
    let mut nat = None;
    let mut endpoint = None;
    for charge in priced.charges() {
        let ComponentCharge::Priced(priced_charge) = charge else {
            continue;
        };
        match priced_charge.component() {
            NetworkingComponent::NatGateway => nat = Some(*priced_charge),
            NetworkingComponent::VpcEndpoint => endpoint = Some(*priced_charge),
            _ => {}
        }
    }
    let resolved_nat = nat.ok_or("real NAT component charge")?;
    let resolved_endpoint = endpoint.ok_or("real endpoint component charge")?;
    let quote = PriceQuote::from_p06(
        PolicyId::OrphanedInterfaceEndpoint,
        resolved_endpoint,
        &index,
        query,
    )?;
    let other_index = ingest_offer_file(Partition::Aws, region.clone(), OFFER)?;
    assert!(matches!(
        PriceQuote::from_p06(
            PolicyId::OrphanedInterfaceEndpoint,
            resolved_endpoint,
            &other_index,
            query
        ),
        Err(EvidenceError::RateIndexMismatch)
    ));
    let foreign_region = Region::parse("us-west-2")?;
    let foreign_query = NetworkingFixedQuery {
        partition: Partition::Aws,
        region: &foreign_region,
        currency: Currency::USD,
        at: query.at,
        components: quote_specs(
            &[("regionCode", "us-east-1"), ("servicecode", "AmazonVPC")],
            "ENDPOINT-SKU.T1.SharedRate",
        ),
    };
    assert!(matches!(
        PriceQuote::from_p06(
            PolicyId::OrphanedInterfaceEndpoint,
            resolved_endpoint,
            &index,
            foreign_query
        ),
        Err(EvidenceError::PriceScopeMismatch)
    ));
    assert_eq!(quote.unit, Unit::Endpoint);
    assert_eq!(quote.micro_usd_per_unit_hour, 1_000_000);
    assert_eq!(quote.source, PriceSource::AwsPricing);
    assert_eq!(quote.queried_at_ms(), EXPIRY_MS);
    assert_eq!(quote.effective_start_ms(), 1_735_689_600_000);
    assert_eq!(quote.effective_end_ms(), None);
    assert!(matches!(
        PriceQuote::from_p06(
            PolicyId::OrphanedInterfaceEndpoint,
            resolved_nat,
            &index,
            query
        ),
        Err(EvidenceError::ComponentMismatch)
    ));
    assert!(matches!(
        PriceQuote::from_p06(
            PolicyId::UnassociatedIpamAllocationCost,
            resolved_endpoint,
            &index,
            query
        ),
        Err(EvidenceError::UnsupportedComponent)
    ));
    Ok(())
}

#[test]
fn resolved_price_scope_must_match_endpoint_region_and_recovers_for_matching_scope()
-> Result<(), Box<dyn std::error::Error>> {
    let quote = endpoint_quote()?;
    let snapshot = manifest(TEST_END_MS);
    let foreign_region = Region::parse("us-west-2")?;
    let mut foreign = endpoint_resource(
        "available",
        &[],
        TEST_END_MS.saturating_sub(TWO_HOUR_MS_I64),
    )?;
    foreign.key.region = foreign_region;

    assert!(matches!(
        NetworkObservation::from_inventory(
            PolicyId::OrphanedInterfaceEndpoint,
            &foreign,
            &snapshot,
            endpoint_fields()?,
            NetworkAssessmentOptions {
                inventory_scope: Some(inventory_core::inventory::ScopeOutcome::Complete),
                endpoint_scope: Some(endpoint_scope(&snapshot)),
                prices: EndpointPriceComponents::hourly(Some(quote)),
                protected: false,
                retention_blocks_cleanup: false,
                active_counterexample: false,
            },
        ),
        Err(EvidenceError::PriceScopeMismatch)
    ));

    let matching = endpoint_resource(
        "available",
        &[],
        TEST_END_MS.saturating_sub(TWO_HOUR_MS_I64),
    )?;
    let recovered = NetworkObservation::from_inventory(
        PolicyId::OrphanedInterfaceEndpoint,
        &matching,
        &snapshot,
        endpoint_fields()?,
        NetworkAssessmentOptions {
            inventory_scope: Some(inventory_core::inventory::ScopeOutcome::Complete),
            endpoint_scope: Some(endpoint_scope(&snapshot)),
            prices: EndpointPriceComponents::hourly(Some(quote)),
            protected: false,
            retention_blocks_cleanup: false,
            active_counterexample: false,
        },
    )?;
    assert!(matches!(
        consume(&[recovered]).as_slice(),
        [Assessment::Match {
            decision: CostDecision::Priced {
                amount_micro_usd: 2_000_000
            },
            ..
        }]
    ));
    Ok(())
}

#[test]
fn aws_cn_snapshot_rejects_commercial_region_for_each_policy()
-> Result<(), Box<dyn std::error::Error>> {
    let snapshot = SnapshotManifest {
        major: 1,
        identity: SnapshotIdentity {
            partition: Partition::AwsCn,
            catalog_digest: &[0; 32],
        },
        finished_at_ms: TEST_END_MS,
        frames: &[],
    };
    let endpoint = endpoint_resource(
        "available",
        &[],
        TEST_END_MS.saturating_sub(TWO_HOUR_MS_I64),
    )?;
    assert!(matches!(
        NetworkObservation::from_inventory(
            PolicyId::OrphanedInterfaceEndpoint,
            &endpoint,
            &snapshot,
            endpoint_fields()?,
            NetworkAssessmentOptions {
                inventory_scope: Some(inventory_core::inventory::ScopeOutcome::Complete),
                endpoint_scope: Some(endpoint_scope(&snapshot)),
                prices: EndpointPriceComponents::hourly(None),
                protected: false,
                retention_blocks_cleanup: false,
                active_counterexample: false,
            },
        ),
        Err(EvidenceError::InventoryScopeMismatch)
    ));

    let resource_id = FieldId::new(8)?;
    let cidr = FieldId::new(7)?;
    let ipam = stored(
        "AWS::EC2::IPAMAllocation",
        "ipam-allocation-1",
        BTreeMap::from([
            (Key::Field(resource_id), Value::Null),
            (Key::Field(cidr), Value::Text("10.0.0.0/24".to_owned())),
        ]),
        0,
        TEST_END_MS.saturating_sub(TWO_HOUR_MS_I64),
    )?;
    assert!(matches!(
        NetworkObservation::from_inventory(
            PolicyId::UnassociatedIpamAllocationCost,
            &ipam,
            &snapshot,
            NetworkEvidenceFields::IpamAllocation { resource_id, cidr },
            NetworkAssessmentOptions {
                inventory_scope: Some(inventory_core::inventory::ScopeOutcome::Complete),
                endpoint_scope: None,
                prices: EndpointPriceComponents::hourly(None),
                protected: false,
                retention_blocks_cleanup: false,
                active_counterexample: false,
            },
        ),
        Err(EvidenceError::InventoryScopeMismatch)
    ));
    Ok(())
}
#[test]
fn ipam_quantity_comes_from_the_inventory_observation() -> Result<(), Box<dyn std::error::Error>> {
    let cidr_field = FieldId::new(7)?;
    let fields = BTreeMap::from([(
        Key::Field(cidr_field),
        Value::Text("10.0.0.0/24".to_owned()),
    )]);
    let observed = observation("AWS::EC2::IPAMAllocation", "ipam-allocation-1", fields)?;
    let quantity = ProvenQuantity::from_ipam_allocation(&observed, cidr_field)?;
    assert_eq!(quantity.subject(), "ipam-allocation-1");
    assert_eq!(quantity.value(), 256);
    assert_eq!(quantity.unit(), Unit::Address);
    assert_eq!(quantity.source(), AwsSource::Ec2DescribeIpamPoolAllocations);
    assert_eq!(quantity.provenance(), Provenance::AllocationCidr);
    Ok(())
}

#[test]
fn future_price_cannot_cover_an_earlier_snapshot() -> Result<(), Box<dyn std::error::Error>> {
    let snapshot = manifest(TWO_HOUR_MS_I64);
    let resource = endpoint_resource("available", &[], 0)?;
    assert!(matches!(
        NetworkObservation::from_inventory(
            PolicyId::OrphanedInterfaceEndpoint,
            &resource,
            &snapshot,
            endpoint_fields()?,
            NetworkAssessmentOptions {
                inventory_scope: Some(inventory_core::inventory::ScopeOutcome::Complete),
                endpoint_scope: Some(endpoint_scope(&snapshot)),
                prices: EndpointPriceComponents::hourly(Some(endpoint_quote()?)),
                protected: false,
                retention_blocks_cleanup: false,
                active_counterexample: false,
            },
        ),
        Err(EvidenceError::PriceIntervalNotCovered)
    ));
    Ok(())
}

#[test]
fn price_expiry_rejects_uncovered_hours_and_recovers_at_the_boundary()
-> Result<(), Box<dyn std::error::Error>> {
    let quote = endpoint_quote_from(
        EXPIRING_OFFER,
        "2025-05-01T00:00:00Z",
        "ENDPOINT-SKU.T1.SharedRate",
    )?;
    assert_eq!(quote.queried_at_ms(), 1_746_057_600_000);
    assert_eq!(quote.effective_start_ms(), 1_735_689_600_000);
    assert_eq!(quote.effective_end_ms(), Some(EXPIRY_MS));

    let expiry_ms = EXPIRY_MS_I64;
    let hour_ms = HOUR_MS_I64;
    let crossing_end = expiry_ms.saturating_add(hour_ms);
    let crossing_start = expiry_ms.saturating_sub(hour_ms);
    let crossing_snapshot = manifest(crossing_end);
    let crossing = endpoint_resource("available", &[], crossing_start)?;
    assert!(matches!(
        NetworkObservation::from_inventory(
            PolicyId::OrphanedInterfaceEndpoint,
            &crossing,
            &crossing_snapshot,
            endpoint_fields()?,
            NetworkAssessmentOptions {
                inventory_scope: Some(inventory_core::inventory::ScopeOutcome::Complete),
                endpoint_scope: Some(endpoint_scope(&crossing_snapshot)),
                prices: EndpointPriceComponents::hourly(Some(quote)),
                protected: false,
                retention_blocks_cleanup: false,
                active_counterexample: false,
            },
        ),
        Err(EvidenceError::PriceIntervalNotCovered)
    ));

    let boundary_snapshot = manifest(expiry_ms);
    let two_hours_ms = hour_ms.saturating_mul(2);
    let boundary = endpoint_resource("available", &[], expiry_ms.saturating_sub(two_hours_ms))?;
    let recovered = NetworkObservation::from_inventory(
        PolicyId::OrphanedInterfaceEndpoint,
        &boundary,
        &boundary_snapshot,
        endpoint_fields()?,
        NetworkAssessmentOptions {
            inventory_scope: Some(inventory_core::inventory::ScopeOutcome::Complete),
            endpoint_scope: Some(endpoint_scope(&boundary_snapshot)),
            prices: EndpointPriceComponents::hourly(Some(quote)),
            protected: false,
            retention_blocks_cleanup: false,
            active_counterexample: false,
        },
    )?;
    assert!(matches!(
        assess(recovered),
        Assessment::Match {
            decision: CostDecision::Priced {
                amount_micro_usd: 2_000_000
            },
            ..
        }
    ));
    Ok(())
}

#[test]
fn newly_orphaned_endpoint_cannot_claim_the_full_window() -> Result<(), Box<dyn std::error::Error>>
{
    let end = TEST_END_MS;
    let snapshot = manifest(end);
    let recent = endpoint_resource("available", &[], end.saturating_sub(1_800_000))?;
    assert!(matches!(
        NetworkObservation::from_inventory(
            PolicyId::OrphanedInterfaceEndpoint,
            &recent,
            &snapshot,
            endpoint_fields()?,
            NetworkAssessmentOptions {
                inventory_scope: Some(inventory_core::inventory::ScopeOutcome::Complete),
                endpoint_scope: Some(endpoint_scope(&snapshot)),
                prices: EndpointPriceComponents::hourly(Some(endpoint_quote()?)),
                protected: false,
                retention_blocks_cleanup: false,
                active_counterexample: false,
            },
        ),
        Err(EvidenceError::OrphanDurationNotProven)
    ));

    let two_hours_ms = TWO_HOUR_MS_I64;
    let two_hours = endpoint_resource("available", &[], end.saturating_sub(two_hours_ms))?;
    let observation = NetworkObservation::from_inventory(
        PolicyId::OrphanedInterfaceEndpoint,
        &two_hours,
        &snapshot,
        endpoint_fields()?,
        NetworkAssessmentOptions {
            inventory_scope: Some(inventory_core::inventory::ScopeOutcome::Complete),
            endpoint_scope: Some(endpoint_scope(&snapshot)),
            prices: EndpointPriceComponents::hourly(Some(endpoint_quote()?)),
            protected: false,
            retention_blocks_cleanup: false,
            active_counterexample: false,
        },
    )?;
    assert!(
        observation.interval.is_some(),
        "validated inventory interval is present"
    );
    let Some(interval) = observation.interval else {
        return Err("validated inventory interval is present".into());
    };
    assert!(u64::try_from(end).is_ok(), "test timestamp is nonnegative");
    let Ok(end_ms) = u64::try_from(end) else {
        return Ok(());
    };
    assert_eq!(interval.start_ms, end_ms.saturating_sub(TWO_HOUR_MS_U64));
    assert!(matches!(
        assess(observation),
        Assessment::Match {
            decision: CostDecision::Priced {
                amount_micro_usd: 2_000_000
            },
            ..
        }
    ));
    Ok(())
}

#[test]
fn stale_and_deleted_endpoints_are_not_priced() -> Result<(), Box<dyn std::error::Error>> {
    let end = TEST_END_MS;
    let snapshot = manifest(end);
    let stale = endpoint_resource(
        "available",
        &[],
        end.saturating_sub(LOOKBACK_PLUS_HOUR_MS_I64),
    )?;
    assert!(matches!(
        NetworkObservation::from_inventory(
            PolicyId::OrphanedInterfaceEndpoint,
            &stale,
            &snapshot,
            endpoint_fields()?,
            NetworkAssessmentOptions {
                inventory_scope: Some(inventory_core::inventory::ScopeOutcome::Complete),
                endpoint_scope: Some(endpoint_scope(&snapshot)),
                prices: EndpointPriceComponents::hourly(Some(endpoint_quote()?)),
                protected: false,
                retention_blocks_cleanup: false,
                active_counterexample: false,
            },
        ),
        Err(EvidenceError::ObservationOutsideLookback)
    ));

    let deleted = endpoint_resource("deleted", &[], end.saturating_sub(TWO_HOUR_MS_I64))?;
    let observation = NetworkObservation::from_inventory(
        PolicyId::OrphanedInterfaceEndpoint,
        &deleted,
        &snapshot,
        endpoint_fields()?,
        NetworkAssessmentOptions {
            inventory_scope: Some(inventory_core::inventory::ScopeOutcome::Complete),
            endpoint_scope: Some(endpoint_scope(&snapshot)),
            prices: EndpointPriceComponents::hourly(Some(endpoint_quote()?)),
            protected: false,
            retention_blocks_cleanup: false,
            active_counterexample: false,
        },
    )?;
    assert!(matches!(
        assess(observation),
        Assessment::NoMatch {
            reason: NoMatchReason::EndpointNotAvailable,
            ..
        }
    ));
    Ok(())
}

#[test]
fn native_endpoint_enis_and_ipam_association_are_active_counterexamples()
-> Result<(), Box<dyn std::error::Error>> {
    let end = TEST_END_MS;
    let snapshot = manifest(end);
    let associated =
        endpoint_resource("available", &["eni-1"], end.saturating_sub(TWO_HOUR_MS_I64))?;
    let observation = NetworkObservation::from_inventory(
        PolicyId::OrphanedInterfaceEndpoint,
        &associated,
        &snapshot,
        endpoint_fields()?,
        NetworkAssessmentOptions {
            inventory_scope: Some(inventory_core::inventory::ScopeOutcome::Complete),
            endpoint_scope: Some(endpoint_scope(&snapshot)),
            prices: EndpointPriceComponents::hourly(Some(endpoint_quote()?)),
            protected: false,
            retention_blocks_cleanup: false,
            active_counterexample: false,
        },
    )?;
    assert!(matches!(
        assess(observation),
        Assessment::NoMatch {
            reason: NoMatchReason::ActiveCounterexample,
            ..
        }
    ));

    let resource_id = FieldId::new(8)?;
    let cidr = FieldId::new(7)?;
    let fields = BTreeMap::from([
        (Key::Field(resource_id), Value::Text("eni-1".to_owned())),
        (Key::Field(cidr), Value::Text("10.0.0.0/24".to_owned())),
    ]);
    let ipam = stored(
        "AWS::EC2::IPAMAllocation",
        "ipam-allocation-1",
        fields,
        0,
        end.saturating_sub(LOOKBACK_PLUS_HOUR_MS_I64),
    )?;
    let next_observation = NetworkObservation::from_inventory(
        PolicyId::UnassociatedIpamAllocationCost,
        &ipam,
        &snapshot,
        NetworkEvidenceFields::IpamAllocation { resource_id, cidr },
        NetworkAssessmentOptions {
            inventory_scope: Some(inventory_core::inventory::ScopeOutcome::Complete),
            endpoint_scope: Some(endpoint_scope(&snapshot)),
            prices: EndpointPriceComponents::hourly(None),
            protected: false,
            retention_blocks_cleanup: false,
            active_counterexample: false,
        },
    )?;
    assert!(matches!(
        assess(next_observation),
        Assessment::NoMatch {
            reason: NoMatchReason::ActiveCounterexample,
            ..
        }
    ));

    let orphan_fields = BTreeMap::from([
        (Key::Field(resource_id), Value::Null),
        (Key::Field(cidr), Value::Text("10.0.0.0/24".to_owned())),
    ]);
    let orphan = stored(
        "AWS::EC2::IPAMAllocation",
        "ipam-allocation-1",
        orphan_fields,
        0,
        end.saturating_sub(LOOKBACK_PLUS_HOUR_MS_I64),
    )?;
    let incoming_observation = NetworkObservation::from_inventory(
        PolicyId::UnassociatedIpamAllocationCost,
        &orphan,
        &snapshot,
        NetworkEvidenceFields::IpamAllocation { resource_id, cidr },
        NetworkAssessmentOptions {
            inventory_scope: Some(inventory_core::inventory::ScopeOutcome::Complete),
            endpoint_scope: Some(endpoint_scope(&snapshot)),
            prices: EndpointPriceComponents::hourly(None),
            protected: false,
            retention_blocks_cleanup: false,
            active_counterexample: false,
        },
    )?;
    let Some(quantity) = incoming_observation.quantity else {
        return Err("validated IPAM quantity is present".into());
    };
    assert_eq!(quantity.value(), 256);
    assert!(matches!(
        assess(incoming_observation),
        Assessment::Match {
            decision: CostDecision::Unpriced { .. },
            ..
        }
    ));
    Ok(())
}

#[test]
fn native_inventory_batch_builds_a_report_with_unpriced_ipam_and_endpoint_charge()
-> Result<(), Box<dyn std::error::Error>> {
    let resource_id = FieldId::new(4)?;
    let cidr = FieldId::new(5)?;
    let ipam = stored(
        "AWS::EC2::IPAMAllocation",
        "ipam-allocation-1",
        BTreeMap::from([
            (Key::Field(resource_id), Value::Null),
            (Key::Field(cidr), Value::Text("10.0.0.0/24".to_owned())),
        ]),
        0,
        TEST_END_MS.saturating_sub(LOOKBACK_PLUS_HOUR_MS_I64),
    )?;
    let endpoint = endpoint_resource(
        "available",
        &[],
        TEST_END_MS.saturating_sub(TWO_HOUR_MS_I64),
    )?;
    let endpoint_type_field = FieldId::new(1)?;
    let canonical_fields = BTreeMap::from([
        (
            Key::Field(endpoint_type_field),
            Value::Text("Interface".to_owned()),
        ),
        (
            Key::Field(FieldId::new(2)?),
            Value::Text("available".to_owned()),
        ),
        (Key::Field(FieldId::new(3)?), Value::List(vec![])),
    ]);
    let canonical_endpoint = stored(
        "AWS::EC2::VPCEndpoint",
        "vpce-canonical",
        canonical_fields,
        0,
        TEST_END_MS.saturating_sub(TWO_HOUR_MS_I64),
    )?;
    let snapshot = manifest(TEST_END_MS);
    let inputs = [
        NetworkInventoryInput {
            id: PolicyId::UnassociatedIpamAllocationCost,
            resource: &ipam,
            snapshot: &snapshot,
            fields: NetworkEvidenceFields::IpamAllocation { resource_id, cidr },
            options: NetworkAssessmentOptions {
                inventory_scope: Some(inventory_core::inventory::ScopeOutcome::Complete),
                endpoint_scope: Some(endpoint_scope(&snapshot)),
                prices: EndpointPriceComponents::hourly(None),
                protected: false,
                retention_blocks_cleanup: false,
                active_counterexample: false,
            },
        },
        NetworkInventoryInput {
            id: PolicyId::OrphanedInterfaceEndpoint,
            resource: &endpoint,
            snapshot: &snapshot,
            fields: endpoint_fields()?,
            options: NetworkAssessmentOptions {
                inventory_scope: Some(inventory_core::inventory::ScopeOutcome::Complete),
                endpoint_scope: Some(endpoint_scope(&snapshot)),
                prices: EndpointPriceComponents::hourly(Some(endpoint_quote()?)),
                protected: false,
                retention_blocks_cleanup: false,
                active_counterexample: false,
            },
        },
    ];

    let Some(ipam_input) = inputs.first().copied() else {
        return Err("IPAM input is present".into());
    };
    let Some(endpoint_input) = inputs.get(1).copied() else {
        return Err("endpoint input is present".into());
    };
    let priced_ipam = NetworkInventoryInput {
        options: NetworkAssessmentOptions {
            prices: EndpointPriceComponents::hourly(Some(endpoint_quote()?)),
            ..ipam_input.options
        },
        ..ipam_input
    };
    assert!(matches!(
        assess_inventory_report(&[priced_ipam]),
        Err(NetworkInventoryReportError::Evidence(
            EvidenceError::UnsupportedComponent
        ))
    ));

    let mut canonical_options = endpoint_input.options;
    if let Some(scope) = canonical_options.endpoint_scope.as_mut() {
        scope.subject = "vpce-canonical";
    }
    let canonical_input = NetworkInventoryInput {
        resource: &canonical_endpoint,
        options: canonical_options,
        ..endpoint_input
    };
    let canonical_report = assess_inventory_report(&[canonical_input])?;
    assert_eq!(canonical_report.items().len(), 1);
    assert_eq!(canonical_report.priced_total_micro_usd(), 2_000_000);
    assert!(matches!(
        canonical_report.items(),
        [Assessment::Match {
            id: PolicyId::OrphanedInterfaceEndpoint,
            evidence: Evidence {
                signal: Signal::InterfaceEndpoint {
                    endpoint_type: Some(EndpointType::Interface),
                    ..
                },
                ..
            },
            ..
        }]
    ));
    let report = assess_inventory_report(&inputs)?;
    assert_eq!(assess_inventory_report(&inputs)?, report);
    assert_eq!(report.items().len(), 2);
    assert_eq!(report.priced_total_micro_usd(), 2_000_000);
    assert_eq!(report.priced_items().count(), 1);

    let active_endpoint = endpoint_resource(
        "available",
        &["eni-attached"],
        TEST_END_MS.saturating_sub(TWO_HOUR_MS_I64),
    )?;
    let rejected_after_success = assess_inventory_report(&[
        endpoint_input,
        NetworkInventoryInput {
            resource: &active_endpoint,
            options: NetworkAssessmentOptions {
                active_counterexample: true,
                ..endpoint_input.options
            },
            ..endpoint_input
        },
    ])?;
    assert_eq!(rejected_after_success.items().len(), 1);
    assert_eq!(rejected_after_success.priced_total_micro_usd(), 0);
    assert!(matches!(
        rejected_after_success.items(),
        [Assessment::NoMatch {
            id: PolicyId::OrphanedInterfaceEndpoint,
            reason: NoMatchReason::ActiveCounterexample,
        }]
    ));
    assert!(matches!(
        report.items(),
        [
            Assessment::Match {
                id: PolicyId::UnassociatedIpamAllocationCost,
                evidence: Evidence { quantity, .. },
                decision: CostDecision::Unpriced {
                    reason: UnpricedReason::MissingPrice
                },
                ..
            },
            Assessment::Match {
                id: PolicyId::OrphanedInterfaceEndpoint,
                decision: CostDecision::Priced {
                    amount_micro_usd: 2_000_000
                },
                ..
            }
        ] if quantity.value() == 256
    ));

    let Some(endpoint_input_for_rejection) = inputs.get(1).copied() else {
        return Err("endpoint input exists".into());
    };
    let rejected_inputs = [
        endpoint_input_for_rejection,
        NetworkInventoryInput {
            options: NetworkAssessmentOptions {
                inventory_scope: Some(inventory_core::inventory::ScopeOutcome::Partial),
                endpoint_scope: None,
                ..endpoint_input_for_rejection.options
            },
            ..endpoint_input_for_rejection
        },
    ];
    let rejected = assess_inventory_report(&rejected_inputs)?;
    assert_eq!(rejected.items().len(), 1);

    let Some(present_endpoint_input) = inputs.get(1).copied() else {
        return Err("endpoint input exists".into());
    };
    let duplicate_endpoint =
        assess_inventory_report(&[present_endpoint_input, present_endpoint_input])?;
    let mut other_account_endpoint = endpoint.clone();
    other_account_endpoint.key.account = AccountId::parse("210987654321")?;
    let mut other_account_options = present_endpoint_input.options;
    if let Some(scope) = other_account_options.endpoint_scope.as_mut() {
        scope.account = "210987654321";
    }
    let other_account_input = NetworkInventoryInput {
        resource: &other_account_endpoint,
        options: other_account_options,
        ..present_endpoint_input
    };
    let distinct_accounts =
        assess_inventory_report(&[present_endpoint_input, other_account_input])?;
    let Some(ipam_input_for_retention) = inputs.first().copied() else {
        return Err("IPAM input exists".into());
    };
    let retained_ipam_input = NetworkInventoryInput {
        options: NetworkAssessmentOptions {
            retention_blocks_cleanup: true,
            ..ipam_input_for_retention.options
        },
        ..ipam_input_for_retention
    };
    let retained_ipam = assess_inventory_report(&[retained_ipam_input])?;
    assert_eq!(retained_ipam.items().len(), 1);
    assert_eq!(retained_ipam.priced_total_micro_usd(), 0);
    assert!(matches!(
        retained_ipam.items(),
        [Assessment::Match {
            id: PolicyId::UnassociatedIpamAllocationCost,
            evidence: Evidence { quantity, .. },
            decision: CostDecision::Excluded {
                reason: ExclusionReason::Retention,
            },
            remediation: None,
        }] if quantity.value() == 256
    ));

    let Some(present_ipam_input) = inputs.first().copied() else {
        return Err("IPAM input is present".into());
    };
    let duplicate_ipam = assess_inventory_report(&[present_ipam_input, present_ipam_input])?;
    assert_eq!(duplicate_ipam.items().len(), 1);
    assert_eq!(duplicate_ipam.priced_total_micro_usd(), 0);
    assert!(matches!(
        duplicate_ipam.items(),
        [Assessment::Match {
            id: PolicyId::UnassociatedIpamAllocationCost,
            decision: CostDecision::Unpriced {
                reason: UnpricedReason::MissingPrice
            },
            ..
        }]
    ));
    assert_eq!(duplicate_endpoint.items().len(), 1);
    assert_eq!(duplicate_endpoint.priced_total_micro_usd(), 2_000_000);
    assert_eq!(distinct_accounts.items().len(), 2);
    let mut identities = Vec::new();
    for item in distinct_accounts.items() {
        if let Assessment::Match { evidence, .. } = item {
            identities.push(evidence.resource_identity);
        }
    }
    identities.sort_unstable();
    assert_eq!(
        identities,
        vec![
            Some(("123456789012", "us-east-1", "vpce-1")),
            Some(("210987654321", "us-east-1", "vpce-1")),
        ]
    );
    assert_eq!(distinct_accounts.priced_items().count(), 2);
    assert_eq!(distinct_accounts.priced_total_micro_usd(), 4_000_000);
    assert!(matches!(
        duplicate_endpoint.items().first(),
        Some(&Assessment::Match {
            id: PolicyId::OrphanedInterfaceEndpoint,
            decision: CostDecision::Priced {
                amount_micro_usd: 2_000_000
            },
            ..
        })
    ));

    let malformed = stored(
        "AWS::EC2::IPAMAllocation",
        "ipam-malformed",
        BTreeMap::new(),
        0,
        TEST_END_MS.saturating_sub(LOOKBACK_PLUS_HOUR_MS_I64),
    )?;
    let Some(endpoint_input_for_incomplete) = inputs.get(1).copied() else {
        assert!(inputs.get(1).is_some(), "endpoint input is present");
        return Ok(());
    };
    let Some(ipam_input_for_incomplete) = inputs.first().copied() else {
        assert!(!inputs.is_empty(), "IPAM input is present");
        return Ok(());
    };
    let incomplete = [
        endpoint_input_for_incomplete,
        NetworkInventoryInput {
            resource: &malformed,
            ..ipam_input_for_incomplete
        },
    ];
    let incomplete_report = assess_inventory_report(&incomplete)?;
    assert_eq!(incomplete_report.items().len(), 2);
    assert_eq!(incomplete_report.priced_total_micro_usd(), 2_000_000);
    assert_eq!(incomplete_report.priced_items().count(), 1);
    assert!(matches!(
        incomplete_report.items(),
        [
            Assessment::Unknown {
                id: PolicyId::UnassociatedIpamAllocationCost,
                reason: UnknownReason::MissingQuantity,
            },
            Assessment::Match {
                id: PolicyId::OrphanedInterfaceEndpoint,
                decision: CostDecision::Priced {
                    amount_micro_usd: 2_000_000,
                },
                ..
            },
        ]
    ));
    assert_eq!(rejected.priced_total_micro_usd(), 0);
    assert!(matches!(
        rejected.items().first(),
        Some(Assessment::Unknown {
            id: PolicyId::OrphanedInterfaceEndpoint,
            reason: UnknownReason::ConflictingEvidence,
        })
    ));
    Ok(())
}

#[test]
fn allocation_cidrs_are_canonical_and_bounded() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(allocation_addresses("10.0.0.0/24")?, 256);
    assert_eq!(allocation_addresses("10.0.0.1/32")?, 1);
    assert_eq!(allocation_addresses("2001:db8::/128")?, 1);
    assert!(matches!(
        allocation_addresses("10.0.0.1/24"),
        Err(EvidenceError::InvalidCidr)
    ));
    assert!(matches!(
        allocation_addresses("2001:db8::1/0"),
        Err(EvidenceError::InvalidCidr)
    ));
    assert!(matches!(
        allocation_addresses("::/0"),
        Err(EvidenceError::AddressQuantityOverflow)
    ));
    Ok(())
}
