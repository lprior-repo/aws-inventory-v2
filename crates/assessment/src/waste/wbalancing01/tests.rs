use super::core;
use super::core::assess_batch_by;
use super::*;
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    FindingLog, ObservationKey, ReasonCode, ResourceScope,
};
use crate::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use crate::ops::networking_cost::{AddressOwnership, NetworkingCostError, NetworkingEvidence};
use crate::prices::p01::DecimalScaled;
use crate::prices::p02::{OfferListError, PriceIndex, PriceInstant, ingest_offer_file};
use crate::prices::p06::{
    ComponentRateSpec, NetworkingComponent, NetworkingPriceError, NetworkingResource,
};
use crate::prices::quote::ItemRateError;
use crate::report::csv::savings::BillingPeriod;
use crate::report::redaction::{RedactionPolicy, share_view};
use inventory_core::inventory::{
    AccountId, Kind as InventoryKind, Region, ResourceId, ResourceKey,
};
use inventory_fleet_core::Partition;
use proptest::prelude::*;
use proptest::test_runner::RngSeed;
use std::vec;
use std::vec::Vec;

const SUBJECT: u64 = 41;
const OTHER_SUBJECT: u64 = 42;
const SOURCE: &[u8] = b"inventory://finding";
const OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-12-19T00:00:00Z","products":{"LB-SKU":{"sku":"LB-SKU","attributes":{"regionCode":"us-east-1","servicecode":"AWSAppELB"}}},"terms":{"OnDemand":{"LB-SKU":{"LB-SKU.T1":{"sku":"LB-SKU","offerTermCode":"T1","effectiveDate":"2026-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"LB-SKU.T1.SharedRate":{"rateCode":"LB-SKU.T1.SharedRate","description":"load balancer hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"2"}}}}}}}}"#;
const REQUEST_OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-12-19T00:00:00Z","products":{"LB-SKU":{"sku":"LB-SKU","attributes":{"regionCode":"us-east-1","servicecode":"AWSAppELB"}}},"terms":{"OnDemand":{"LB-SKU":{"LB-SKU.T1":{"sku":"LB-SKU","offerTermCode":"T1","effectiveDate":"2026-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"LB-SKU.T1.SharedRate":{"rateCode":"LB-SKU.T1.SharedRate","description":"load balancer requests","unit":"Requests","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"2"}}}}}}}}"#;
const CUTOVER_OFFER_ONE: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-12-22T00:00:00Z","products":{"LB-SKU":{"sku":"LB-SKU","attributes":{"regionCode":"us-east-1","servicecode":"AWSAppELB"}}},"terms":{"OnDemand":{"LB-SKU":{"LB-SKU.T1":{"sku":"LB-SKU","offerTermCode":"T1","effectiveDate":"2026-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"LB-SKU.T1.SharedRate":{"rateCode":"LB-SKU.T1.SharedRate","description":"load balancer hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"2"}}}},"LB-SKU.T2":{"sku":"LB-SKU","offerTermCode":"T2","effectiveDate":"2026-12-20T12:00:00Z","termAttributes":{},"priceDimensions":{"LB-SKU.T2.SharedRate":{"rateCode":"LB-SKU.T2.SharedRate","description":"load balancer hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"3"}}}}}}}}"#;
const CUTOVER_OFFER_TWO: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-12-23T00:00:00Z","products":{"LB-SKU":{"sku":"LB-SKU","attributes":{"regionCode":"us-east-1","servicecode":"AWSAppELB"}}},"terms":{"OnDemand":{"LB-SKU":{"LB-SKU.T1":{"sku":"LB-SKU","offerTermCode":"T1","effectiveDate":"2026-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"LB-SKU.T1.SharedRate":{"rateCode":"LB-SKU.T1.SharedRate","description":"load balancer hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"4"}}}},"LB-SKU.T2":{"sku":"LB-SKU","offerTermCode":"T2","effectiveDate":"2026-12-21T12:00:00Z","termAttributes":{},"priceDimensions":{"LB-SKU.T2.SharedRate":{"rateCode":"LB-SKU.T2.SharedRate","description":"load balancer hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"5"}}}}}}}}"#;
const EC2_DIMENSIONS: &[(&str, &str)] =
    &[("regionCode", "us-east-1"), ("servicecode", "AmazonEC2")];
const NAT_DIMENSIONS: &[(&str, &str)] =
    &[("regionCode", "us-east-1"), ("servicecode", "AmazonNAT")];
const VPC_DIMENSIONS: &[(&str, &str)] =
    &[("regionCode", "us-east-1"), ("servicecode", "AmazonVPC")];
const LB_DIMENSIONS: &[(&str, &str)] = &[("regionCode", "us-east-1"), ("servicecode", "AWSAppELB")];

fn component_spec(
    component: NetworkingComponent,
    sku: &'static str,
    service_code: &'static str,
    dimensions: &'static [(&'static str, &'static str)],
    dimension_code: &'static str,
) -> ComponentRateSpec<'static> {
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

struct PricingFixture {
    index: PriceIndex,
    resource: ResourceKey,
    specs: [ComponentRateSpec<'static>; 4],
    resources: [NetworkingResource<'static>; 1],
}

impl PricingFixture {
    fn new() -> Result<Self, Box<dyn std::error::Error>> {
        Self::try_with_offer(OFFER)
    }

    fn with_offer(offer: &[u8]) -> Result<Self, Box<dyn std::error::Error>> {
        Self::try_with_offer(offer)
    }

    fn try_with_offer(offer: &[u8]) -> Result<Self, Box<dyn std::error::Error>> {
        Self::try_with_index_region(offer, "us-east-1")
    }

    fn with_index_region(
        offer: &[u8],
        index_region: &str,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        Self::try_with_index_region(offer, index_region)
    }

    fn try_with_index_region(
        offer: &[u8],
        index_region: &str,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        Ok(Self {
            index: ingest_offer_file(Partition::Aws, Region::parse(index_region)?, offer)?,
            resource: ResourceKey {
                account: AccountId::parse("123456789012")?,
                region: Region::parse("us-east-1")?,
                kind: InventoryKind::parse("AWS::ElasticLoadBalancingV2::LoadBalancer")?,
                id: ResourceId::parse(
                    "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/app/net-prod/123",
                )?,
            },
            specs: [
                component_spec(
                    NetworkingComponent::PublicIpv4,
                    "MISSING",
                    "AmazonEC2",
                    EC2_DIMENSIONS,
                    "MISSING",
                ),
                component_spec(
                    NetworkingComponent::NatGateway,
                    "MISSING",
                    "AmazonNAT",
                    NAT_DIMENSIONS,
                    "MISSING",
                ),
                component_spec(
                    NetworkingComponent::VpcEndpoint,
                    "MISSING",
                    "AmazonVPC",
                    VPC_DIMENSIONS,
                    "MISSING",
                ),
                component_spec(
                    NetworkingComponent::LoadBalancer,
                    "LB-SKU",
                    "AWSAppELB",
                    LB_DIMENSIONS,
                    "LB-SKU.T1.SharedRate",
                ),
            ],
            resources: [NetworkingResource {
                component: NetworkingComponent::LoadBalancer,
                hours: DecimalScaled::from_scaled(3 * core::MONEY_SCALE),
                shared_address: None,
            }],
        })
    }

    fn evidence_at(&self, at: &str) -> Result<NetworkingEvidence<'_>, OfferListError> {
        Ok(NetworkingEvidence {
            resource: &self.resource,
            resources: &self.resources,
            components: &self.specs,
            bytes_spec: None,
            variable_bytes: None,
            ownership: AddressOwnership::Unattested,
            at: PriceInstant::parse(at)?,
        })
    }

    fn with_load_balancer_rate_code(
        mut self,
        dimension_code: &'static str,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let spec = self
            .specs
            .iter_mut()
            .find(|spec| spec.component == NetworkingComponent::LoadBalancer)
            .ok_or_else(|| std::io::Error::other("load balancer rate fixture is missing"))?;
        spec.dimension_code = dimension_code;
        Ok(self)
    }

    fn evidence(&self) -> Result<NetworkingEvidence<'_>, OfferListError> {
        self.evidence_at("2026-12-19T00:00:00Z")
    }

    fn try_price_at<'a>(
        &'a self,
        observed: &Observation<ObservationKey>,
        original: &Finding,
        view: &AssessmentView<'_>,
        log: &FindingLog,
        evidence: NetworkingEvidence<'a>,
    ) -> Result<ScopedPrice<'a, 'a>, PricingAdapterError> {
        proven_price(
            observed,
            original,
            &self.resource,
            view,
            log,
            &self.index,
            evidence,
        )
    }

    fn price_at<'a>(
        &'a self,
        observed: &Observation<ObservationKey>,
        original: &Finding,
        view: &AssessmentView<'_>,
        log: &FindingLog,
        at: &str,
    ) -> Result<ScopedPrice<'a, 'a>, Box<dyn std::error::Error>> {
        self.try_price_at(observed, original, view, log, self.evidence_at(at)?)
            .map_err(Into::into)
    }

    fn price<'a>(
        &'a self,
        observed: &Observation<ObservationKey>,
        original: &Finding,
        view: &AssessmentView<'_>,
        log: &FindingLog,
    ) -> Result<ScopedPrice<'a, 'a>, PricingAdapterError> {
        let evidence = self.evidence().expect("fixture timestamp is valid");
        self.try_price_at(observed, original, view, log, evidence)
    }
}

fn interval() -> Interval {
    Interval {
        start_ms: 0,
        end_ms: core::LOOKBACK_MS,
        complete: true,
    }
}

fn item_at<S>(items: &[Item<S>], index: usize) -> Result<&Item<S>, std::io::Error> {
    items
        .get(index)
        .ok_or_else(|| std::io::Error::other("expected batch item is missing"))
}

fn required_interval(observation: &Observation<u64>) -> Interval {
    let interval = observation.interval;
    assert!(
        interval.is_some(),
        "price fixture requires an observed interval"
    );
    match interval {
        Some(present_interval) => present_interval,
        None => Interval {
            start_ms: 0,
            end_ms: 0,
            complete: false,
        },
    }
}

fn provenance(value: u64) -> Provenance {
    Provenance {
        evidence_id: value,
        scope_digest: value + 1,
        observation_digest: value + 2,
    }
}
fn observation<S>(id: CheckId, subject: S) -> Observation<S> {
    let policy = id.policy().core;
    Observation {
        id,
        subject,
        kind: policy.kind,
        source: Some(policy.source),
        dependency_source: Some(policy.dependency_source),
        provenance: Some(provenance(7)),
        interval: Some(interval()),
        scope: EvidenceScope::Complete,
        signal: Some(Signal {
            unit: policy.unit,
            count: 0,
        }),
        role_evidence: RoleEvidence::Applicable,
    }
}

fn deployed_observation(
    id: CheckId,
    finding: &Finding,
    resource: &ResourceKey,
) -> Result<Observation<ObservationKey>, ProducerError> {
    let load_balancer_arn =
        "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/app/net-prod/123";
    let groups = [TargetGroupEvidence {
        arn: "arn:aws:elasticloadbalancing:us-east-1:123456789012:targetgroup/net-prod/123",
        load_balancer_arn,
        registered_targets: Some(0),
    }];
    let listeners: [ListenerEvidence<'_>; 0] = [];
    let deployed = DeployedBalancerEvidence {
        load_balancer_arn,
        load_balancer_observed: true,
        target_groups: Some(&groups),
        target_health_complete: true,
        listeners: Some(&listeners),
        listeners_complete: true,
        target_groups_interval: Some(interval()),
        target_health_interval: Some(interval()),
        load_balancer_interval: Some(interval()),
        listeners_interval: Some(interval()),
        target_groups_provenance: Some(provenance(7)),
        target_health_provenance: Some(provenance(7)),
        load_balancer_provenance: Some(provenance(7)),
        listeners_provenance: Some(provenance(7)),
        role_evidence: RoleEvidence::Applicable,
    };
    observation_from_deployed_evidence(id, finding, resource, &deployed)
}

fn price(observation: &Observation<u64>) -> Price<u64> {
    let interval = required_interval(observation);
    Price {
        id: observation.id,
        subject: observation.subject,
        interval,
        unit: PriceUnit::LoadBalancerHours,
        source: PriceSource::AwsPriceList,
        provenance: observation.provenance,
        quantity_scaled: 3 * core::MONEY_SCALE,
        rate_minor_per_scaled_hour: 2 * core::MONEY_SCALE,
        amount_minor: 6 * core::MONEY_SCALE,
    }
}

macro_rules! expected_assessment {
    ($observation:expr, $price:expr $(,)?) => {{
        let result = classify($observation, $price);
        assert!(
            matches!(result, Classification::Match(_)),
            "expected match: {result:?}"
        );
        match result {
            Classification::Match(assessment) => assessment,
            _ => unreachable!("the assertion above requires a matching classification"),
        }
    }};
}

fn assert_unknown(
    observation: Observation<u64>,
    expected: NotAssessedReason,
) -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(
        classify(observation, None),
        Classification::Unknown(expected)
    );
    let batch = assess_batch(&[observation], &[])?;
    assert_eq!(batch.items.len(), 1);
    let item = item_at(&batch.items, 0)?;
    assert_eq!(item.id(), observation.id);
    assert_eq!(item.amount_minor(), None);
    assert!(matches!(
        item,
        Item::Unknown { id, subject, reason }
            if *id == observation.id && *subject == observation.subject && *reason == expected
    ));
    Ok(())
}

