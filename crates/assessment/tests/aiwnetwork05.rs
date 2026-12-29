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

use std::collections::BTreeMap;

use inventory_assessment::{
    prices::{
        p01::{Currency, DecimalScaled},
        p02::{PriceInstant, ingest_offer_file},
        p06::{
            ComponentCharge, ComponentRateSpec, NetworkingComponent, NetworkingFixedQuery,
            NetworkingResource, price_networking_fixed,
        },
    },
    snapshot::{SnapshotIdentity, snap::SnapshotManifest},
    waste::wnetwork05::{
        Assessment, CostDecision, EndpointPriceComponents, Interval, NetworkAssessmentOptions,
        NetworkEvidenceFields, NetworkInventoryInput, NetworkScopeEvidence, NoMatchReason,
        PolicyId, Remediation, ScopeCompleteness, UnknownReason, UnpricedReason,
        assess_inventory_report,
    },
};
use inventory_core::{
    inventory::{AccountId, Kind, Region, ResourceId, ResourceKey},
    record::{Exclusions, FieldId, Key, Record, Value},
};
use inventory_fleet_core::Partition;
use inventory_read::StoredResource;

const END: i64 = 1_748_822_400_000;
const HOUR: i64 = 3_600_000;
const LOOKBACK: i64 = 2_592_000_000;

fn fields(entries: &[(u32, Value)]) -> Result<BTreeMap<Key, Value>, Box<dyn std::error::Error>> {
    entries
        .iter()
        .map(|(field, value)| Ok((Key::Field(FieldId::new(*field)?), value.clone())))
        .collect()
}

fn resource(
    kind: &str,
    id: &str,
    last_changed: i64,
    fields: BTreeMap<Key, Value>,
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
        first_seen_ms: 0,
        last_changed_ms: last_changed,
        tags: vec![],
        tags_truncated: false,
        tag_observation: None,
    })
}

fn ipam(
    last_changed: i64,
    resource_id: Option<Value>,
    cidr: Option<&str>,
) -> Result<StoredResource, Box<dyn std::error::Error>> {
    let mut items = Vec::new();
    if let Some(value) = resource_id {
        items.push((1, value));
    }
    if let Some(value) = cidr {
        items.push((2, Value::Text(value.to_owned())));
    }
    resource(
        "AWS::EC2::IPAMAllocation",
        "ipam-allocation-1",
        last_changed,
        fields(&items)?,
    )
}

fn endpoint(
    id: &str,
    last_changed: i64,
    enis: &[&str],
) -> Result<StoredResource, Box<dyn std::error::Error>> {
    resource(
        "AWS::EC2::VPCEndpoint",
        id,
        last_changed,
        fields(&[
            (3, Value::Text("Interface".into())),
            (4, Value::Text("available".into())),
            (
                5,
                Value::List(enis.iter().map(|eni| Value::Text((*eni).into())).collect()),
            ),
        ])?,
    )
}

fn endpoint_with_type_and_state(
    id: &str,
    last_changed: i64,
    endpoint_type: &str,
    state: &str,
) -> Result<StoredResource, Box<dyn std::error::Error>> {
    resource(
        "AWS::EC2::VPCEndpoint",
        id,
        last_changed,
        fields(&[
            (3, Value::Text(endpoint_type.into())),
            (4, Value::Text(state.into())),
            (5, Value::List(Vec::new())),
        ])?,
    )
}

fn endpoint_scope<'a>(
    resource: &'a StoredResource,
    snapshot: &SnapshotManifest<'_, '_>,
) -> NetworkScopeEvidence<'a> {
    let end_ms = snapshot.finished_at_ms.max(0) as u64;
    let start_ms = end_ms.saturating_sub(2_592_000_000);
    NetworkScopeEvidence {
        account: resource.key.account.as_str(),
        region: resource.key.region.as_str(),
        subject: resource.key.id.as_str(),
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

fn manifest(end: i64) -> SnapshotManifest<'static, 'static> {
    SnapshotManifest {
        major: 1,
        identity: SnapshotIdentity {
            partition: Partition::Aws,
            catalog_digest: &[0; 32],
        },
        finished_at_ms: end,
        frames: &[],
    }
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

fn price(
    micro_usd: &str,
) -> Result<inventory_assessment::waste::wnetwork05::PriceQuote, Box<dyn std::error::Error>> {
    let region = Region::parse("us-east-1")?;
    let offer = serde_json::json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T00:00:00Z",
        "products": {"EP": {"sku": "EP", "attributes": {
            "regionCode": "us-east-1", "servicecode": "AmazonVPC"
        }}},
        "terms": {"OnDemand": {"EP": {"EP.T": {
            "sku": "EP", "offerTermCode": "T",
            "effectiveDate": "2025-01-01T00:00:00Z", "termAttributes": {},
            "priceDimensions": {"EP.T.rate": {
                "rateCode": "EP.T.rate", "description": "endpoint", "unit": "Hrs",
                "beginRange": "0", "endRange": "Inf", "appliesTo": [],
                "pricePerUnit": {"USD": micro_usd}
            }}
        }}}}
    })
    .to_string();
    let index = ingest_offer_file(Partition::Aws, region.clone(), offer.as_bytes())?;
    let dims = [("regionCode", "us-east-1"), ("servicecode", "AmazonVPC")];
    let missing = [("regionCode", "us-east-1"), ("servicecode", "AmazonEC2")];
    let components = [
        spec(
            NetworkingComponent::PublicIpv4,
            "MISSING",
            "AmazonEC2",
            &missing,
            "missing",
        ),
        spec(
            NetworkingComponent::NatGateway,
            "MISSING",
            "AmazonNAT",
            &missing,
            "missing",
        ),
        spec(
            NetworkingComponent::VpcEndpoint,
            "EP",
            "AmazonVPC",
            &dims,
            "EP.T.rate",
        ),
        spec(
            NetworkingComponent::LoadBalancer,
            "MISSING",
            "AWSAppELB",
            &missing,
            "missing",
        ),
    ];
    let query = NetworkingFixedQuery {
        partition: Partition::Aws,
        region: &region,
        currency: Currency::USD,
        at: PriceInstant::parse("2025-06-01T00:00:00Z")?,
        components,
    };
    let resource = [NetworkingResource {
        component: NetworkingComponent::VpcEndpoint,
        hours: DecimalScaled::parse("2")?,
        shared_address: None,
    }];
    let pricing = price_networking_fixed(&index, query, &resource, None, None)?;
    let charge = pricing
        .charges()
        .iter()
        .find_map(|item| match item {
            ComponentCharge::Priced(charge)
                if charge.component() == NetworkingComponent::VpcEndpoint =>
            {
                Some(*charge)
            }
            _ => None,
        })
        .ok_or("missing endpoint charge")?;
    Ok(
        inventory_assessment::waste::wnetwork05::PriceQuote::from_p06(
            PolicyId::OrphanedInterfaceEndpoint,
            charge,
            &index,
            query,
        )?,
    )
}

fn input<'resource, 'snapshot>(
    policy: PolicyId,
    resource: &'resource StoredResource,
    snapshot: &'snapshot SnapshotManifest<'static, 'static>,
    price: Option<inventory_assessment::waste::wnetwork05::PriceQuote>,
) -> Result<NetworkInventoryInput<'resource, 'snapshot, 'static, 'static>, Box<dyn std::error::Error>>
{
    let fields = match policy {
        PolicyId::UnassociatedIpamAllocationCost => NetworkEvidenceFields::IpamAllocation {
            resource_id: FieldId::new(1)?,
            cidr: FieldId::new(2)?,
        },
        PolicyId::OrphanedInterfaceEndpoint => NetworkEvidenceFields::InterfaceEndpoint {
            endpoint_type: FieldId::new(3)?,
            state: FieldId::new(4)?,
            network_interface_ids: FieldId::new(5)?,
        },
    };
    Ok(NetworkInventoryInput {
        id: policy,
        resource,
        snapshot,
        fields,
        options: NetworkAssessmentOptions {
            inventory_scope: Some(inventory_core::inventory::ScopeOutcome::Complete),
            endpoint_scope: (policy == PolicyId::OrphanedInterfaceEndpoint)
                .then_some(endpoint_scope(resource, snapshot)),
            prices: EndpointPriceComponents::hourly(
                (policy == PolicyId::OrphanedInterfaceEndpoint)
                    .then_some(price)
                    .flatten(),
            ),
            protected: false,
            retention_blocks_cleanup: false,
            active_counterexample: false,
        },
    })
}