fn assert_unpriced(
    observation: Observation<u64>,
    price: Price<u64>,
    expected: UnpricedReason,
) -> Result<(), Box<dyn std::error::Error>> {
    let result = expected_assessment!(observation, Some(price));
    assert_eq!(result.id, observation.id);
    assert_eq!(result.pricing, Pricing::Unpriced(expected));
    assert_eq!(result.decision, Decision::NotAssessed);
    let batch = assess_batch(&[observation], &[price])?;
    assert_eq!(batch.items.len(), 1);
    let item = item_at(&batch.items, 0)?;
    assert_eq!(item.amount_minor(), None);
    Ok(())
}

#[test]
fn table_driven_policies_have_distinct_stable_contracts() {
    assert_ne!(
        CheckId::LoadBalancerNoTargets.as_str(),
        CheckId::LoadBalancerEmptyListeners.as_str()
    );
    let first = CheckId::ALL.first().copied();
    let second = CheckId::ALL.get(1).copied();
    assert_eq!(first, Some(CheckId::LoadBalancerNoTargets));
    assert_eq!(second, Some(CheckId::LoadBalancerEmptyListeners));
    for id in CheckId::ALL {
        let policy = id.policy();
        assert_eq!(policy.core, id.core());
        assert_eq!(policy.core.kind, Kind::Elbv2LoadBalancer);
        assert_eq!(policy.core.threshold, 0);
        assert_eq!(policy.core.lookback_ms, core::LOOKBACK_MS);
        assert_eq!(
            policy.eligible_kind,
            "AWS::ElasticLoadBalancingV2::LoadBalancer"
        );
        assert_eq!(policy.aws_service, "Elastic Load Balancing v2");
        assert_eq!(
            policy.sources,
            [policy.core.source, policy.core.dependency_source]
        );
        match id {
            CheckId::LoadBalancerNoTargets => {
                assert_eq!(policy.core.source, AwsSource::DescribeTargetGroups);
                assert_eq!(
                    policy.core.dependency_source,
                    AwsSource::DescribeTargetHealth
                );
                assert_eq!(policy.units, "registered targets");
                assert_eq!(
                    policy.evidenced_signal,
                    "zero registered targets in the complete target-group scope"
                );
                assert_eq!(
                    policy.remediation_guidance,
                    "Review dependencies, then remove or repurpose the idle load balancer."
                );
            }
            CheckId::LoadBalancerEmptyListeners => {
                assert_eq!(policy.core.source, AwsSource::DescribeLoadBalancers);
                assert_eq!(policy.core.dependency_source, AwsSource::DescribeListeners);
                assert_eq!(policy.units, "listeners");
                assert_eq!(
                    policy.evidenced_signal,
                    "zero listeners in the complete listener-set scope"
                );
                assert_eq!(
                    policy.remediation_guidance,
                    "Review dependencies, then remove the idle load balancer or add intended listeners."
                );
            }
        }
        let expected_exclusions = match id {
            CheckId::LoadBalancerNoTargets => [Exclusion::Failover, Exclusion::WarmTarget],
            CheckId::LoadBalancerEmptyListeners => {
                [Exclusion::HealthCheckListener, Exclusion::SharedListener]
            }
        };
        assert_eq!(policy.exclusions, expected_exclusions);
    }
    assert_eq!(
        CheckId::LoadBalancerNoTargets.policy().core.unit,
        SignalUnit::RegisteredTargets
    );
    assert_eq!(
        CheckId::LoadBalancerEmptyListeners.policy().core.unit,
        SignalUnit::Listeners
    );
    assert_ne!(
        CheckId::LoadBalancerNoTargets.policy().remediation,
        CheckId::LoadBalancerEmptyListeners.policy().remediation
    );
}

#[test]
fn exact_deployed_record_limits_are_complete_for_both_policies()
-> Result<(), Box<dyn std::error::Error>> {
    let fixture = PricingFixture::new()?;
    let load_balancer_arn =
        "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/app/net-prod/123";
    let group_arns: Vec<String> = (0..MAX_DEPLOYED_RECORDS)
        .map(|index| {
            format!(
                "arn:aws:elasticloadbalancing:us-east-1:123456789012:targetgroup/group-{index}/12345678"
            )
        })
        .collect();
    let groups: Vec<TargetGroupEvidence<'_>> = group_arns
        .iter()
        .map(|arn| TargetGroupEvidence {
            arn,
            load_balancer_arn,
            registered_targets: Some(0),
        })
        .collect();
    let listener_arns: Vec<String> = (0..MAX_DEPLOYED_RECORDS)
        .map(|index| {
            format!(
                "arn:aws:elasticloadbalancing:us-east-1:123456789012:listener/app/net-prod/123/{index:016x}"
            )
        })
        .collect();
    let listeners: Vec<ListenerEvidence<'_>> = listener_arns
        .iter()
        .map(|arn| ListenerEvidence {
            arn,
            load_balancer_arn,
        })
        .collect();
    let deployed = DeployedBalancerEvidence {
        load_balancer_arn,
        load_balancer_observed: true,
        target_groups: Some(&groups),
        target_health_complete: true,
        listeners: Some(&listeners),
        listeners_complete: true,
        target_groups_interval: Some(interval()),
        target_health_interval: Some(interval()),
        load_balancer_interval: Some(interval()),
        listeners_interval: Some(interval()),
        target_groups_provenance: Some(provenance(7)),
        target_health_provenance: Some(provenance(7)),
        load_balancer_provenance: Some(provenance(7)),
        listeners_provenance: Some(provenance(7)),
        role_evidence: RoleEvidence::Applicable,
    };
    for id in CheckId::ALL {
        let finding = report_finding(id, &fixture.resource)?;
        let evidence = match id {
            CheckId::LoadBalancerNoTargets => DeployedBalancerEvidence {
                target_groups: Some(&groups),
                ..deployed
            },
            CheckId::LoadBalancerEmptyListeners => DeployedBalancerEvidence {
                listeners: Some(&listeners),
                ..deployed
            },
        };
        let observation =
            observation_from_deployed_evidence(id, &finding, &fixture.resource, &evidence)?;
        assert_eq!(observation.scope, EvidenceScope::Complete);
        assert_eq!(
            observation.signal,
            Some(Signal {
                unit: id.policy().core.unit,
                count: if id == CheckId::LoadBalancerEmptyListeners {
                    MAX_DEPLOYED_RECORDS as i128
                } else {
                    0
                },
            }),
        );
    }
    Ok(())
}

#[test]
fn malformed_load_balancer_arns_are_rejected_even_when_resource_id_matches()
-> Result<(), Box<dyn std::error::Error>> {
    let fixture = PricingFixture::new()?;
    for arn in [
        "arn::elasticloadbalancing:us-east-1:123456789012:loadbalancer/app/net-prod/123",
        "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/bogus/net-prod/123",
        "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/app//123",
        "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/app/net-prod/",
        "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/app/net-prod/123:extra",
    ] {
        let resource = ResourceKey {
            id: ResourceId::parse(arn)?,
            ..fixture.resource.clone()
        };
        let finding = report_finding(CheckId::LoadBalancerNoTargets, &resource)?;
        let deployed = DeployedBalancerEvidence {
            load_balancer_arn: arn,
            ..report_deployed_evidence()
        };
        assert_eq!(
            observation_from_deployed_evidence(
                CheckId::LoadBalancerNoTargets,
                &finding,
                &resource,
                &deployed
            ),
            Err(ProducerError::ResourceMismatch),
        );
    }
    Ok(())
}
#[test]
fn oversized_deployed_record_scopes_are_unknown_for_both_policies()
-> Result<(), Box<dyn std::error::Error>> {
    let fixture = PricingFixture::new()?;
    let load_balancer_arn =
        "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/app/net-prod/123";
    let group_arns: Vec<String> = (0..=MAX_DEPLOYED_RECORDS)
        .map(|index| {
            format!(
                "arn:aws:elasticloadbalancing:us-east-1:123456789012:targetgroup/group-{index}/12345678"
            )
        })
        .collect();
    let groups: Vec<TargetGroupEvidence<'_>> = group_arns
        .iter()
        .map(|arn| TargetGroupEvidence {
            arn,
            load_balancer_arn,
            registered_targets: Some(0),
        })
        .collect();
    let listener_arns: Vec<String> = (0..=MAX_DEPLOYED_RECORDS)
        .map(|index| {
            format!(
                "arn:aws:elasticloadbalancing:us-east-1:123456789012:listener/app/net-prod/123/{index:016x}"
            )
        })
        .collect();
    let listeners: Vec<ListenerEvidence<'_>> = listener_arns
        .iter()
        .map(|arn| ListenerEvidence {
            arn,
            load_balancer_arn,
        })
        .collect();
    let deployed = DeployedBalancerEvidence {
        load_balancer_arn,
        load_balancer_observed: true,
        target_groups: Some(&groups),
        target_health_complete: true,
        listeners: Some(&listeners),
        listeners_complete: true,
        target_groups_interval: Some(interval()),
        target_health_interval: Some(interval()),
        load_balancer_interval: Some(interval()),
        listeners_interval: Some(interval()),
        target_groups_provenance: Some(provenance(7)),
        target_health_provenance: Some(provenance(7)),
        load_balancer_provenance: Some(provenance(7)),
        listeners_provenance: Some(provenance(7)),
        role_evidence: RoleEvidence::Applicable,
    };

    for id in CheckId::ALL {
        let finding = report_finding(id, &fixture.resource)?;
        let policy_deployed = match id {
            CheckId::LoadBalancerNoTargets => DeployedBalancerEvidence {
                target_groups: Some(&groups),
                ..deployed
            },
            CheckId::LoadBalancerEmptyListeners => DeployedBalancerEvidence {
                listeners: Some(&listeners),
                ..deployed
            },
        };
        let observation =
            observation_from_deployed_evidence(id, &finding, &fixture.resource, &policy_deployed)?;
        assert_eq!(observation.scope, EvidenceScope::Partial);
        assert_eq!(observation.signal, None);
        let batch = assess_deployed_batch(
            &[DeployedPolicyInput {
                id,
                finding: &finding,
                resource: &fixture.resource,
                evidence: &policy_deployed,
            }],
            &[],
        )?;
        assert!(matches!(
            batch.items.first(),
            Some(Item::Unknown {
                reason: NotAssessedReason::IncompleteScope,
                ..
            })
        ));
    }
    Ok(())
}