#[test]
fn public_ipam_consumer_repeats_rejects_and_recovers_without_pricing()
-> Result<(), Box<dyn std::error::Error>> {
    let snapshot = manifest(END);
    let valid = ipam(
        END - LOOKBACK - HOUR,
        Some(Value::Null),
        Some("10.0.0.0/24"),
    )?;
    let accepted = input(
        PolicyId::UnassociatedIpamAllocationCost,
        &valid,
        &snapshot,
        None,
    )?;
    let first = assess_inventory_report(&[accepted])?;
    assert!(matches!(first.items(), [Assessment::Match {
        id: PolicyId::UnassociatedIpamAllocationCost,
        evidence,
        decision: CostDecision::Unpriced { reason: UnpricedReason::MissingPrice },
        remediation: Some(Remediation::ReviewAndReleaseIpamAllocation),
    }] if evidence.quantity.value() == 256 && evidence.hours == 721 && evidence.resource_identity == Some(("123456789012", "us-east-1", "ipam-allocation-1"))));
    assert_eq!(first.priced_total_micro_usd(), 0);
    assert_eq!(assess_inventory_report(&[accepted])?, first);

    let associated = ipam(
        END - LOOKBACK - HOUR,
        Some(Value::Text("vpc-1".into())),
        Some("10.0.0.0/24"),
    )?;
    let rejected = assess_inventory_report(&[input(
        PolicyId::UnassociatedIpamAllocationCost,
        &associated,
        &snapshot,
        None,
    )?])?;
    assert!(matches!(
        rejected.items(),
        [Assessment::NoMatch {
            id: PolicyId::UnassociatedIpamAllocationCost,
            reason: NoMatchReason::ActiveCounterexample,
        }]
    ));
    assert_eq!(rejected.priced_total_micro_usd(), 0);
    let adverse_after_success = assess_inventory_report(&[
        accepted,
        input(
            PolicyId::UnassociatedIpamAllocationCost,
            &associated,
            &snapshot,
            None,
        )?,
    ])?;
    assert!(matches!(
        adverse_after_success.items(),
        [Assessment::NoMatch {
            id: PolicyId::UnassociatedIpamAllocationCost,
            reason: NoMatchReason::ActiveCounterexample,
        }]
    ));
    assert_eq!(adverse_after_success.priced_total_micro_usd(), 0);
    let recovered = assess_inventory_report(&[accepted])?;
    assert_eq!(recovered, first);

    let missing_signal = ipam(END - LOOKBACK - HOUR, None, Some("10.0.0.0/24"))?;
    let unknown = assess_inventory_report(&[input(
        PolicyId::UnassociatedIpamAllocationCost,
        &missing_signal,
        &snapshot,
        None,
    )?])?;
    assert!(matches!(
        unknown.items(),
        [Assessment::Unknown {
            id: PolicyId::UnassociatedIpamAllocationCost,
            reason: UnknownReason::MissingSignalField,
        }]
    ));
    assert_eq!(unknown.priced_total_micro_usd(), 0);
    let missing_cidr = ipam(END - LOOKBACK - HOUR, Some(Value::Null), None)?;
    let unknown_quantity = assess_inventory_report(&[input(
        PolicyId::UnassociatedIpamAllocationCost,
        &missing_cidr,
        &snapshot,
        None,
    )?])?;
    assert!(matches!(
        unknown_quantity.items(),
        [Assessment::Unknown {
            id: PolicyId::UnassociatedIpamAllocationCost,
            reason: UnknownReason::MissingQuantity,
        }]
    ));
    assert_eq!(unknown_quantity.priced_total_micro_usd(), 0);

    let incomplete = NetworkInventoryInput {
        options: NetworkAssessmentOptions {
            inventory_scope: Some(inventory_core::inventory::ScopeOutcome::Partial),
            endpoint_scope: None,
            ..accepted.options
        },
        ..accepted
    };
    let unknown_scope = assess_inventory_report(&[incomplete])?;
    assert!(matches!(
        unknown_scope.items(),
        [Assessment::Unknown {
            id: PolicyId::UnassociatedIpamAllocationCost,
            reason: UnknownReason::IncompleteDependencyScope,
        }]
    ));
    assert_eq!(unknown_scope.priced_total_micro_usd(), 0);
    let duplicate = assess_inventory_report(&[accepted, accepted])?;
    assert_eq!(duplicate.items().len(), 1);
    assert_eq!(duplicate.priced_total_micro_usd(), 0);
    let retained = NetworkInventoryInput {
        options: NetworkAssessmentOptions {
            retention_blocks_cleanup: true,
            ..accepted.options
        },
        ..accepted
    };
    let retained_report = assess_inventory_report(&[retained])?;
    assert!(matches!(
        retained_report.items(),
        [Assessment::Match {
            id: PolicyId::UnassociatedIpamAllocationCost,
            decision: CostDecision::Excluded {
                reason: inventory_assessment::waste::wnetwork05::ExclusionReason::Retention
            },
            remediation: None,
            ..
        }]
    ));
    assert_eq!(retained_report.priced_total_micro_usd(), 0);
    assert_eq!(assess_inventory_report(&[accepted])?, first);

    let protected = NetworkInventoryInput {
        options: NetworkAssessmentOptions {
            protected: true,
            ..accepted.options
        },
        ..accepted
    };
    let protected_report = assess_inventory_report(&[protected])?;
    assert!(matches!(protected_report.items(), [Assessment::Match {
        id: PolicyId::UnassociatedIpamAllocationCost,
        decision: CostDecision::Excluded { reason: inventory_assessment::waste::wnetwork05::ExclusionReason::Protected },
        remediation: None,
        evidence,
    }] if evidence.quantity.value() == 256 && evidence.hours == 721 && evidence.resource_identity == Some(("123456789012", "us-east-1", "ipam-allocation-1"))));
    assert_eq!(protected_report.priced_total_micro_usd(), 0);
    assert_eq!(assess_inventory_report(&[accepted])?, first);
    Ok(())
}