#[test]
fn deployed_evidence_requires_dependency_scope_and_paired_observation_window()
-> Result<(), Box<dyn std::error::Error>> {
    let fixture = PricingFixture::new()?;
    for id in CheckId::ALL {
        let finding = report_finding(id, &fixture.resource)?;
        let load_balancer_arn =
            "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/app/net-prod/123";
        let groups = [TargetGroupEvidence {
            arn: "arn:aws:elasticloadbalancing:us-east-1:123456789012:targetgroup/net-prod/123",
            load_balancer_arn,
            registered_targets: Some(0),
        }];
        let listeners: [ListenerEvidence<'_>; 0] = [];
        let deployed = DeployedBalancerEvidence {
            load_balancer_arn,
            load_balancer_observed: true,
            target_groups: Some(&groups),
            target_health_complete: true,
            listeners: Some(&listeners),
            listeners_complete: true,
            target_groups_interval: Some(interval()),
            target_health_interval: Some(interval()),
            load_balancer_interval: Some(interval()),
            listeners_interval: Some(interval()),
            target_groups_provenance: Some(provenance(7)),
            target_health_provenance: Some(provenance(7)),
            load_balancer_provenance: Some(provenance(7)),
            listeners_provenance: Some(provenance(7)),
            role_evidence: RoleEvidence::Applicable,
        };
        let wrong_id = match id {
            CheckId::LoadBalancerNoTargets => CheckId::LoadBalancerEmptyListeners,
            CheckId::LoadBalancerEmptyListeners => CheckId::LoadBalancerNoTargets,
        };
        assert_eq!(
            observation_from_deployed_evidence(wrong_id, &finding, &fixture.resource, &deployed),
            Err(ProducerError::FindingMismatch)
        );
        let other_finding = report_finding(wrong_id, &fixture.resource)?;
        assert_eq!(
            observation_from_deployed_evidence(id, &other_finding, &fixture.resource, &deployed),
            Err(ProducerError::FindingMismatch)
        );
        let other_resource = ResourceKey {
            kind: InventoryKind::parse("AWS::EC2::Instance")?,
            ..fixture.resource.clone()
        };
        let other_resource_finding = report_finding(id, &other_resource)?;
        assert_eq!(
            observation_from_deployed_evidence(
                id,
                &other_resource_finding,
                &other_resource,
                &deployed,
            ),
            Err(ProducerError::ResourceMismatch)
        );
        let mismatched_arn_resource = ResourceKey {
            id: ResourceId::parse(
                "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/app/net-other/456",
            )?,
            ..fixture.resource.clone()
        };
        let mismatched_arn_finding = report_finding(id, &mismatched_arn_resource)?;
        assert_eq!(
            observation_from_deployed_evidence(
                id,
                &mismatched_arn_finding,
                &mismatched_arn_resource,
                &deployed,
            ),
            Err(ProducerError::ResourceMismatch)
        );
        let mut adverse = deployed;
        match id {
            CheckId::LoadBalancerNoTargets => adverse.target_health_complete = false,
            CheckId::LoadBalancerEmptyListeners => adverse.listeners_complete = false,
        }
        let unknown =
            observation_from_deployed_evidence(id, &finding, &fixture.resource, &adverse)?;
        let observed =
            observation_from_deployed_evidence(id, &finding, &fixture.resource, &deployed)?;
        let view = report_view(&finding, &fixture.resource)?;
        let log = finding_log(&finding)?;
        let scoped = fixture.price(&observed, &finding, &view, &log)?;
        let absent_primary = match id {
            CheckId::LoadBalancerNoTargets => DeployedBalancerEvidence {
                target_groups: None,
                ..deployed
            },
            CheckId::LoadBalancerEmptyListeners => DeployedBalancerEvidence {
                load_balancer_observed: false,
                ..deployed
            },
        };
        let absent_observation =
            observation_from_deployed_evidence(id, &finding, &fixture.resource, &absent_primary)?;
        assert_eq!(absent_observation.source, None);
        assert_eq!(absent_observation.scope, EvidenceScope::Unknown);
        let absent_primary_batch = assess_deployed_batch(
            &[DeployedPolicyInput {
                id,
                finding: &finding,
                resource: &fixture.resource,
                evidence: &absent_primary,
            }],
            &[scoped.price()],
        )?;
        assert_eq!(absent_primary_batch.items.len(), 1);
        assert!(matches!(
            absent_primary_batch.items.first(),
            Some(Item::Unknown {
                id: item_id,
                subject,
                reason: NotAssessedReason::MissingSource,
            }) if *item_id == id && *subject == finding.observation_key()
        ));
        let price = scoped.price();
        let production_batch = assess_deployed_batch(
            &[DeployedPolicyInput {
                id,
                finding: &finding,
                resource: &fixture.resource,
                evidence: &deployed,
            }],
            &[price],
        )?;
        let oversized_inputs = vec![
            DeployedPolicyInput {
                id,
                finding: &finding,
                resource: &fixture.resource,
                evidence: &deployed,
            };
            MAX_OBSERVATIONS + 1
        ];
        assert!(matches!(
            assess_deployed_batch(&oversized_inputs, &[price]),
            Err(DeployedAssessmentError::TooManyObservations)
        ));
        assert_eq!(production_batch.items.len(), 1);
        assert!(matches!(
            production_batch.items.first(),
            Some(Item::Assessed(assessment)) if matches!(
                &**assessment,
                Assessment {
                    subject,
                    pricing: Pricing::Priced(Price { amount_minor, .. }),
                    decision: Decision::RemediationRecommended,
                    ..
                } if *subject == finding.observation_key() && *amount_minor == 6 * core::MONEY_SCALE
            )
        ));
        let rejected_batch = assess_deployed_batch(
            &[DeployedPolicyInput {
                id,
                finding: &finding,
                resource: &fixture.resource,
                evidence: &adverse,
            }],
            &[price],
        )?;
        assert_eq!(rejected_batch.items.len(), 1);
        assert!(matches!(
            rejected_batch.items.first(),
            Some(Item::Unknown {
                id: unknown_id,
                subject,
                reason: NotAssessedReason::MissingDependencySource,
            }) if *unknown_id == id && *subject == finding.observation_key()
        ));
        assert_ne!(unknown.scope, EvidenceScope::Complete);
        assert!(unknown.signal.is_none());
        let interval_missing = match id {
            CheckId::LoadBalancerNoTargets => DeployedBalancerEvidence {
                target_health_interval: None,
                ..deployed
            },
            CheckId::LoadBalancerEmptyListeners => DeployedBalancerEvidence {
                listeners_interval: None,
                ..deployed
            },
        };
        let incomplete =
            observation_from_deployed_evidence(id, &finding, &fixture.resource, &interval_missing)?;
        assert_eq!(incomplete.interval, None);
        let mismatched_window = match id {
            CheckId::LoadBalancerNoTargets => DeployedBalancerEvidence {
                target_health_interval: Some(Interval {
                    start_ms: interval().start_ms + 1,
                    ..interval()
                }),
                ..deployed
            },
            CheckId::LoadBalancerEmptyListeners => DeployedBalancerEvidence {
                listeners_interval: Some(Interval {
                    start_ms: interval().start_ms + 1,
                    ..interval()
                }),
                ..deployed
            },
        };
        let mismatch = observation_from_deployed_evidence(
            id,
            &finding,
            &fixture.resource,
            &mismatched_window,
        )?;
        assert_eq!(mismatch.interval, None);
        let mismatched_provenance = match id {
            CheckId::LoadBalancerNoTargets => DeployedBalancerEvidence {
                target_health_provenance: Some(provenance(99)),
                ..deployed
            },
            CheckId::LoadBalancerEmptyListeners => DeployedBalancerEvidence {
                listeners_provenance: Some(provenance(99)),
                ..deployed
            },
        };
        let provenance_mismatch = observation_from_deployed_evidence(
            id,
            &finding,
            &fixture.resource,
            &mismatched_provenance,
        )?;
        assert_eq!(provenance_mismatch.provenance, None);
        assert!(matches!(
            assess_deployed_batch(
                &[DeployedPolicyInput {
                    id,
                    finding: &finding,
                    resource: &fixture.resource,
                    evidence: &mismatched_provenance,
                }],
                &[price],
            )?
            .items
            .first(),
            Some(Item::Unknown {
                reason: NotAssessedReason::MissingProvenance,
                ..
            })
        ));
        let mismatch_batch = assess_deployed_batch(
            &[DeployedPolicyInput {
                id,
                finding: &finding,
                resource: &fixture.resource,
                evidence: &mismatched_window,
            }],
            &[price],
        )?;
        assert!(matches!(
            mismatch_batch.items.first(),
            Some(Item::Unknown {
                reason: NotAssessedReason::MissingInterval,
                ..
            })
        ));
        let active_group = [TargetGroupEvidence {
            arn: "arn:aws:elasticloadbalancing:us-east-1:123456789012:targetgroup/net-prod/active",
            load_balancer_arn,
            registered_targets: Some(1),
        }];
        let foreign_group = TargetGroupEvidence {
            arn: "arn:aws:elasticloadbalancing:us-east-1:123456789012:targetgroup/foreign/active",
            load_balancer_arn: "arn:aws:elasticloadbalancing:us-east-1:210987654321:loadbalancer/app/foreign/456",
            registered_targets: Some(50),
        };
        let foreign_listener = ListenerEvidence {
            arn: "arn:aws:elasticloadbalancing:us-east-1:210987654321:listener/app/foreign/456/active",
            load_balancer_arn: foreign_group.load_balancer_arn,
        };
        let active_listeners = [ListenerEvidence {
            arn: "arn:aws:elasticloadbalancing:us-east-1:123456789012:listener/app/net-prod/123/active",
            load_balancer_arn,
        }];
        let active_deployed = DeployedBalancerEvidence {
            target_groups: Some(&active_group),
            listeners: Some(&active_listeners),
            ..deployed
        };
        let active =
            observation_from_deployed_evidence(id, &finding, &fixture.resource, &active_deployed)?;
        let inner_active_group = active_group
            .first()
            .copied()
            .ok_or_else(|| std::io::Error::other("active group fixture is missing"))?;
        let active_listener = active_listeners
            .first()
            .copied()
            .ok_or_else(|| std::io::Error::other("active listener fixture is missing"))?;
        let mixed_groups = [inner_active_group, foreign_group];
        let mixed_listeners = [active_listener, foreign_listener];
        let mixed_deployed = DeployedBalancerEvidence {
            target_groups: Some(&mixed_groups),
            listeners: Some(&mixed_listeners),
            ..deployed
        };
        let mixed =
            observation_from_deployed_evidence(id, &finding, &fixture.resource, &mixed_deployed)?;
        assert!(matches!(mixed.signal, Some(signal) if signal.count == 1));
        assert_eq!(classify(mixed, None), Classification::NoMatch);
        let group = groups
            .first()
            .copied()
            .ok_or_else(|| std::io::Error::other("target group fixture is missing"))?;
        let duplicate_groups = [group, group];
        let duplicate_listeners = [
            ListenerEvidence {
                arn: "arn:aws:elasticloadbalancing:us-east-1:123456789012:listener/app/net-prod/123/duplicate",
                load_balancer_arn,
            },
            ListenerEvidence {
                arn: "arn:aws:elasticloadbalancing:us-east-1:123456789012:listener/app/net-prod/123/duplicate",
                load_balancer_arn,
            },
        ];
        let duplicate_finding = report_finding(id, &fixture.resource)?;
        let duplicate_deployed = DeployedBalancerEvidence {
            target_groups: Some(&duplicate_groups),
            listeners: Some(&duplicate_listeners),
            ..deployed
        };
        let duplicate = observation_from_deployed_evidence(
            id,
            &duplicate_finding,
            &fixture.resource,
            &duplicate_deployed,
        )?;
        assert_ne!(duplicate.scope, EvidenceScope::Complete);
        assert!(duplicate.signal.is_none());
        let malformed_group = [TargetGroupEvidence {
            arn: "arn:aws:elasticloadbalancing:us-east-1:123456789012:targetgroup//active",
            load_balancer_arn,
            registered_targets: Some(0),
        }];
        let unrelated_listener = [ListenerEvidence {
            arn: "arn:aws:elasticloadbalancing:us-east-1:123456789012:listener/app/net-other/456/unrelated",
            load_balancer_arn,
        }];
        let invalid_deployed = match id {
            CheckId::LoadBalancerNoTargets => DeployedBalancerEvidence {
                target_groups: Some(&malformed_group),
                ..deployed
            },
            CheckId::LoadBalancerEmptyListeners => DeployedBalancerEvidence {
                listeners: Some(&unrelated_listener),
                ..deployed
            },
        };
        let invalid =
            observation_from_deployed_evidence(id, &finding, &fixture.resource, &invalid_deployed)?;
        assert_eq!(invalid.scope, EvidenceScope::Partial);
        assert!(invalid.signal.is_none());
        assert_eq!(classify(active, None), Classification::NoMatch);
        assert!(
            assess_deployed_batch(
                &[DeployedPolicyInput {
                    id,
                    finding: &finding,
                    resource: &fixture.resource,
                    evidence: &active_deployed,
                }],
                &[],
            )?
            .items
            .is_empty()
        );
        assert_eq!(incomplete.interval, None);
        assert_eq!(
            classify(incomplete, None),
            Classification::Unknown(NotAssessedReason::MissingInterval)
        );
    }
    Ok(())
}

#[test]
fn deployed_examples_isolate_id_evidence_and_production_price()
-> Result<(), Box<dyn std::error::Error>> {
    for id in CheckId::ALL {
        let fixture = PricingFixture::new()?;
        let finding = report_finding(id, &fixture.resource)?;
        let view = report_view(&finding, &fixture.resource)?;
        let log = finding_log(&finding)?;
        let observed = deployed_observation(id, &finding, &fixture.resource)?;
        let scoped = fixture.price(&observed, &finding, &view, &log)?;
        let priced = scoped.price();
        assert_eq!(priced.amount_minor, 6 * core::MONEY_SCALE);
        assert_eq!(scoped.index().region().as_str(), "us-east-1");
        assert_eq!(scoped.rate().rate_code(), "LB-SKU.T1.SharedRate");
        assert_eq!(scoped.spec().service_code, "AWSAppELB");
        assert_eq!(scoped.spec().sku, "LB-SKU");
        assert_eq!(
            scoped.billed_quantity().scaled_units(),
            3 * core::MONEY_SCALE
        );
        assert_eq!(scoped.currency().code(), *b"USD");
        let result = expected_assessment!(observed, Some(priced));
        assert_eq!(result.id, id);
        assert_eq!(result.subject, finding.observation_key());
        assert_eq!(result.evidence, observed);
        assert_eq!(result.pricing, Pricing::Priced(priced));
        assert_eq!(result.decision, Decision::RemediationRecommended);
        match id {
            CheckId::LoadBalancerNoTargets => {
                assert_eq!(observed.source, Some(AwsSource::DescribeTargetGroups));
                assert_eq!(
                    observed.dependency_source,
                    Some(AwsSource::DescribeTargetHealth)
                );
            }
            CheckId::LoadBalancerEmptyListeners => {
                assert_eq!(observed.source, Some(AwsSource::DescribeLoadBalancers));
                assert_eq!(
                    observed.dependency_source,
                    Some(AwsSource::DescribeListeners)
                );
            }
        }

        let batch = assess_batch_by(&[observed], &[priced], compare_observation_keys)?;
        assert_eq!(batch.items, vec![Item::Assessed(Box::new(result))]);
        assert!(matches!(
            batch.items.first(),
            Some(Item::Assessed(assessment)) if matches!(
                &**assessment,
                Assessment {
                    pricing: Pricing::Priced(Price { amount_minor, .. }),
                    ..
                } if *amount_minor == 6 * core::MONEY_SCALE
            )
        ));

        let wrong_id = if id == CheckId::LoadBalancerNoTargets {
            CheckId::LoadBalancerEmptyListeners
        } else {
            CheckId::LoadBalancerNoTargets
        };
        let cross_id = expected_assessment!(
            observation(wrong_id, finding.observation_key()),
            Some(priced),
        );
        assert_eq!(cross_id.id, wrong_id);
        assert_eq!(
            cross_id.pricing,
            Pricing::Unpriced(UnpricedReason::CheckMismatch)
        );
        assert_eq!(cross_id.decision, Decision::NotAssessed);
    }
    Ok(())
}

#[test]
fn deployed_cutover_offers_select_the_rate_effective_at_the_observation_instant()
-> Result<(), Box<dyn std::error::Error>> {
    for id in CheckId::ALL {
        let fixture = PricingFixture::with_offer(CUTOVER_OFFER_ONE)?;
        let finding = report_finding(id, &fixture.resource)?;
        let view = report_view(&finding, &fixture.resource)?;
        let log = finding_log(&finding)?;
        let observed = observation(id, finding.observation_key());

        let before = fixture.price_at(&observed, &finding, &view, &log, "2026-12-20T11:59:59Z")?;
        assert_eq!(before.rate().term_type(), "OnDemand");
        assert_eq!(before.rate().offer_term_code(), "T1");
        assert_eq!(
            before.rate().effective_interval().starts_at(),
            PriceInstant::parse("2026-01-01T00:00:00Z")?
        );
        assert_eq!(
            before.index().publication_timestamp(),
            "2026-12-22T00:00:00Z"
        );
        assert_eq!(before.rate().amount().scaled_units(), 2 * core::MONEY_SCALE);
        assert_eq!(
            before.rate().amount().currency(),
            crate::prices::p01::Currency::USD
        );
        assert_eq!(before.price().amount_minor, 6 * core::MONEY_SCALE);
        assert_eq!(before.price().source, PriceSource::AwsPriceList);

        let post_cutover = PricingFixture::with_offer(CUTOVER_OFFER_ONE)?
            .with_load_balancer_rate_code("LB-SKU.T2.SharedRate")?;
        let cutover =
            post_cutover.price_at(&observed, &finding, &view, &log, "2026-12-20T12:00:00Z")?;
        assert_eq!(cutover.rate().offer_term_code(), "T2");
        assert_eq!(
            cutover.rate().effective_interval().starts_at(),
            PriceInstant::parse("2026-12-20T12:00:00Z")?
        );
        assert_eq!(
            cutover.rate().amount().scaled_units(),
            3 * core::MONEY_SCALE
        );
        assert_eq!(
            cutover.rate().amount().currency(),
            crate::prices::p01::Currency::USD
        );
        assert_eq!(cutover.price().amount_minor, 9 * core::MONEY_SCALE);
        assert_eq!(cutover.price().source, PriceSource::AwsPriceList);
        assert_eq!(
            cutover.index().publication_timestamp(),
            "2026-12-22T00:00:00Z"
        );

        assert_eq!(
            before.rate().effective_interval().ends_at(),
            Some(PriceInstant::parse("2026-12-20T12:00:00Z")?)
        );
        let after =
            post_cutover.price_at(&observed, &finding, &view, &log, "2026-12-20T12:00:01Z")?;
        assert_eq!(after.rate().amount().scaled_units(), 3 * core::MONEY_SCALE);
        assert_eq!(
            after.rate().amount().currency(),
            crate::prices::p01::Currency::USD
        );
        assert_eq!(after.price().amount_minor, 9 * core::MONEY_SCALE);
        assert_eq!(
            after.index().publication_timestamp(),
            "2026-12-22T00:00:00Z"
        );
        assert_eq!(after.price().source, PriceSource::AwsPriceList);
        assert_eq!(after.rate().offer_term_code(), "T2");

        assert!(matches!(
            fixture.try_price_at(
                &observed,
                &finding,
                &view,
                &log,
                fixture.evidence_at("2026-12-20T12:00:01Z")?,
            ),
            Err(PricingAdapterError::MissingLoadBalancerRate)
        ));

        let second_offer = PricingFixture::with_offer(CUTOVER_OFFER_TWO)?;
        let before_second_cutover =
            second_offer.price_at(&observed, &finding, &view, &log, "2026-12-21T11:59:59Z")?;
        assert_eq!(before_second_cutover.rate().offer_term_code(), "T1");
        assert_eq!(
            before_second_cutover
                .rate()
                .effective_interval()
                .starts_at(),
            PriceInstant::parse("2026-01-01T00:00:00Z")?
        );
        assert_eq!(
            before_second_cutover.index().publication_timestamp(),
            "2026-12-23T00:00:00Z"
        );
        assert_eq!(
            before_second_cutover.rate().amount().scaled_units(),
            4 * core::MONEY_SCALE
        );
        assert_eq!(
            before_second_cutover.price().amount_minor,
            12 * core::MONEY_SCALE
        );
        assert_eq!(
            before_second_cutover.price().source,
            PriceSource::AwsPriceList
        );

        assert_eq!(
            before_second_cutover.rate().effective_interval().ends_at(),
            Some(PriceInstant::parse("2026-12-21T12:00:00Z")?)
        );
        assert_eq!(
            before_second_cutover.rate().amount().currency(),
            crate::prices::p01::Currency::USD
        );
        let second_offer_post_cutover = PricingFixture::with_offer(CUTOVER_OFFER_TWO)?
            .with_load_balancer_rate_code("LB-SKU.T2.SharedRate")?;
        let second_cutover = second_offer_post_cutover.price_at(
            &observed,
            &finding,
            &view,
            &log,
            "2026-12-21T12:00:00Z",
        )?;
        assert_eq!(second_cutover.rate().offer_term_code(), "T2");
        assert_eq!(
            second_cutover.rate().effective_interval().starts_at(),
            PriceInstant::parse("2026-12-21T12:00:00Z")?
        );
        assert_eq!(
            second_cutover.rate().amount().scaled_units(),
            5 * core::MONEY_SCALE
        );
        assert_eq!(second_cutover.price().amount_minor, 15 * core::MONEY_SCALE);
        assert_eq!(second_cutover.price().source, PriceSource::AwsPriceList);
        assert_eq!(
            second_cutover.rate().amount().currency(),
            crate::prices::p01::Currency::USD
        );
        let recovered = second_offer_post_cutover.price_at(
            &observed,
            &finding,
            &view,
            &log,
            "2026-12-21T12:00:01Z",
        )?;
        assert_eq!(recovered.rate().offer_term_code(), "T2");
        assert_eq!(
            recovered.rate().effective_interval().starts_at(),
            PriceInstant::parse("2026-12-21T12:00:00Z")?
        );
        assert_eq!(
            recovered.index().publication_timestamp(),
            "2026-12-23T00:00:00Z"
        );
        assert_eq!(recovered.price(), second_cutover.price());
        assert_eq!(recovered.price().source, PriceSource::AwsPriceList);
        assert_eq!(
            recovered.rate().amount().currency(),
            crate::prices::p01::Currency::USD
        );
        let second_offer_before_its_cutover =
            second_offer.price_at(&observed, &finding, &view, &log, "2026-12-20T12:00:00Z")?;
        assert_eq!(
            second_offer_before_its_cutover.rate().offer_term_code(),
            "T1"
        );
        assert_eq!(
            second_offer_before_its_cutover
                .rate()
                .amount()
                .scaled_units(),
            4 * core::MONEY_SCALE
        );
        assert_eq!(
            second_offer_before_its_cutover
                .rate()
                .effective_interval()
                .starts_at(),
            PriceInstant::parse("2026-01-01T00:00:00Z")?
        );
        assert_eq!(
            second_offer_before_its_cutover.price().amount_minor,
            12 * core::MONEY_SCALE
        );
        assert_eq!(
            second_offer_before_its_cutover.rate().amount().currency(),
            crate::prices::p01::Currency::USD
        );
        assert_eq!(
            second_offer_before_its_cutover
                .rate()
                .effective_interval()
                .ends_at(),
            Some(PriceInstant::parse("2026-12-21T12:00:00Z")?)
        );
        assert!(matches!(
            fixture.try_price_at(
                &observed,
                &finding,
                &view,
                &log,
                fixture.evidence_at("2026-12-21T12:00:00Z")?,
            ),
            Err(PricingAdapterError::MissingLoadBalancerRate)
        ));
    }
    Ok(())
}

#[test]
fn missing_price_is_explicitly_unpriced_not_a_billing_claim()
-> Result<(), Box<dyn std::error::Error>> {
    for id in CheckId::ALL {
        let observed = observation(id, SUBJECT);
        let result = expected_assessment!(observed, None);
        assert_eq!(
            result.pricing,
            Pricing::Unpriced(UnpricedReason::MissingPrice)
        );
        assert_eq!(result.decision, Decision::NotAssessed);
        let batch = assess_batch(&[observed], &[])?;
        assert!(matches!(
            batch.items.first(),
            Some(Item::Assessed(assessment))
                if matches!(
                    &**assessment,
                    Assessment {
                        pricing: Pricing::Unpriced(UnpricedReason::MissingPrice),
                        decision: Decision::NotAssessed,
                        ..
                    }
                )
        ));
    }
    Ok(())
}

#[test]
fn removed_required_fields_are_unknown_immediately_after_success()
-> Result<(), Box<dyn std::error::Error>> {
    for id in CheckId::ALL {
        let valid = observation(id, SUBJECT);
        let valid_price = price(&valid);
        assert!(matches!(
            classify(valid, Some(valid_price)),
            Classification::Match(_)
        ));

        let mut cases = Vec::new();
        let mut changed = valid;
        changed.source = None;
        cases.push((changed, NotAssessedReason::MissingSource));
        let mut next_changed = valid;
        next_changed.dependency_source = None;
        cases.push((next_changed, NotAssessedReason::MissingDependencySource));
        let mut next_changed = valid;
        next_changed.provenance = None;
        cases.push((next_changed, NotAssessedReason::MissingProvenance));
        let mut next_changed = valid;
        next_changed.interval = None;
        cases.push((next_changed, NotAssessedReason::MissingInterval));
        let mut next_changed = valid;
        next_changed
            .interval
            .as_mut()
            .ok_or_else(|| std::io::Error::other("counterexample interval is missing"))?
            .complete = false;
        cases.push((next_changed, NotAssessedReason::IncompleteInterval));
        let mut next_changed = valid;
        next_changed.interval = Some(Interval {
            start_ms: 9,
            end_ms: 9,
            complete: true,
        });
        cases.push((next_changed, NotAssessedReason::InvalidInterval));
        let mut next_changed = valid;
        next_changed
            .interval
            .as_mut()
            .ok_or_else(|| std::io::Error::other("counterexample interval is missing"))?
            .end_ms -= 1;
        cases.push((next_changed, NotAssessedReason::InsufficientLookback));
        let mut next_changed = valid;
        next_changed.interval = Some(Interval {
            start_ms: 1,
            end_ms: 1 + core::LOOKBACK_MS,
            complete: true,
        });
        cases.push((next_changed, NotAssessedReason::InvalidInterval));
        let mut next_changed = valid;
        next_changed.interval = Some(Interval {
            start_ms: 0,
            end_ms: core::LOOKBACK_MS + 1,
            complete: true,
        });
        cases.push((next_changed, NotAssessedReason::InvalidInterval));
        let mut next_changed = valid;
        next_changed.scope = EvidenceScope::Partial;
        cases.push((next_changed, NotAssessedReason::IncompleteScope));
        let mut next_changed = valid;
        next_changed.scope = EvidenceScope::Unknown;
        cases.push((next_changed, NotAssessedReason::IncompleteScope));
        let mut next_changed = valid;
        next_changed.signal = None;
        cases.push((next_changed, NotAssessedReason::MissingSignal));
        let mut next_changed = valid;
        next_changed
            .signal
            .as_mut()
            .ok_or_else(|| std::io::Error::other("counterexample signal is missing"))?
            .count = -1;
        cases.push((next_changed, NotAssessedReason::InvalidSignal));

        for (current_changed, reason) in cases {
            assert_unknown(current_changed, reason)?;
        }
        assert!(matches!(
            classify(valid, Some(valid_price)),
            Classification::Match(_)
        ));
    }
    Ok(())
}

#[test]
fn active_counterexamples_never_match_or_publish() -> Result<(), Box<dyn std::error::Error>> {
    for id in CheckId::ALL {
        let valid = observation(id, SUBJECT);
        let mut cases = Vec::new();
        let mut changed = valid;
        changed
            .signal
            .as_mut()
            .ok_or_else(|| std::io::Error::other("counterexample signal is missing"))?
            .count = 1;
        cases.push(changed);
        let mut next_changed = valid;
        next_changed.kind = Kind::Other;
        cases.push(next_changed);
        let mut next_changed = valid;
        next_changed.source = Some(AwsSource::Other);
        cases.push(next_changed);
        let mut next_changed = valid;
        next_changed.dependency_source = Some(AwsSource::Other);
        cases.push(next_changed);
        let mut next_changed = valid;
        next_changed.source = valid.dependency_source;
        next_changed.dependency_source = valid.source;
        cases.push(next_changed);
        let mut next_changed = valid;
        next_changed
            .signal
            .as_mut()
            .ok_or_else(|| std::io::Error::other("counterexample signal is missing"))?
            .unit = if id == CheckId::LoadBalancerNoTargets {
            SignalUnit::Listeners
        } else {
            SignalUnit::RegisteredTargets
        };
        cases.push(next_changed);
        for current_changed in cases {
            assert_eq!(
                classify(current_changed, Some(price(&valid))),
                Classification::NoMatch
            );
            assert!(
                assess_batch(&[current_changed], &[price(&valid)])?
                    .items
                    .is_empty()
            );
        }
    }
    Ok(())
}

#[test]
fn exact_threshold_and_lookback_boundaries_are_deterministic()
-> Result<(), Box<dyn std::error::Error>> {
    for id in CheckId::ALL {
        let valid = observation(id, SUBJECT);
        let mut below = valid;
        below
            .signal
            .as_mut()
            .ok_or_else(|| std::io::Error::other("counterexample signal is missing"))?
            .count = -1;
        assert_eq!(
            classify(below, None),
            Classification::Unknown(NotAssessedReason::InvalidSignal)
        );
        assert!(matches!(classify(valid, None), Classification::Match(_)));
        let mut above = valid;
        above
            .signal
            .as_mut()
            .ok_or_else(|| std::io::Error::other("counterexample signal is missing"))?
            .count = 1;
        assert_eq!(classify(above, None), Classification::NoMatch);

        let mut short = valid;
        short
            .interval
            .as_mut()
            .ok_or_else(|| std::io::Error::other("counterexample interval is missing"))?
            .end_ms -= 1;
        assert_eq!(
            classify(short, None),
            Classification::Unknown(NotAssessedReason::InsufficientLookback)
        );
        assert!(matches!(classify(valid, None), Classification::Match(_)));
        let mut longer = valid;
        longer
            .interval
            .as_mut()
            .ok_or_else(|| std::io::Error::other("counterexample interval is missing"))?
            .end_ms += 1;
        assert_eq!(
            classify(longer, None),
            Classification::Unknown(NotAssessedReason::InvalidInterval)
        );
    }
    Ok(())
}

#[test]
fn price_join_rejects_every_unproven_binding() -> Result<(), Box<dyn std::error::Error>> {
    for id in CheckId::ALL {
        let observed = observation(id, SUBJECT);
        let valid = price(&observed);
        let mut cases = Vec::new();
        let mut changed = valid;
        changed.subject = OTHER_SUBJECT;
        cases.push((changed, UnpricedReason::SubjectMismatch));
        let mut next_changed = valid;
        next_changed.id = if id == CheckId::LoadBalancerNoTargets {
            CheckId::LoadBalancerEmptyListeners
        } else {
            CheckId::LoadBalancerNoTargets
        };
        cases.push((next_changed, UnpricedReason::CheckMismatch));
        let mut next_changed = valid;
        next_changed.interval.end_ms += 1;
        cases.push((next_changed, UnpricedReason::IntervalMismatch));
        let mut next_changed = valid;
        next_changed.unit = PriceUnit::Other;
        cases.push((next_changed, UnpricedReason::UnitMismatch));
        let mut next_changed = valid;
        next_changed.source = PriceSource::Unknown;
        cases.push((next_changed, UnpricedReason::UnknownSource));
        let mut next_changed = valid;
        next_changed.provenance = None;
        cases.push((next_changed, UnpricedReason::MissingProvenance));
        let mut next_changed = valid;
        next_changed.provenance = Some(provenance(99));
        cases.push((next_changed, UnpricedReason::ProvenanceMismatch));
        let mut next_changed = valid;
        next_changed.quantity_scaled = -1;
        cases.push((next_changed, UnpricedReason::InvalidQuantity));
        let mut next_changed = valid;
        next_changed.rate_minor_per_scaled_hour = -1;
        cases.push((next_changed, UnpricedReason::InvalidQuantity));
        let mut next_changed = valid;
        next_changed.amount_minor = -1;
        cases.push((next_changed, UnpricedReason::InvalidAmount));
        let mut next_changed = valid;
        next_changed.quantity_scaled = 18446744073709551616i128;
        next_changed.rate_minor_per_scaled_hour = 18446744073709551616i128;
        cases.push((next_changed, UnpricedReason::AmountOverflow));
        let mut next_changed = valid;
        next_changed.quantity_scaled = 1;
        next_changed.rate_minor_per_scaled_hour = 1;
        next_changed.amount_minor = 0;
        cases.push((next_changed, UnpricedReason::InexactAmount));
        let mut next_changed = valid;
        next_changed.amount_minor += core::MONEY_SCALE;
        cases.push((next_changed, UnpricedReason::AmountQuantityMismatch));
        for (current_changed, reason) in cases {
            assert_unpriced(observed, current_changed, reason)?;
        }
    }
    Ok(())
}

#[test]
fn credible_zero_is_distinct_from_unknown_and_no_match() {
    for id in CheckId::ALL {
        let observed = observation(id, SUBJECT);
        let mut zero = price(&observed);
        zero.quantity_scaled = 0;
        zero.amount_minor = 0;
        let result = expected_assessment!(observed, Some(zero));
        assert_eq!(result.decision, Decision::NoSavings);
        assert_eq!(result.pricing, Pricing::Priced(zero));
        assert_eq!(
            expected_assessment!(observed, None).decision,
            Decision::NotAssessed
        );
    }
}

#[test]
fn unknown_and_policy_mismatched_role_evidence_is_not_assessed() {
    for (id, role) in [
        (CheckId::LoadBalancerNoTargets, RoleEvidence::Unknown),
        (CheckId::LoadBalancerEmptyListeners, RoleEvidence::Unknown),
        (CheckId::LoadBalancerNoTargets, RoleEvidence::SharedListener),
        (
            CheckId::LoadBalancerEmptyListeners,
            RoleEvidence::WarmTarget,
        ),
    ] {
        let mut observed = observation(id, SUBJECT);
        observed.role_evidence = role;
        let expected = if role == RoleEvidence::Unknown {
            NotAssessedReason::UnknownRoleEvidence
        } else {
            NotAssessedReason::InvalidExclusion
        };
        assert_eq!(
            classify(observed, Some(price(&observed))),
            Classification::Unknown(expected)
        );
    }
}

#[test]
fn policy_roles_are_excluded_from_cleanup_recommendation() {
    for (id, roles) in [
        (
            CheckId::LoadBalancerNoTargets,
            [RoleEvidence::Failover, RoleEvidence::WarmTarget],
        ),
        (
            CheckId::LoadBalancerEmptyListeners,
            [
                RoleEvidence::HealthCheckListener,
                RoleEvidence::SharedListener,
            ],
        ),
    ] {
        for role in roles {
            assert_policy_role_excluded(id, role);
        }
    }
}

fn assert_policy_role_excluded(id: CheckId, role: RoleEvidence) {
    let mut observed = observation(id, SUBJECT);
    observed.role_evidence = role;
    let result = expected_assessment!(observed, Some(price(&observed)));
    let expected = match role {
        RoleEvidence::Failover => Decision::Excluded(Exclusion::Failover),
        RoleEvidence::WarmTarget => Decision::Excluded(Exclusion::WarmTarget),
        RoleEvidence::HealthCheckListener => Decision::Excluded(Exclusion::HealthCheckListener),
        RoleEvidence::SharedListener => Decision::Excluded(Exclusion::SharedListener),
        RoleEvidence::Applicable | RoleEvidence::Unknown => unreachable!(),
    };
    assert_eq!(result.decision, expected);
    let unpriced = expected_assessment!(observed, None);
    assert_eq!(unpriced.decision, expected);
    assert_eq!(
        unpriced.pricing,
        Pricing::Unpriced(UnpricedReason::MissingPrice)
    );
}

#[test]
fn duplicates_conflicts_reordering_and_recovery_preserve_one_result()
-> Result<(), Box<dyn std::error::Error>> {
    for id in CheckId::ALL {
        let observed = observation(id, SUBJECT);
        let priced = price(&observed);
        let duplicate = assess_batch(&[observed, observed], &[priced, priced])?;
        assert_eq!(duplicate.items.len(), 1);
        assert_eq!(
            item_at(&duplicate.items, 0)?.amount_minor(),
            Some(priced.amount_minor)
        );

        let mut conflicting_observation = observed;
        conflicting_observation.provenance = Some(provenance(99));
        let conflict = assess_batch(&[observed, conflicting_observation], &[priced])?;
        assert_eq!(
            conflict.items,
            vec![Item::Unknown {
                id,
                subject: SUBJECT,
                reason: NotAssessedReason::ConflictingEvidence,
            }]
        );

        let mut conflicting_price = priced;
        conflicting_price.amount_minor += core::MONEY_SCALE;
        let resolved_conflict = assess_batch(&[observed], &[priced, conflicting_price])?;
        assert_eq!(resolved_conflict.items.len(), 1);
        assert_eq!(item_at(&resolved_conflict.items, 0)?.amount_minor(), None);
        assert!(matches!(
            item_at(&resolved_conflict.items, 0)?,
            Item::Assessed(assessment)
                if matches!(
                    &**assessment,
                    Assessment {
                        pricing: Pricing::Unpriced(UnpricedReason::ConflictingPrice),
                        ..
                    }
                )
        ));

        let first = observation(id, SUBJECT);
        let second = observation(id, OTHER_SUBJECT);
        let first_price = price(&first);
        let second_price = price(&second);
        let forward = assess_batch_by(
            &[first, second],
            &[first_price, second_price],
            compare_observation_keys,
        )?;
        let reverse = assess_batch_by(
            &[second, first],
            &[second_price, first_price],
            compare_observation_keys,
        )?;
        assert_eq!(forward, reverse);
        assert_eq!(forward.items.len(), 2);

        let mut removed = first;
        removed.interval = None;
        let after_removal = assess_batch_by(&[removed], &[first_price], compare_observation_keys)?;
        assert_eq!(item_at(&after_removal.items, 0)?.amount_minor(), None);
        let recovered = assess_batch_by(&[first], &[first_price], compare_observation_keys)?;
        assert_eq!(
            item_at(&recovered.items, 0)?.amount_minor(),
            item_at(&forward.items, 0)?.amount_minor()
        );
    }
    Ok(())
}

#[test]
fn two_ids_for_one_subject_do_not_share_price_or_double_count()
-> Result<(), Box<dyn std::error::Error>> {
    let targets = observation(CheckId::LoadBalancerNoTargets, SUBJECT);
    let listeners = observation(CheckId::LoadBalancerEmptyListeners, SUBJECT);
    let targets_price = price(&targets);
    let listeners_price = price(&listeners);
    let batch = assess_batch_by(
        &[targets, listeners, targets, listeners],
        &[
            targets_price,
            listeners_price,
            targets_price,
            listeners_price,
        ],
        compare_observation_keys,
    )?;
    assert_eq!(batch.items.len(), 2);
    assert_eq!(
        item_at(&batch.items, 0)?.id(),
        CheckId::LoadBalancerNoTargets
    );
    assert_eq!(
        item_at(&batch.items, 1)?.id(),
        CheckId::LoadBalancerEmptyListeners
    );
    assert_eq!(
        item_at(&batch.items, 0)?.amount_minor(),
        Some(targets_price.amount_minor)
    );
    assert_eq!(
        item_at(&batch.items, 1)?.amount_minor(),
        Some(listeners_price.amount_minor)
    );
    Ok(())
}

#[test]
fn production_adapter_rejects_non_hour_units() -> Result<(), Box<dyn std::error::Error>> {
    let fixture = PricingFixture::with_offer(REQUEST_OFFER)?;
    let finding = report_finding(CheckId::LoadBalancerNoTargets, &fixture.resource)?;
    let view = report_view(&finding, &fixture.resource)?;
    let log = finding_log(&finding)?;
    let observed = observation(CheckId::LoadBalancerNoTargets, finding.observation_key());
    assert!(matches!(
        fixture.price(&observed, &finding, &view, &log),
        Err(PricingAdapterError::Networking(NetworkingCostError::Price(
            NetworkingPriceError::UnsupportedFixedRate
        )))
    ));
    Ok(())
}

#[test]
fn production_adapter_rejects_wrong_scope_index_and_quantity()
-> Result<(), Box<dyn std::error::Error>> {
    let fixture = PricingFixture::new()?;
    let finding = report_finding(CheckId::LoadBalancerNoTargets, &fixture.resource)?;
    let view = report_view(&finding, &fixture.resource)?;
    let log = finding_log(&finding)?;
    let observed = observation(CheckId::LoadBalancerNoTargets, finding.observation_key());

    let mut wrong_service = PricingFixture::new()?;
    let spec = wrong_service
        .specs
        .iter_mut()
        .find(|spec| spec.component == NetworkingComponent::LoadBalancer)
        .ok_or_else(|| std::io::Error::other("load balancer rate fixture is missing"))?;
    spec.service_code = "AmazonEC2";
    spec.dimensions = EC2_DIMENSIONS;
    assert!(matches!(
        wrong_service.price(&observed, &finding, &view, &log),
        Err(PricingAdapterError::MissingLoadBalancerRate)
    ));

    let wrong_region = PricingFixture::with_index_region(OFFER, "us-west-2")?;
    assert!(matches!(
        wrong_region.price(&observed, &finding, &view, &log),
        Err(PricingAdapterError::Networking(NetworkingCostError::Price(
            NetworkingPriceError::Resolution(ItemRateError::RegionAbsent)
        )))
    ));

    let mut negative_hours = PricingFixture::new()?;
    let resource = negative_hours
        .resources
        .first_mut()
        .ok_or_else(|| std::io::Error::other("load balancer resource fixture is missing"))?;
    resource.hours = DecimalScaled::from_scaled(-1);
    assert!(matches!(
        negative_hours.price(&observed, &finding, &view, &log),
        Err(PricingAdapterError::Networking(
            NetworkingCostError::NegativeHours
        ))
    ));
    Ok(())
}

fn report_finding(
    id: CheckId,
    resource: &ResourceKey,
) -> Result<Finding, Box<dyn std::error::Error>> {
    report_finding_at_period(id, resource, 17)
}

fn report_finding_at_period(
    id: CheckId,
    resource: &ResourceKey,
    period: u64,
) -> Result<Finding, Box<dyn std::error::Error>> {
    report_finding_with_evidence(id, resource, period, 17)
}

fn report_finding_with_evidence(
    id: CheckId,
    resource: &ResourceKey,
    period: u64,
    evidence: u8,
) -> Result<Finding, Box<dyn std::error::Error>> {
    report_finding_observed_at(id, resource, period, evidence, 1)
}

trait SubjectSortKey {
    fn compare(left: &Self, right: &Self) -> std::cmp::Ordering;
}

impl SubjectSortKey for u64 {
    fn compare(left: &Self, right: &Self) -> std::cmp::Ordering {
        left.cmp(right)
    }
}

impl SubjectSortKey for ObservationKey {
    fn compare(left: &Self, right: &Self) -> std::cmp::Ordering {
        left.stable_id()
            .as_bytes()
            .cmp(right.stable_id().as_bytes())
            .then_with(|| left.period().cmp(&right.period()))
    }
}

fn compare_observation_keys<S: SubjectSortKey>(left: &S, right: &S) -> std::cmp::Ordering {
    S::compare(left, right)
}

fn report_finding_observed_at(
    id: CheckId,
    resource: &ResourceKey,
    period: u64,
    evidence: u8,
    observed_at_ms: u64,
) -> Result<Finding, Box<dyn std::error::Error>> {
    let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, b"scope")?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross {
            usd_micros: 6_000_000,
        },
    })?;
    report_finding_with_envelope(id, resource, period, evidence, envelope)
}

fn report_finding_with_envelope(
    id: CheckId,
    resource: &ResourceKey,
    period: u64,
    evidence: u8,
    envelope: Envelope,
) -> Result<Finding, Box<dyn std::error::Error>> {
    Ok(Finding::new(&crate::evidence::fact::FindingInput {
        rule_id: id.as_str().as_bytes(),
        rule_version: b"1",
        subject_key: resource.id.as_str().as_bytes(),
        evidence_source: SOURCE,
        evidence_reference: EvidenceReference::from_bytes([evidence; 32]),
        period,
        envelope,
    })?)
}

fn finding_log(finding: &Finding) -> Result<FindingLog, Box<dyn std::error::Error>> {
    let mut log = FindingLog::new();
    log.record(finding)?;
    Ok(log)
}

fn report_view<'a>(
    finding: &'a Finding,
    resource: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn std::error::Error>> {
    let mut builder = ViewBuilder::new();
    add_report_section(&mut builder, "waste", finding, resource)?;
    Ok(builder.finish())
}

fn add_report_section<'a>(
    builder: &mut ViewBuilder<'a>,
    id: &'a str,
    finding: &'a Finding,
    resource: &'a ResourceKey,
) -> Result<(), Box<dyn std::error::Error>> {
    let envelope = finding.envelope();
    let eligibility = envelope.context().eligibility();
    let (eligible_resources, default_resources) = match eligibility {
        Eligibility::Eligible => (
            ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            },
            ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
        ),
        Eligibility::DefaultResource => (
            ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            },
        ),
        Eligibility::Unknown => (ResourceDenominator::Unknown, ResourceDenominator::Unknown),
    };
    let coverage = [ResourceCoverageEvidence::new(
        resource,
        eligibility,
        true,
        SOURCE,
    )];
    let complete_evidence = envelope.coverage_class() == CoverageClass::Fresh
        && envelope.reason_code() == ReasonCode::None
        && matches!(
            envelope.amount_basis(),
            AmountBasis::KnownZero | AmountBasis::Gross { .. }
        )
        && envelope.context().eligibility() == Eligibility::Eligible
        && matches!(envelope.context().scope(), ResourceScope::Known(_));
    let status = if complete_evidence {
        SectionStatus::Complete
    } else {
        SectionStatus::Partial
    };
    builder.add_section(SectionInput {
        id,
        status,
        findings: &[finding],
        eligible_resources,
        default_resources,
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &[(resource, SOURCE)],
        scope_explanations: &[],
        observed_at_ms: finding.envelope().observed_at_ms(),
    })?;
    Ok(())
}