#[test]
fn public_endpoint_consumer_proves_threshold_and_rejects_then_recovers()
-> Result<(), Box<dyn std::error::Error>> {
    let snapshot = manifest(END);
    let valid = endpoint("vpce-1", END - HOUR, &[])?;
    let accepted = input(
        PolicyId::OrphanedInterfaceEndpoint,
        &valid,
        &snapshot,
        Some(price("1.0")?),
    )?;
    let first = assess_inventory_report(&[accepted])?;
    assert!(matches!(first.items(), [Assessment::Match {
        id: PolicyId::OrphanedInterfaceEndpoint,
        evidence,
        decision: CostDecision::Priced { amount_micro_usd: 1_000_000 },
        remediation: Some(Remediation::ReviewAndDeleteOrphanedEndpoint),
    }] if evidence.hours == 1 && evidence.quantity.value() == 1 && evidence.resource_identity == Some(("123456789012", "us-east-1", "vpce-1"))));
    assert_eq!(first.priced_total_micro_usd(), 1_000_000);
    assert_eq!(assess_inventory_report(&[accepted])?, first);

    let below = input(
        PolicyId::OrphanedInterfaceEndpoint,
        &valid,
        &snapshot,
        Some(price("0.999999")?),
    )?;
    assert!(matches!(
        assess_inventory_report(&[below])?.items(),
        [Assessment::NoMatch {
            id: PolicyId::OrphanedInterfaceEndpoint,
            reason: NoMatchReason::BelowSavingsThreshold,
        }]
    ));
    let gateway = endpoint_with_type_and_state("vpce-gateway", END - HOUR, "gateway", "available")?;
    let gateway_report = assess_inventory_report(&[input(
        PolicyId::OrphanedInterfaceEndpoint,
        &gateway,
        &snapshot,
        Some(price("1.0")?),
    )?])?;
    assert!(matches!(
        gateway_report.items(),
        [Assessment::NoMatch {
            id: PolicyId::OrphanedInterfaceEndpoint,
            reason: NoMatchReason::EndpointNotInterface,
        }]
    ));
    assert_eq!(gateway_report.priced_total_micro_usd(), 0);

    let pending = endpoint_with_type_and_state("vpce-pending", END - HOUR, "Interface", "pending")?;
    let pending_report = assess_inventory_report(&[input(
        PolicyId::OrphanedInterfaceEndpoint,
        &pending,
        &snapshot,
        Some(price("1.0")?),
    )?])?;
    assert!(matches!(
        pending_report.items(),
        [Assessment::NoMatch {
            id: PolicyId::OrphanedInterfaceEndpoint,
            reason: NoMatchReason::EndpointNotAvailable,
        }]
    ));
    assert_eq!(pending_report.priced_total_micro_usd(), 0);

    let duplicate = assess_inventory_report(&[accepted, accepted])?;
    assert_eq!(duplicate.items().len(), 1);
    assert_eq!(duplicate.priced_total_micro_usd(), 1_000_000);

    let active = endpoint("vpce-1", END - HOUR, &["eni-1"])?;
    let rejected = assess_inventory_report(&[input(
        PolicyId::OrphanedInterfaceEndpoint,
        &active,
        &snapshot,
        Some(price("1.0")?),
    )?])?;
    assert!(matches!(
        rejected.items(),
        [Assessment::NoMatch {
            id: PolicyId::OrphanedInterfaceEndpoint,
            reason: NoMatchReason::ActiveCounterexample,
        }]
    ));
    assert_eq!(rejected.priced_total_micro_usd(), 0);
    let adverse_after_success = assess_inventory_report(&[
        accepted,
        input(
            PolicyId::OrphanedInterfaceEndpoint,
            &active,
            &snapshot,
            Some(price("1.0")?),
        )?,
    ])?;
    assert!(matches!(
        adverse_after_success.items(),
        [Assessment::NoMatch {
            id: PolicyId::OrphanedInterfaceEndpoint,
            reason: NoMatchReason::ActiveCounterexample,
        }]
    ));
    assert_eq!(adverse_after_success.priced_total_micro_usd(), 0);
    let recovered = assess_inventory_report(&[accepted])?;
    assert_eq!(recovered, first);

    let missing_eni_list = resource(
        "AWS::EC2::VPCEndpoint",
        "vpce-1",
        END - HOUR,
        fields(&[
            (3, Value::Text("Interface".into())),
            (4, Value::Text("available".into())),
        ])?,
    )?;
    let missing_eni_list_report = assess_inventory_report(&[input(
        PolicyId::OrphanedInterfaceEndpoint,
        &missing_eni_list,
        &snapshot,
        Some(price("1.0")?),
    )?])?;
    assert!(matches!(
        missing_eni_list_report.items(),
        [Assessment::Unknown {
            id: PolicyId::OrphanedInterfaceEndpoint,
            reason: UnknownReason::MissingSignalField,
        }]
    ));
    assert_eq!(missing_eni_list_report.priced_total_micro_usd(), 0);
    let missing_eni_after_valid = assess_inventory_report(&[
        accepted,
        input(
            PolicyId::OrphanedInterfaceEndpoint,
            &missing_eni_list,
            &snapshot,
            Some(price("1.0")?),
        )?,
    ])?;
    assert_eq!(missing_eni_after_valid.priced_total_micro_usd(), 0);
    assert!(matches!(
        missing_eni_after_valid.items(),
        [Assessment::Unknown {
            id: PolicyId::OrphanedInterfaceEndpoint,
            ..
        }]
    ));
    let recovered_after_missing_eni = assess_inventory_report(&[accepted])?;
    assert_eq!(recovered_after_missing_eni, first);
    let missing_state = resource(
        "AWS::EC2::VPCEndpoint",
        "vpce-1",
        END - HOUR,
        fields(&[
            (3, Value::Text("Interface".into())),
            (5, Value::List(vec![])),
        ])?,
    )?;
    let unknown = assess_inventory_report(&[input(
        PolicyId::OrphanedInterfaceEndpoint,
        &missing_state,
        &snapshot,
        Some(price("1.0")?),
    )?])?;
    assert!(matches!(
        unknown.items(),
        [Assessment::Unknown {
            id: PolicyId::OrphanedInterfaceEndpoint,
            reason: UnknownReason::MissingSignalField,
        }]
    ));
    assert_eq!(unknown.priced_total_micro_usd(), 0);
    let incomplete = NetworkInventoryInput {
        options: NetworkAssessmentOptions {
            inventory_scope: Some(inventory_core::inventory::ScopeOutcome::Partial),
            endpoint_scope: None,
            ..accepted.options
        },
        ..accepted
    };
    assert!(matches!(
        assess_inventory_report(&[incomplete])?.items(),
        [Assessment::Unknown {
            id: PolicyId::OrphanedInterfaceEndpoint,
            reason: UnknownReason::IncompleteDependencyScope,
        }]
    ));
    let retained = NetworkInventoryInput {
        options: NetworkAssessmentOptions {
            retention_blocks_cleanup: true,
            ..accepted.options
        },
        ..accepted
    };
    let retained_report = assess_inventory_report(&[retained])?;
    assert!(matches!(
        retained_report.items(),
        [Assessment::Match {
            id: PolicyId::OrphanedInterfaceEndpoint,
            decision: CostDecision::Excluded {
                reason: inventory_assessment::waste::wnetwork05::ExclusionReason::Retention
            },
            remediation: None,
            ..
        }]
    ));
    assert_eq!(retained_report.priced_total_micro_usd(), 0);
    assert_eq!(assess_inventory_report(&[accepted])?, first);
    let protected = NetworkInventoryInput {
        options: NetworkAssessmentOptions {
            protected: true,
            ..accepted.options
        },
        ..accepted
    };
    let protected_report = assess_inventory_report(&[protected])?;
    assert!(matches!(
        protected_report.items(),
        [Assessment::Match {
            id: PolicyId::OrphanedInterfaceEndpoint,
            decision: CostDecision::Excluded {
                reason: inventory_assessment::waste::wnetwork05::ExclusionReason::Protected
            },
            remediation: None,
            ..
        }]
    ));
    assert_eq!(protected_report.priced_total_micro_usd(), 0);
    assert_eq!(assess_inventory_report(&[accepted])?, first);
    let unobserved = endpoint("vpce-unobserved", END, &[])?;
    assert!(matches!(
        assess_inventory_report(&[input(
            PolicyId::OrphanedInterfaceEndpoint,
            &unobserved,
            &snapshot,
            Some(price("1.0")?),
        )?]),
        Err(
            inventory_assessment::waste::wnetwork05::NetworkInventoryReportError::Evidence(
                inventory_assessment::waste::wnetwork05::EvidenceError::OrphanDurationNotProven
            )
        )
    ));
    Ok(())
}