fn duplicate_report_view<'a>(
    first_finding: &'a Finding,
    second_finding: &'a Finding,
    first_resource: &'a ResourceKey,
    second_resource: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn std::error::Error>> {
    let mut builder = ViewBuilder::new();
    add_report_section(&mut builder, "a", first_finding, first_resource)?;
    add_report_section(&mut builder, "b", second_finding, second_resource)?;
    Ok(builder.finish())
}

fn report_deployed_evidence() -> DeployedBalancerEvidence<'static> {
    static GROUPS: [TargetGroupEvidence<'static>; 0] = [];
    static LISTENERS: [ListenerEvidence<'static>; 0] = [];
    DeployedBalancerEvidence {
        load_balancer_arn: "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/app/net-prod/123",
        load_balancer_observed: true,
        target_groups: Some(&GROUPS),
        target_health_complete: true,
        listeners: Some(&LISTENERS),
        listeners_complete: true,
        target_groups_interval: Some(interval()),
        target_health_interval: Some(interval()),
        load_balancer_interval: Some(interval()),
        listeners_interval: Some(interval()),
        target_groups_provenance: Some(provenance(7)),
        target_health_provenance: Some(provenance(7)),
        load_balancer_provenance: Some(provenance(7)),
        listeners_provenance: Some(provenance(7)),
        role_evidence: RoleEvidence::Applicable,
    }
}

fn assert_real_report_valid_then_adverse(id: CheckId) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = PricingFixture::new()?;
    let finding = report_finding(id, &fixture.resource)?;
    let view = report_view(&finding, &fixture.resource)?;
    let log = finding_log(&finding)?;
    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    let safe_report = share_view(&view, &policy)?;
    let deployed = report_deployed_evidence();
    let observed = observation_from_deployed_evidence(id, &finding, &fixture.resource, &deployed)?;
    let scoped = fixture.price(&observed, &finding, &view, &log)?;
    let deployed_input = [DeployedPolicyInput {
        id,
        finding: &finding,
        resource: &fixture.resource,
        evidence: &deployed,
    }];
    let input = deployed_input
        .first()
        .copied()
        .ok_or_else(|| std::io::Error::other("deployed input fixture is missing"))?;
    let production_csv = encode_deployed_scoped_savings(
        input,
        &view,
        &log,
        &fixture.index,
        fixture.evidence()?,
        &safe_report,
        BillingPeriod::Monthly,
    )?
    .ok_or_else(|| std::io::Error::other("valid deployed evidence produced no savings row"))?;
    assert!(production_csv.ends_with("123456789012,1460,USD,monthly,known\r\n"));
    let mut missing_signal = observed;
    missing_signal.signal = None;
    assert_eq!(
        encode_observation_scoped_savings(ObservedSavingsRequest {
            observation: &missing_signal,
            original: &finding,
            resource: &fixture.resource,
            view: &view,
            log: &log,
            index: &fixture.index,
            price_evidence: fixture.evidence()?,
            safe_report: &safe_report,
            billing_period: BillingPeriod::Monthly,
        })?,
        None
    );
    let recovered_csv = encode_observation_scoped_savings(ObservedSavingsRequest {
        observation: &observed,
        original: &finding,
        resource: &fixture.resource,
        view: &view,
        log: &log,
        index: &fixture.index,
        price_evidence: fixture.evidence()?,
        safe_report: &safe_report,
        billing_period: BillingPeriod::Monthly,
    })?
    .ok_or_else(|| std::io::Error::other("valid observation produced no savings row"))?;
    assert_eq!(recovered_csv, production_csv);
    let adverse_deployed = match id {
        CheckId::LoadBalancerNoTargets => DeployedBalancerEvidence {
            target_health_interval: None,
            ..deployed
        },
        CheckId::LoadBalancerEmptyListeners => DeployedBalancerEvidence {
            listeners_interval: None,
            ..deployed
        },
    };
    assert_eq!(
        encode_deployed_scoped_savings(
            DeployedPolicyInput {
                evidence: &adverse_deployed,
                ..input
            },
            &view,
            &log,
            &fixture.index,
            fixture.evidence()?,
            &safe_report,
            BillingPeriod::Monthly,
        )?,
        None
    );
    assert_eq!(
        encode_deployed_scoped_savings(
            input,
            &view,
            &log,
            &fixture.index,
            fixture.evidence()?,
            &safe_report,
            BillingPeriod::Monthly,
        )?,
        Some(production_csv.clone())
    );

    let valid = classify(observed, Some(scoped.price()));
    let batch = assess_deployed_batch(&deployed_input, &[scoped.price()])?;
    let batch_csv = encode_batch_scoped_savings(
        &batch,
        &[scoped],
        &view,
        &log,
        &safe_report,
        BillingPeriod::Monthly,
    )?
    .ok_or_else(|| std::io::Error::other("valid batch produced no savings row"))?;
    assert!(batch_csv.ends_with("123456789012,1460,USD,monthly,known\r\n"));
    let next_adverse_deployed = match id {
        CheckId::LoadBalancerNoTargets => DeployedBalancerEvidence {
            target_health_interval: None,
            ..deployed
        },
        CheckId::LoadBalancerEmptyListeners => DeployedBalancerEvidence {
            listeners_interval: None,
            ..deployed
        },
    };
    let adverse_input = [DeployedPolicyInput {
        evidence: &next_adverse_deployed,
        ..input
    }];
    let adverse = assess_deployed_batch(&adverse_input, &[scoped.price()])?;
    assert_eq!(adverse.items.len(), 1);
    assert_eq!(
        encode_batch_scoped_savings(
            &adverse,
            &[scoped],
            &view,
            &log,
            &safe_report,
            BillingPeriod::Monthly,
        )?,
        None
    );
    assert!(matches!(valid, Classification::Match(_)));
    let valid_batch = assess_deployed_batch(&deployed_input, &[scoped.price()])?;
    assert_eq!(
        item_at(&valid_batch.items, 0)?.amount_minor(),
        Some(6 * core::MONEY_SCALE)
    );
    let report_finding = super::identity::current_finding(&view, &log, &finding.observation_key())?;
    assert_eq!(
        super::report::validated_amount_minor(report_finding.finding(), &scoped.price())?,
        6 * core::MONEY_SCALE,
    );
    let csv = encode_scoped_savings(
        &view,
        &log,
        &safe_report,
        &valid,
        &scoped,
        BillingPeriod::Monthly,
    )?
    .ok_or_else(|| std::io::Error::other("valid assessment produced no savings row"))?;
    assert!(csv.ends_with("123456789012,1460,USD,monthly,known\r\n"));
    for role in match id {
        CheckId::LoadBalancerNoTargets => [RoleEvidence::Failover, RoleEvidence::WarmTarget],
        CheckId::LoadBalancerEmptyListeners => [
            RoleEvidence::HealthCheckListener,
            RoleEvidence::SharedListener,
        ],
    } {
        let mut excluded = observed;
        excluded.role_evidence = role;
        let result = classify(excluded, Some(scoped.price()));
        let expected_decision = match role {
            RoleEvidence::Failover => Decision::Excluded(Exclusion::Failover),
            RoleEvidence::WarmTarget => Decision::Excluded(Exclusion::WarmTarget),
            RoleEvidence::HealthCheckListener => Decision::Excluded(Exclusion::HealthCheckListener),
            RoleEvidence::SharedListener => Decision::Excluded(Exclusion::SharedListener),
            RoleEvidence::Applicable | RoleEvidence::Unknown => Decision::NotAssessed,
        };
        assert!(
            matches!(result, Classification::Match(assessment) if assessment.decision == expected_decision)
        );
        let excluded_batch = assess_deployed_batch(
            &[DeployedPolicyInput {
                evidence: &match id {
                    CheckId::LoadBalancerNoTargets => DeployedBalancerEvidence {
                        role_evidence: role,
                        ..deployed
                    },
                    CheckId::LoadBalancerEmptyListeners => DeployedBalancerEvidence {
                        role_evidence: role,
                        ..deployed
                    },
                },
                ..input
            }],
            &[scoped.price()],
        )?;
        assert_eq!(excluded_batch.items.len(), 1);
        assert_eq!(
            item_at(&excluded_batch.items, 0)?.amount_minor(),
            Some(6 * core::MONEY_SCALE)
        );
        assert_eq!(
            encode_batch_scoped_savings(
                &excluded_batch,
                &[scoped],
                &view,
                &log,
                &safe_report,
                BillingPeriod::Monthly,
            )?,
            None
        );
        let unpriced_excluded_batch = assess_deployed_batch(
            &[DeployedPolicyInput {
                evidence: &match id {
                    CheckId::LoadBalancerNoTargets => DeployedBalancerEvidence {
                        role_evidence: role,
                        ..deployed
                    },
                    CheckId::LoadBalancerEmptyListeners => DeployedBalancerEvidence {
                        role_evidence: role,
                        ..deployed
                    },
                },
                ..input
            }],
            &[],
        )?;
        assert_eq!(unpriced_excluded_batch.items.len(), 1);
        assert_eq!(
            item_at(&unpriced_excluded_batch.items, 0)?.amount_minor(),
            None
        );
        assert_eq!(
            encode_batch_scoped_savings(
                &unpriced_excluded_batch,
                &[],
                &view,
                &log,
                &safe_report,
                BillingPeriod::Monthly,
            )?,
            None
        );
    }
    let duplicate_batch =
        assess_deployed_batch(&[input, input], &[scoped.price(), scoped.price()])?;
    assert_eq!(duplicate_batch, valid_batch);
    assert_eq!(
        encode_batch_scoped_savings(
            &duplicate_batch,
            &[scoped],
            &view,
            &log,
            &safe_report,
            BillingPeriod::Monthly,
        )?,
        Some(csv.clone())
    );
    for period in [
        BillingPeriod::Hourly,
        BillingPeriod::Daily,
        BillingPeriod::Weekly,
        BillingPeriod::Quarterly,
        BillingPeriod::Annual,
    ] {
        assert_eq!(
            encode_scoped_savings(&view, &log, &safe_report, &valid, &scoped, period)?,
            None
        );
    }

    let mut missing = observed;
    missing.interval = None;
    let missing_classification = classify(missing, Some(scoped.price()));
    assert_eq!(
        missing_classification,
        Classification::Unknown(NotAssessedReason::MissingInterval)
    );
    let missing_batch = assess_batch_by(&[missing], &[scoped.price()], compare_observation_keys)?;
    assert_eq!(item_at(&missing_batch.items, 0)?.amount_minor(), None);
    assert_eq!(
        encode_scoped_savings(
            &view,
            &log,
            &safe_report,
            &missing_classification,
            &scoped,
            BillingPeriod::Monthly,
        )?,
        None
    );

    let mut adverse_after_valid = observed;
    adverse_after_valid.interval = None;
    let rejected_after_valid = assess_batch_by(
        &[adverse_after_valid],
        &[scoped.price()],
        compare_observation_keys,
    )?;
    assert_eq!(rejected_after_valid.items.len(), 1);
    assert_eq!(
        item_at(&rejected_after_valid.items, 0)?.amount_minor(),
        None
    );
    assert_eq!(
        encode_batch_scoped_savings(
            &rejected_after_valid,
            &[scoped],
            &view,
            &log,
            &safe_report,
            BillingPeriod::Monthly,
        )?,
        None
    );

    let recovered = classify(observed, Some(scoped.price()));
    let next_recovered_csv = encode_scoped_savings(
        &view,
        &log,
        &safe_report,
        &recovered,
        &scoped,
        BillingPeriod::Monthly,
    )?
    .ok_or_else(|| std::io::Error::other("recovered assessment produced no savings row"))?;
    assert_eq!(next_recovered_csv, csv);

    let mut active = observed;
    let signal = active
        .signal
        .as_mut()
        .ok_or_else(|| std::io::Error::other("active counterexample signal is missing"))?;
    signal.count = 1;
    let active_classification = classify(active, Some(scoped.price()));
    assert_eq!(active_classification, Classification::NoMatch);
    let active_batch = assess_batch_by(&[active], &[scoped.price()], compare_observation_keys)?;
    assert!(active_batch.items.is_empty());
    assert_eq!(
        encode_scoped_savings(
            &view,
            &log,
            &safe_report,
            &active_classification,
            &scoped,
            BillingPeriod::Monthly,
        )?,
        None
    );
    Ok(())
}