#[test]
fn public_consumer_rejects_resource_regions_outside_snapshot_partition()
-> Result<(), Box<dyn std::error::Error>> {
    let mut snapshot = manifest(END);
    snapshot.identity.partition = Partition::AwsCn;
    let ipam = ipam(END - HOUR, Some(Value::Null), Some("10.0.0.0/24"))?;
    assert!(matches!(
        assess_inventory_report(&[input(
            PolicyId::UnassociatedIpamAllocationCost,
            &ipam,
            &snapshot,
            None,
        )?]),
        Err(
            inventory_assessment::waste::wnetwork05::NetworkInventoryReportError::Evidence(
                inventory_assessment::waste::wnetwork05::EvidenceError::InventoryScopeMismatch
            )
        )
    ));
    let endpoint = endpoint("vpce-1", END - HOUR, &[])?;
    assert!(matches!(
        assess_inventory_report(&[input(
            PolicyId::OrphanedInterfaceEndpoint,
            &endpoint,
            &snapshot,
            Some(price("1.0")?),
        )?]),
        Err(
            inventory_assessment::waste::wnetwork05::NetworkInventoryReportError::Evidence(
                inventory_assessment::waste::wnetwork05::EvidenceError::InventoryScopeMismatch
            )
        )
    ));
    Ok(())
}

#[test]
fn ipam_allocation_requires_more_than_lookback_duration() -> Result<(), Box<dyn std::error::Error>>
{
    let snapshot = manifest(END);
    for last_changed in [END - HOUR, END - LOOKBACK] {
        let young = ipam(last_changed, Some(Value::Null), Some("10.0.0.0/24"))?;
        assert!(matches!(
            assess_inventory_report(&[input(
                PolicyId::UnassociatedIpamAllocationCost,
                &young,
                &snapshot,
                None,
            )?]),
            Err(
                inventory_assessment::waste::wnetwork05::NetworkInventoryReportError::Evidence(
                    inventory_assessment::waste::wnetwork05::EvidenceError::OrphanDurationNotProven
                )
            )
        ));
    }
    let proven = ipam(
        END - LOOKBACK - HOUR,
        Some(Value::Null),
        Some("10.0.0.0/24"),
    )?;
    let report = assess_inventory_report(&[input(
        PolicyId::UnassociatedIpamAllocationCost,
        &proven,
        &snapshot,
        None,
    )?])?;
    assert!(matches!(report.items(), [Assessment::Match {
        id: PolicyId::UnassociatedIpamAllocationCost,
        evidence,
        decision: CostDecision::Unpriced { reason: UnpricedReason::MissingPrice },
        remediation: Some(Remediation::ReviewAndReleaseIpamAllocation),
    }] if evidence.hours == 721));
    Ok(())
}