#[test]
fn real_findings_and_savings_csv_publish_valid_then_block_each_adverse_id()
-> Result<(), Box<dyn std::error::Error>> {
    for id in CheckId::ALL {
        assert_real_report_valid_then_adverse(id)?;
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, rng_seed: RngSeed::Fixed(481601), ..ProptestConfig::default() })]

    #[test]
    fn deployed_consumer_publishes_only_complete_empty_policy_evidence(
        scenario in 0_u8..6,
    ) {
        static ACTIVE_GROUPS: [TargetGroupEvidence<'static>; 1] = [TargetGroupEvidence {
            arn: "arn:aws:elasticloadbalancing:us-east-1:123456789012:targetgroup/net-prod/123",
            load_balancer_arn: "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/app/net-prod/123",
            registered_targets: Some(1),
        }];
        static ACTIVE_LISTENERS: [ListenerEvidence<'static>; 1] = [ListenerEvidence {
            arn: "arn:aws:elasticloadbalancing:us-east-1:123456789012:listener/app/net-prod/123/0000000000000001",
            load_balancer_arn: "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/app/net-prod/123",
        }];

        let fixture = PricingFixture::new().map_err(|error| {
            TestCaseError::fail(format!("pricing fixture construction failed: {error:?}"))
        })?;
        for id in CheckId::ALL {
            let finding = report_finding(id, &fixture.resource).map_err(|error| {
                TestCaseError::fail(format!("finding fixture construction failed: {error:?}"))
            })?;
            let view = report_view(&finding, &fixture.resource).map_err(|error| {
                TestCaseError::fail(format!("report view construction failed: {error:?}"))
            })?;
            let log = finding_log(&finding).map_err(|error| {
                TestCaseError::fail(format!("finding log construction failed: {error:?}"))
            })?;
            let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
            let safe_report = share_view(&view, &policy).map_err(|error| {
                TestCaseError::fail(format!("report redaction failed: {error:?}"))
            })?;
            let mut deployed = report_deployed_evidence();
            match (id, scenario) {
                (CheckId::LoadBalancerNoTargets, 0) => deployed.target_groups = None,
                (CheckId::LoadBalancerEmptyListeners, 0) => {
                    deployed.load_balancer_observed = false;
                }
                (CheckId::LoadBalancerNoTargets, 1) => deployed.target_health_complete = false,
                (CheckId::LoadBalancerEmptyListeners, 1) => {
                    deployed.listeners = None;
                    deployed.listeners_complete = false;
                }
                (CheckId::LoadBalancerNoTargets, 2) => deployed.target_health_interval = None,
                (CheckId::LoadBalancerEmptyListeners, 2) => deployed.listeners_interval = None,
                (CheckId::LoadBalancerNoTargets, 3) => deployed.target_health_provenance = None,
                (CheckId::LoadBalancerEmptyListeners, 3) => {
                    deployed.listeners_provenance = None;
                }
                (CheckId::LoadBalancerNoTargets, 4) => {
                    deployed.target_groups = Some(&ACTIVE_GROUPS);
                }
                (CheckId::LoadBalancerEmptyListeners, 4) => {
                    deployed.listeners = Some(&ACTIVE_LISTENERS);
                }
                (_, 5) => {}
                _ => return Err(TestCaseError::fail("generated scenario is outside its bounds")),
            }
            let result = encode_deployed_scoped_savings(
                DeployedPolicyInput {
                    id,
                    finding: &finding,
                    resource: &fixture.resource,
                    evidence: &deployed,
                },
                &view,
                &log,
                &fixture.index,
                fixture.evidence().map_err(|error| TestCaseError::fail(format!("pricing evidence failed: {error:?}")))?,
                &safe_report,
                BillingPeriod::Monthly,
            )
            .map_err(|error| TestCaseError::fail(format!("savings encoding failed: {error:?}")))?;

            let expected = if scenario == 5 {
                Some("account,amount,currency,period,coverage\r\n123456789012,1460,USD,monthly,known\r\n")
            } else {
                None
            };
            prop_assert_eq!(result.as_deref(), expected, "deployed consumer changed for ID {:?}, scenario {}", id, scenario);
        }
    }
}

#[test]
fn batch_consumer_projects_both_policy_ids_from_the_shared_current_view()
-> Result<(), Box<dyn std::error::Error>> {
    let fixture = PricingFixture::new()?;
    let targets = report_finding(CheckId::LoadBalancerNoTargets, &fixture.resource)?;
    let listeners = report_finding(CheckId::LoadBalancerEmptyListeners, &fixture.resource)?;
    let mut log = FindingLog::new();
    log.record(&targets)?;
    log.record(&listeners)?;

    let mut builder = ViewBuilder::new();
    add_report_section(&mut builder, "targets", &targets, &fixture.resource)?;
    add_report_section(&mut builder, "listeners", &listeners, &fixture.resource)?;
    let view = builder.finish();
    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    let safe_report = share_view(&view, &policy)?;

    let load_balancer_arn =
        "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/app/net-prod/123";
    let groups = [TargetGroupEvidence {
        arn: "arn:aws:elasticloadbalancing:us-east-1:123456789012:targetgroup/net-prod/123",
        load_balancer_arn,
        registered_targets: Some(0),
    }];
    let listener_records: [ListenerEvidence<'_>; 0] = [];
    let deployed = DeployedBalancerEvidence {
        load_balancer_arn,
        load_balancer_observed: true,
        target_groups: Some(&groups),
        target_health_complete: true,
        listeners: Some(&listener_records),
        listeners_complete: true,
        target_groups_interval: Some(interval()),
        target_health_interval: Some(interval()),
        load_balancer_interval: Some(interval()),
        listeners_interval: Some(interval()),
        target_groups_provenance: Some(provenance(7)),
        target_health_provenance: Some(provenance(7)),
        load_balancer_provenance: Some(provenance(7)),
        listeners_provenance: Some(provenance(7)),
        role_evidence: RoleEvidence::Applicable,
    };
    let targets_observation = observation_from_deployed_evidence(
        CheckId::LoadBalancerNoTargets,
        &targets,
        &fixture.resource,
        &deployed,
    )?;
    let listeners_observation = observation_from_deployed_evidence(
        CheckId::LoadBalancerEmptyListeners,
        &listeners,
        &fixture.resource,
        &deployed,
    )?;

    let targets_price = fixture.price(&targets_observation, &targets, &view, &log)?;
    let listeners_price = fixture.price(&listeners_observation, &listeners, &view, &log)?;
    let batch = assess_deployed_batch(
        &[
            DeployedPolicyInput {
                id: CheckId::LoadBalancerNoTargets,
                finding: &targets,
                resource: &fixture.resource,
                evidence: &deployed,
            },
            DeployedPolicyInput {
                id: CheckId::LoadBalancerEmptyListeners,
                finding: &listeners,
                resource: &fixture.resource,
                evidence: &deployed,
            },
        ],
        &[targets_price.price(), listeners_price.price()],
    )?;
    assert_eq!(batch.items.len(), 2);
    assert!(batch.items.iter().all(|item| {
        matches!(
            item,
            Item::Assessed(assessment)
                if matches!(
                    &**assessment,
                    Assessment {
                        decision: Decision::RemediationRecommended,
                        ..
                    }
                )
        )
    }));
    let csv = encode_batch_scoped_savings(
        &batch,
        &[targets_price, listeners_price],
        &view,
        &log,
        &safe_report,
        BillingPeriod::Monthly,
    )?
    .ok_or_else(|| std::io::Error::other("valid batch produced no savings report"))?;
    assert_eq!(csv.lines().count(), 3);
    assert_eq!(csv.matches(",1460,USD,monthly,known").count(), 2);
    for (id, expected_other) in [
        (
            CheckId::LoadBalancerNoTargets,
            CheckId::LoadBalancerEmptyListeners,
        ),
        (
            CheckId::LoadBalancerEmptyListeners,
            CheckId::LoadBalancerNoTargets,
        ),
    ] {
        let mut adverse = deployed;
        match id {
            CheckId::LoadBalancerNoTargets => adverse.target_health_complete = false,
            CheckId::LoadBalancerEmptyListeners => adverse.listeners_complete = false,
        }
        let rejected = assess_deployed_batch(
            &[
                DeployedPolicyInput {
                    id: CheckId::LoadBalancerNoTargets,
                    finding: &targets,
                    resource: &fixture.resource,
                    evidence: if id == CheckId::LoadBalancerNoTargets {
                        &adverse
                    } else {
                        &deployed
                    },
                },
                DeployedPolicyInput {
                    id: CheckId::LoadBalancerEmptyListeners,
                    finding: &listeners,
                    resource: &fixture.resource,
                    evidence: if id == CheckId::LoadBalancerEmptyListeners {
                        &adverse
                    } else {
                        &deployed
                    },
                },
            ],
            &[targets_price.price(), listeners_price.price()],
        )?;
        assert_eq!(rejected.items.len(), 2);
        assert!(rejected.items.iter().any(|item| {
            item.id() == id
                && matches!(
                    item,
                    &Item::Unknown {
                        reason: NotAssessedReason::MissingDependencySource,
                        ..
                    }
                )
        }));
        assert!(rejected.items.iter().any(|item| {
            item.id() == expected_other
                && matches!(
                    item,
                    Item::Assessed(assessment)
                        if matches!(
                            &**assessment,
                            Assessment {
                                decision: Decision::RemediationRecommended,
                                ..
                            }
                        )
                )
        }));
        let adverse_report = encode_batch_scoped_savings(
            &rejected,
            &[targets_price, listeners_price],
            &view,
            &log,
            &safe_report,
            BillingPeriod::Monthly,
        )?
        .ok_or_else(|| std::io::Error::other("other policy's valid item was not reportable"))?;
        assert_eq!(adverse_report.lines().count(), 2);
        assert_eq!(adverse_report.matches(",1460,USD,monthly,known").count(), 1);
    }
    assert_eq!(
        encode_batch_scoped_savings(
            &batch,
            &[targets_price],
            &view,
            &log,
            &safe_report,
            BillingPeriod::Monthly,
        ),
        Err(BatchSavingsError::MissingScopedPrice)
    );
    assert_eq!(
        encode_batch_scoped_savings(
            &batch,
            &[targets_price, targets_price, listeners_price],
            &view,
            &log,
            &safe_report,
            BillingPeriod::Monthly,
        ),
        Err(BatchSavingsError::AmbiguousScopedPrice)
    );
    Ok(())
}

#[test]
fn real_cross_resource_and_cross_period_prices_are_rejected_for_each_id()
-> Result<(), Box<dyn std::error::Error>> {
    for id in CheckId::ALL {
        let fixture = PricingFixture::new()?;
        let finding = report_finding(id, &fixture.resource)?;
        let view = report_view(&finding, &fixture.resource)?;
        let log = finding_log(&finding)?;
        let observed = observation(id, finding.observation_key());
        let scoped = fixture.price(&observed, &finding, &view, &log)?;
        let valid = classify(observed, Some(scoped.price()));
        assert!(matches!(valid, Classification::Match(_)));
        assert_eq!(scoped.resource(), &fixture.resource);
        assert_eq!(scoped.period(), 17);

        let crossed_resource = ResourceKey {
            account: AccountId::parse("210987654321")?,
            region: Region::parse("us-west-2")?,
            kind: InventoryKind::parse("AWS::ElasticLoadBalancingV2::LoadBalancer")?,
            id: ResourceId::parse("net-other")?,
        };
        let crossed_finding = report_finding(id, &crossed_resource)?;
        assert_ne!(crossed_finding.stable_id(), finding.stable_id());
        let crossed_view = report_view(&crossed_finding, &crossed_resource)?;
        let crossed_log = finding_log(&crossed_finding)?;
        assert!(matches!(
            fixture.price(&observed, &finding, &crossed_view, &crossed_log),
            Err(PricingAdapterError::Identity(
                IdentityError::FindingNotFound
            ))
        ));
        let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
        let crossed_safe = share_view(&crossed_view, &policy)?;
        assert!(matches!(
            encode_scoped_savings(
                &crossed_view,
                &crossed_log,
                &crossed_safe,
                &valid,
                &scoped,
                BillingPeriod::Monthly,
            ),
            Err(SavingsReportError::Identity(IdentityError::FindingNotFound))
        ));

        let later_finding = report_finding_at_period(id, &fixture.resource, 18)?;
        assert_eq!(later_finding.stable_id(), finding.stable_id());
        assert_ne!(later_finding.observation_key(), finding.observation_key());
        let different_subject_resource = ResourceKey {
            account: fixture.resource.account.clone(),
            region: fixture.resource.region.clone(),
            kind: fixture.resource.kind.clone(),
            id: ResourceId::parse("net-other")?,
        };
        let different_subject = report_finding(id, &different_subject_resource)?;
        assert_ne!(different_subject.stable_id(), finding.stable_id());
        assert_eq!(different_subject.period(), finding.period());
        assert!(matches!(
            classify(
                observation(id, different_subject.observation_key()),
                Some(scoped.price())
            ),
            Classification::Match(Assessment {
                pricing: Pricing::Unpriced(UnpricedReason::SubjectMismatch),
                decision: Decision::NotAssessed,
                ..
            })
        ));
        let later_key_observation = observation(id, later_finding.observation_key());
        assert!(matches!(
            classify(later_key_observation, Some(scoped.price())),
            Classification::Match(Assessment {
                pricing: Pricing::Unpriced(UnpricedReason::SubjectMismatch),
                decision: Decision::NotAssessed,
                ..
            })
        ));
        let later_view = report_view(&later_finding, &fixture.resource)?;
        let later_log = finding_log(&later_finding)?;
        let later_safe = share_view(&later_view, &policy)?;
        assert!(matches!(
            fixture.price(&observed, &finding, &later_view, &later_log),
            Err(PricingAdapterError::Identity(IdentityError::PeriodMismatch))
        ));
        assert!(matches!(
            encode_scoped_savings(
                &later_view,
                &later_log,
                &later_safe,
                &valid,
                &scoped,
                BillingPeriod::Monthly,
            ),
            Err(SavingsReportError::Identity(IdentityError::PeriodMismatch))
        ));
    }
    Ok(())
}

#[test]
fn same_period_replacement_and_view_log_divergence_reject_old_prices()
-> Result<(), Box<dyn std::error::Error>> {
    for id in CheckId::ALL {
        let fixture = PricingFixture::new()?;
        let original = report_finding(id, &fixture.resource)?;
        let original_view = report_view(&original, &fixture.resource)?;
        let original_log = finding_log(&original)?;
        let observed = observation(id, original.observation_key());
        let scoped = fixture.price(&observed, &original, &original_view, &original_log)?;
        let valid = classify(observed, Some(scoped.price()));
        let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
        let original_safe = share_view(&original_view, &policy)?;

        let replaced = report_finding_with_evidence(id, &fixture.resource, 17, 18)?;
        assert_eq!(replaced.stable_id(), original.stable_id());
        assert_eq!(replaced.observation_key(), original.observation_key());
        assert_ne!(
            replaced.selected_provenance().evidence_reference(),
            original.selected_provenance().evidence_reference()
        );
        let replaced_view = report_view(&replaced, &fixture.resource)?;
        let replaced_log = finding_log(&replaced)?;
        let replaced_safe = share_view(&replaced_view, &policy)?;
        assert!(matches!(
            fixture.price(&observed, &original, &replaced_view, &replaced_log),
            Err(PricingAdapterError::Identity(
                IdentityError::EvidenceMismatch
            ))
        ));
        assert!(matches!(
            encode_scoped_savings(
                &replaced_view,
                &replaced_log,
                &replaced_safe,
                &valid,
                &scoped,
                BillingPeriod::Monthly,
            ),
            Err(SavingsReportError::Identity(
                IdentityError::EvidenceMismatch
            ))
        ));

        let reprovenanced = report_finding_observed_at(id, &fixture.resource, 17, 17, 1001)?;
        assert_eq!(reprovenanced.observation_key(), original.observation_key());
        assert_eq!(
            reprovenanced.selected_provenance().evidence_reference(),
            original.selected_provenance().evidence_reference()
        );
        assert_ne!(
            reprovenanced.selected_provenance().observation(),
            original.selected_provenance().observation()
        );
        let reprovenanced_view = report_view(&reprovenanced, &fixture.resource)?;
        let reprovenanced_log = finding_log(&reprovenanced)?;
        let reprovenanced_safe = share_view(&reprovenanced_view, &policy)?;
        assert!(matches!(
            fixture.price(
                &observed,
                &original,
                &reprovenanced_view,
                &reprovenanced_log
            ),
            Err(PricingAdapterError::Identity(
                IdentityError::EvidenceMismatch
            ))
        ));
        assert!(matches!(
            encode_scoped_savings(
                &reprovenanced_view,
                &reprovenanced_log,
                &reprovenanced_safe,
                &valid,
                &scoped,
                BillingPeriod::Monthly,
            ),
            Err(SavingsReportError::Identity(
                IdentityError::EvidenceMismatch
            ))
        ));

        assert!(matches!(
            fixture.price(&observed, &original, &original_view, &replaced_log),
            Err(PricingAdapterError::Identity(IdentityError::LogMismatch))
        ));
        assert!(matches!(
            encode_scoped_savings(
                &original_view,
                &replaced_log,
                &original_safe,
                &valid,
                &scoped,
                BillingPeriod::Monthly,
            ),
            Err(SavingsReportError::Identity(IdentityError::LogMismatch))
        ));
    }
    Ok(())
}

#[test]
fn duplicate_resource_orderings_are_ambiguous_at_price_and_report_gates()
-> Result<(), Box<dyn std::error::Error>> {
    for id in CheckId::ALL {
        let fixture = PricingFixture::new()?;
        let finding = report_finding(id, &fixture.resource)?;
        let view = report_view(&finding, &fixture.resource)?;
        let log = finding_log(&finding)?;
        let observed = observation(id, finding.observation_key());
        let scoped = fixture.price(&observed, &finding, &view, &log)?;
        let valid = classify(observed, Some(scoped.price()));
        let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();

        let first = &fixture.resource;
        let second_resource = ResourceKey {
            account: AccountId::parse("210987654321")?,
            region: Region::parse("us-west-2")?,
            ..fixture.resource.clone()
        };
        let second = &second_resource;
        for _ in 0..2 {
            let first_finding = report_finding(id, first)?;
            let second_finding = report_finding(id, second)?;
            let duplicate_view =
                duplicate_report_view(&first_finding, &second_finding, first, second)?;
            let duplicate_safe = share_view(&duplicate_view, &policy)?;
            assert!(matches!(
                fixture.price(&observed, &finding, &duplicate_view, &log),
                Err(PricingAdapterError::Identity(
                    IdentityError::AmbiguousFinding
                ))
            ));
            assert!(matches!(
                encode_scoped_savings(
                    &duplicate_view,
                    &log,
                    &duplicate_safe,
                    &valid,
                    &scoped,
                    BillingPeriod::Monthly,
                ),
                Err(SavingsReportError::Identity(
                    IdentityError::AmbiguousFinding
                ))
            ));
        }
    }
    Ok(())
}

#[test]
fn report_rejects_forged_assessments_and_invalid_finding_envelopes()
-> Result<(), Box<dyn std::error::Error>> {
    let id = CheckId::LoadBalancerNoTargets;
    let fixture = PricingFixture::new()?;
    let finding = report_finding(id, &fixture.resource)?;
    let view = report_view(&finding, &fixture.resource)?;
    let log = finding_log(&finding)?;
    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    let safe_report = share_view(&view, &policy)?;
    let deployed = report_deployed_evidence();
    let observed = observation_from_deployed_evidence(id, &finding, &fixture.resource, &deployed)?;
    let scoped = fixture.price(&observed, &finding, &view, &log)?;
    let Classification::Match(assessment) = classify(observed, Some(scoped.price())) else {
        return Err(std::io::Error::other("valid evidence was not assessable").into());
    };
    let mut protected = assessment;
    protected.evidence.role_evidence = RoleEvidence::WarmTarget;
    for forged in [
        protected,
        Assessment {
            id: CheckId::LoadBalancerEmptyListeners,
            ..assessment
        },
        Assessment {
            subject: report_finding_at_period(id, &fixture.resource, 18)?.observation_key(),
            ..assessment
        },
    ] {
        assert_eq!(
            encode_scoped_savings(
                &view,
                &log,
                &safe_report,
                &Classification::Match(forged),
                &scoped,
                BillingPeriod::Monthly,
            )?,
            None,
        );
    }

    let observed_at = finding.envelope().observed_at_ms();
    let known = EvidenceContext::known(Eligibility::Eligible, b"scope")?;
    let unknown_eligibility = EvidenceContext::known(Eligibility::Unknown, b"scope")?;
    let unknown_scope = EvidenceContext::unknown_scope(Eligibility::Eligible);
    for (context, coverage, reason, basis) in [
        (
            known,
            CoverageClass::Stale,
            ReasonCode::StaleWindow,
            AmountBasis::Gross {
                usd_micros: 6_000_000,
            },
        ),
        (
            known,
            CoverageClass::Fresh,
            ReasonCode::RuleVersionMismatch,
            AmountBasis::Gross {
                usd_micros: 6_000_000,
            },
        ),
        (
            unknown_eligibility,
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::Gross {
                usd_micros: 6_000_000,
            },
        ),
        (
            unknown_scope,
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::Gross {
                usd_micros: 6_000_000,
            },
        ),
        (
            known,
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
        ),
        (
            known,
            CoverageClass::Partial,
            ReasonCode::PartialCoverage,
            AmountBasis::Incremental {
                usd_micros: 6_000_000,
            },
        ),
        (
            known,
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::KnownZero,
        ),
        (
            known,
            CoverageClass::Unreadable,
            ReasonCode::SourceUnreadable,
            AmountBasis::Uncertain {
                usd_micros: 6_000_000,
            },
        ),
        (
            known,
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::Gross {
                usd_micros: 5_000_000,
            },
        ),
    ] {
        let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
            context,
            coverage_class: coverage,
            reason_code: reason,
            observed_at_ms: observed_at,
            confidence_permille: 900,
            amount_basis: basis,
        })?;
        let invalid = report_finding_with_envelope(id, &fixture.resource, 17, 1, envelope)?;
        let invalid_view = report_view(&invalid, &fixture.resource)?;
        let invalid_log = finding_log(&invalid)?;
        let invalid_safe = share_view(&invalid_view, &policy)?;
        let invalid_observed =
            observation_from_deployed_evidence(id, &invalid, &fixture.resource, &deployed)?;
        let invalid_scoped =
            fixture.price(&invalid_observed, &invalid, &invalid_view, &invalid_log)?;
        let invalid_classification = classify(invalid_observed, Some(invalid_scoped.price()));
        let invalid_batch = Batch {
            items: vec![Item::Assessed(Box::new(match invalid_classification {
                Classification::Match(match_assessment) => match_assessment,
                Classification::NoMatch | Classification::Unknown(_) => {
                    return Err(std::io::Error::other("invalid evidence was not assessed").into());
                }
            }))],
        };
        assert!(matches!(
            encode_batch_scoped_savings(
                &invalid_batch,
                &[invalid_scoped],
                &invalid_view,
                &invalid_log,
                &invalid_safe,
                BillingPeriod::Monthly,
            ),
            Err(BatchSavingsError::Report(
                SavingsReportError::InvalidFindingEnvelope | SavingsReportError::AmountMismatch
            )),
        ));
        assert!(matches!(
            encode_scoped_savings(
                &invalid_view,
                &invalid_log,
                &invalid_safe,
                &invalid_classification,
                &invalid_scoped,
                BillingPeriod::Monthly,
            ),
            Err(SavingsReportError::InvalidFindingEnvelope | SavingsReportError::AmountMismatch),
        ));
    }
    Ok(())
}

#[test]
fn batch_consumer_rejects_oversized_and_forged_public_batches()
-> Result<(), Box<dyn std::error::Error>> {
    let id = CheckId::LoadBalancerNoTargets;
    let fixture = PricingFixture::new()?;
    let finding = report_finding(id, &fixture.resource)?;
    let view = report_view(&finding, &fixture.resource)?;
    let log = finding_log(&finding)?;
    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    let safe_report = share_view(&view, &policy)?;
    let deployed = report_deployed_evidence();
    let observed = observation_from_deployed_evidence(id, &finding, &fixture.resource, &deployed)?;
    let scoped = fixture.price(&observed, &finding, &view, &log)?;
    let over = Batch {
        items: vec![
            Item::Unknown {
                id,
                subject: finding.observation_key(),
                reason: NotAssessedReason::MissingSignal,
            };
            MAX_OBSERVATIONS + 1
        ],
    };
    assert_eq!(
        encode_batch_scoped_savings(
            &over,
            &[scoped],
            &view,
            &log,
            &safe_report,
            BillingPeriod::Monthly,
        ),
        Err(BatchSavingsError::TooManyObservations),
    );
    let Classification::Match(mut assessment) = classify(observed, Some(scoped.price())) else {
        return Err(std::io::Error::other("valid evidence was not assessable").into());
    };
    assessment.evidence.signal = Some(Signal {
        unit: SignalUnit::RegisteredTargets,
        count: 2,
    });
    let forged = Batch {
        items: vec![Item::Assessed(Box::new(assessment))],
    };
    assert_eq!(
        encode_batch_scoped_savings(
            &forged,
            &[scoped],
            &view,
            &log,
            &safe_report,
            BillingPeriod::Monthly,
        ),
        Err(BatchSavingsError::InvalidBatchAssessment),
    );
    Ok(())
}

#[test]
fn consumer_input_bounds_are_enforced() {
    let observed = observation(CheckId::LoadBalancerNoTargets, SUBJECT);
    let observations = vec![observed; core::MAX_OBSERVATIONS + 1];
    assert_eq!(
        assess_batch(&observations, &[]),
        Err(BatchError::TooManyObservations)
    );
    let priced = price(&observed);
    let prices = vec![priced; core::MAX_PRICES + 1];
    assert_eq!(assess_batch(&[], &prices), Err(BatchError::TooManyPrices));
    let exact_limits = assess_batch(
        &observations[..core::MAX_OBSERVATIONS],
        &prices[..core::MAX_PRICES],
    );
    assert!(exact_limits.is_ok());
}
