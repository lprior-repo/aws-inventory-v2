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

use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    FindingLog, ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::ops::networking_cost::{AddressOwnership, NetworkingEvidence};
use inventory_assessment::prices::p01::DecimalScaled;
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::p06::{
    ComponentRateSpec, NetworkingComponent, NetworkingResource,
};
use inventory_assessment::report::csv::savings::BillingPeriod;
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wbalancing01::{
    Assessment, CheckId, Classification, Decision, DeployedBalancerEvidence, DeployedPolicyInput,
    EvidenceScope, Exclusion, Interval, Item, LOOKBACK_MS, ListenerEvidence, MONEY_SCALE,
    NotAssessedReason, PriceSource, Pricing, Provenance, RoleEvidence, ScopedPrice,
    TargetGroupEvidence, UnpricedReason, assess_deployed_batch, classify,
    encode_batch_scoped_savings, encode_deployed_scoped_savings,
    observation_from_deployed_evidence, proven_price,
};
use inventory_core::inventory::{
    AccountId, Kind as InventoryKind, Region, ResourceId, ResourceKey,
};
use inventory_fleet_core::Partition;

const OBSERVED_AT_MS: u64 = 1_735_689_600_000;
const PERIOD: u64 = 17;
const SOURCE: &[u8] = b"balancing://integration";
const LB_ARN: &str =
    "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/app/net-prod/123";
const GROUP_ARN: &str =
    "arn:aws:elasticloadbalancing:us-east-1:123456789012:targetgroup/net-prod/123";
const LISTENER_ARN: &str =
    "arn:aws:elasticloadbalancing:us-east-1:123456789012:listener/app/net-prod/123/active";
const EXPECTED_CSV: &str =
    "account,amount,currency,period,coverage\r\n123456789012,1460,USD,monthly,known\r\n";
const OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-12-19T00:00:00Z","products":{"LB-SKU":{"sku":"LB-SKU","attributes":{"regionCode":"us-east-1","servicecode":"AWSAppELB"}}},"terms":{"OnDemand":{"LB-SKU":{"LB-SKU.T1":{"sku":"LB-SKU","offerTermCode":"T1","effectiveDate":"2026-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"LB-SKU.T1.SharedRate":{"rateCode":"LB-SKU.T1.SharedRate","description":"load balancer hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"2"}}}}}}}}"#;

const EC2_DIMENSIONS: &[(&str, &str)] =
    &[("regionCode", "us-east-1"), ("servicecode", "AmazonEC2")];
const NAT_DIMENSIONS: &[(&str, &str)] =
    &[("regionCode", "us-east-1"), ("servicecode", "AmazonNAT")];
const VPC_DIMENSIONS: &[(&str, &str)] =
    &[("regionCode", "us-east-1"), ("servicecode", "AmazonVPC")];
const LB_DIMENSIONS: &[(&str, &str)] = &[("regionCode", "us-east-1"), ("servicecode", "AWSAppELB")];

static EMPTY_LISTENERS: [ListenerEvidence<'static>; 0] = [];
static ZERO_GROUPS: [TargetGroupEvidence<'static>; 1] = [TargetGroupEvidence {
    arn: GROUP_ARN,
    load_balancer_arn: LB_ARN,
    registered_targets: Some(0),
}];
static MISSING_TARGET_HEALTH: [TargetGroupEvidence<'static>; 1] = [TargetGroupEvidence {
    arn: GROUP_ARN,
    load_balancer_arn: LB_ARN,
    registered_targets: None,
}];
static ACTIVE_GROUPS: [TargetGroupEvidence<'static>; 1] = [TargetGroupEvidence {
    arn: GROUP_ARN,
    load_balancer_arn: LB_ARN,
    registered_targets: Some(1),
}];
static ACTIVE_LISTENERS: [ListenerEvidence<'static>; 1] = [ListenerEvidence {
    arn: LISTENER_ARN,
    load_balancer_arn: LB_ARN,
}];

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

struct Fixture {
    index: PriceIndex,
    resource: ResourceKey,
    specs: [ComponentRateSpec<'static>; 4],
    resources: [NetworkingResource<'static>; 1],
}

impl Fixture {
    fn new() -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            index: ingest_offer_file(Partition::Aws, Region::parse("us-east-1")?, OFFER)?,
            resource: ResourceKey {
                account: AccountId::parse("123456789012")?,
                region: Region::parse("us-east-1")?,
                kind: InventoryKind::parse("AWS::ElasticLoadBalancingV2::LoadBalancer")?,
                id: ResourceId::parse(LB_ARN)?,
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
                hours: DecimalScaled::from_scaled(3 * MONEY_SCALE),
                shared_address: None,
            }],
        })
    }

    fn evidence(&self) -> Result<NetworkingEvidence<'_>, Box<dyn Error>> {
        Ok(NetworkingEvidence {
            resource: &self.resource,
            resources: &self.resources,
            components: &self.specs,
            bytes_spec: None,
            variable_bytes: None,
            ownership: AddressOwnership::Unattested,
            at: PriceInstant::parse("2026-12-19T00:00:00Z")?,
        })
    }
}

fn finding(id: CheckId, resource: &ResourceKey) -> Result<Finding, Box<dyn Error>> {
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, b"scope")?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross {
            usd_micros: 6_000_000,
        },
    })?;
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: id.as_str().as_bytes(),
            rule_version: b"1",
            subject_key: resource.id.as_str().as_bytes(),
            evidence_source: SOURCE,
            evidence_reference: EvidenceReference::from_bytes([29; 32]),
            period: PERIOD,
            envelope,
        },
    )?)
}

fn finding_log(finding: &Finding) -> Result<FindingLog, Box<dyn Error>> {
    let mut log = FindingLog::new();
    log.record(finding)?;
    Ok(log)
}

fn report_view<'a>(
    finding: &'a Finding,
    resource: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        resource,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "balancing",
        status: SectionStatus::Complete,
        findings: &[finding],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &[(resource, SOURCE)],
        scope_explanations: &[],
        observed_at_ms: finding.envelope().observed_at_ms(),
    })?;
    Ok(builder.finish())
}

fn safe_report<'data>(
    view: &AssessmentView<'data>,
) -> Result<ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    Ok(share_view(view, &policy)?)
}

fn interval() -> Interval {
    Interval {
        start_ms: 0,
        end_ms: LOOKBACK_MS,
        complete: true,
    }
}

fn provenance(value: u64) -> Provenance {
    Provenance {
        evidence_id: value,
        scope_digest: value + 1,
        observation_digest: value + 2,
    }
}

fn deployed() -> DeployedBalancerEvidence<'static> {
    DeployedBalancerEvidence {
        load_balancer_arn: LB_ARN,
        load_balancer_observed: true,
        target_groups: Some(&ZERO_GROUPS),
        target_health_complete: true,
        listeners: Some(&EMPTY_LISTENERS),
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

fn active_deployed(id: CheckId) -> DeployedBalancerEvidence<'static> {
    let deployed = deployed();
    match id {
        CheckId::LoadBalancerNoTargets => DeployedBalancerEvidence {
            target_groups: Some(&ACTIVE_GROUPS),
            ..deployed
        },
        CheckId::LoadBalancerEmptyListeners => DeployedBalancerEvidence {
            listeners: Some(&ACTIVE_LISTENERS),
            ..deployed
        },
    }
}

fn scoped_price<'a>(
    fixture: &'a Fixture,
    id: CheckId,
    finding: &Finding,
    view: &AssessmentView<'_>,
    log: &FindingLog,
    deployed: &DeployedBalancerEvidence<'static>,
) -> Result<ScopedPrice<'a, 'a>, Box<dyn Error>> {
    let observed = observation_from_deployed_evidence(id, finding, &fixture.resource, deployed)?;
    Ok(proven_price(
        &observed,
        finding,
        &fixture.resource,
        view,
        log,
        &fixture.index,
        fixture.evidence()?,
    )?)
}

fn assert_valid<'data>(
    fixture: &Fixture,
    id: CheckId,
    finding: &Finding,
    view: &AssessmentView<'data>,
    log: &FindingLog,
    safe: &ShareSafeReport<'data>,
    deployed: &DeployedBalancerEvidence<'static>,
    scoped: &ScopedPrice<'_, '_>,
) -> Result<String, Box<dyn Error>> {
    let input = DeployedPolicyInput {
        id,
        finding,
        resource: &fixture.resource,
        evidence: deployed,
    };
    let price = scoped.price();
    let observation = observation_from_deployed_evidence(id, finding, &fixture.resource, deployed)?;
    let (source, dependency_source, unit) = match id {
        CheckId::LoadBalancerNoTargets => (
            inventory_assessment::waste::wbalancing01::AwsSource::DescribeTargetGroups,
            inventory_assessment::waste::wbalancing01::AwsSource::DescribeTargetHealth,
            inventory_assessment::waste::wbalancing01::SignalUnit::RegisteredTargets,
        ),
        CheckId::LoadBalancerEmptyListeners => (
            inventory_assessment::waste::wbalancing01::AwsSource::DescribeLoadBalancers,
            inventory_assessment::waste::wbalancing01::AwsSource::DescribeListeners,
            inventory_assessment::waste::wbalancing01::SignalUnit::Listeners,
        ),
    };
    assert_eq!(observation.id, id);
    assert_eq!(
        observation.kind,
        inventory_assessment::waste::wbalancing01::Kind::Elbv2LoadBalancer
    );
    assert_eq!(observation.source, Some(source));
    assert_eq!(observation.dependency_source, Some(dependency_source));
    assert_eq!(observation.scope, EvidenceScope::Complete);
    assert_eq!(
        observation.signal,
        Some(inventory_assessment::waste::wbalancing01::Signal { unit, count: 0 })
    );
    assert_eq!(observation.interval, Some(price.interval));
    assert_eq!(observation.provenance, Some(provenance(7)));
    assert_eq!(
        price.interval,
        observation
            .interval
            .ok_or_else(|| { std::io::Error::other("deployed observation interval is missing") })?
    );
    assert_eq!(
        classify(observation, Some(price)),
        Classification::Match(Assessment {
            id,
            subject: finding.observation_key(),
            evidence: observation,
            pricing: Pricing::Priced(price),
            decision: Decision::RemediationRecommended,
        }),
    );
    let batch = assess_deployed_batch(&[input], &[price])?;
    assert_eq!(batch.items.len(), 1);
    let item = batch
        .items
        .first()
        .ok_or_else(|| std::io::Error::other("valid deployed item is missing"))?;
    assert_eq!(item.id(), id);
    assert_eq!(item.subject(), &finding.observation_key());
    match item {
        Item::Assessed(assessment) => {
            let Assessment {
                id: actual_id,
                evidence,
                pricing,
                decision,
                ..
            } = &**assessment;
            let Pricing::Priced(price) = pricing else {
                panic!("expected a priced deployed assessment, got {assessment:?}");
            };
            assert_eq!(*actual_id, id);
            assert_eq!(evidence.id, id);
            assert_eq!(evidence.scope, EvidenceScope::Complete);
            assert!(evidence.source.is_some());
            assert!(evidence.dependency_source.is_some());
            assert!(evidence.provenance.is_some());
            assert!(evidence.interval.is_some());
            assert_eq!(evidence.signal.map(|signal| signal.count), Some(0));
            assert_eq!(price.id, id);
            assert_eq!(price.subject, finding.observation_key());
            assert_eq!(Some(price.interval), evidence.interval);
            assert_eq!(price.source, PriceSource::AwsPriceList);
            assert_eq!(price.quantity_scaled, 3 * MONEY_SCALE);
            assert_eq!(price.rate_minor_per_scaled_hour, 2 * MONEY_SCALE);
            assert_eq!(price.amount_minor, 6 * MONEY_SCALE);
            assert_eq!(*decision, Decision::RemediationRecommended);
        }
        other => panic!("expected a priced deployed assessment, got {other:?}"),
    }
    assert_eq!(scoped.rate().rate_code(), "LB-SKU.T1.SharedRate");
    assert_eq!(scoped.spec().service_code, "AWSAppELB");
    assert_eq!(scoped.spec().sku, "LB-SKU");
    assert_eq!(scoped.billed_quantity().scaled_units(), 3 * MONEY_SCALE);
    assert_eq!(scoped.currency().code(), *b"USD");

    let csv = encode_deployed_scoped_savings(
        input,
        view,
        log,
        &fixture.index,
        fixture.evidence()?,
        safe,
        BillingPeriod::Monthly,
    )?
    .ok_or_else(|| std::io::Error::other("valid deployed evidence produced no savings row"))?;
    assert_eq!(csv, EXPECTED_CSV);
    let repeated = encode_deployed_scoped_savings(
        input,
        view,
        log,
        &fixture.index,
        fixture.evidence()?,
        safe,
        BillingPeriod::Monthly,
    )?;
    assert_eq!(repeated.as_deref(), Some(csv.as_str()));
    let batch_csv =
        encode_batch_scoped_savings(&batch, &[*scoped], view, log, safe, BillingPeriod::Monthly)?
            .ok_or_else(|| std::io::Error::other("valid batch produced no savings row"))?;
    assert_eq!(batch_csv, csv);

    let duplicate = assess_deployed_batch(&[input, input], &[price, price])?;
    assert_eq!(duplicate, batch);
    assert_eq!(
        encode_batch_scoped_savings(
            &duplicate,
            &[*scoped],
            view,
            log,
            safe,
            BillingPeriod::Monthly,
        )?,
        Some(csv.clone())
    );
    Ok(csv)
}

fn assert_unpriced(
    fixture: &Fixture,
    id: CheckId,
    finding: &Finding,
    deployed: &DeployedBalancerEvidence<'static>,
) -> Result<(), Box<dyn Error>> {
    let input = DeployedPolicyInput {
        id,
        finding,
        resource: &fixture.resource,
        evidence: deployed,
    };
    let batch = assess_deployed_batch(&[input], &[])?;
    assert_eq!(batch.items.len(), 1);
    let item = batch
        .items
        .first()
        .ok_or_else(|| std::io::Error::other("unpriced deployed item is missing"))?;
    assert!(matches!(
        item,
        Item::Assessed(assessment)
            if matches!(
                &**assessment,
                Assessment {
                    id: actual_id,
                    pricing: Pricing::Unpriced(UnpricedReason::MissingPrice),
                    decision: Decision::NotAssessed,
                    ..
                } if *actual_id == id
            )
    ));
    assert_eq!(item.amount_minor(), None);
    Ok(())
}

fn assert_adverse<'data>(
    fixture: &Fixture,
    id: CheckId,
    finding: &Finding,
    view: &AssessmentView<'data>,
    log: &FindingLog,
    safe: &ShareSafeReport<'data>,
    deployed: &DeployedBalancerEvidence<'static>,
    scoped: &ScopedPrice<'_, '_>,
    expected: NotAssessedReason,
) -> Result<(), Box<dyn Error>> {
    let input = DeployedPolicyInput {
        id,
        finding,
        resource: &fixture.resource,
        evidence: deployed,
    };
    let observation = observation_from_deployed_evidence(id, finding, &fixture.resource, deployed)?;
    assert_eq!(
        classify(observation, Some(scoped.price())),
        Classification::Unknown(expected),
    );
    let batch = assess_deployed_batch(&[input], &[scoped.price()])?;
    assert_eq!(batch.items.len(), 1);
    let item = batch
        .items
        .first()
        .ok_or_else(|| std::io::Error::other("adverse deployed item is missing"))?;
    assert!(matches!(
        item,
        Item::Unknown {
            id: actual_id,
            subject,
            reason,
        } if *actual_id == id
            && subject == &finding.observation_key()
            && *reason == expected
    ));
    assert_eq!(item.amount_minor(), None);
    assert_eq!(
        encode_deployed_scoped_savings(
            input,
            view,
            log,
            &fixture.index,
            fixture.evidence()?,
            safe,
            BillingPeriod::Monthly,
        )?,
        None
    );
    assert_eq!(
        encode_batch_scoped_savings(&batch, &[*scoped], view, log, safe, BillingPeriod::Monthly,)?,
        None
    );
    Ok(())
}

fn assert_no_match<'data>(
    fixture: &Fixture,
    id: CheckId,
    finding: &Finding,
    view: &AssessmentView<'data>,
    log: &FindingLog,
    safe: &ShareSafeReport<'data>,
    deployed: &DeployedBalancerEvidence<'static>,
    scoped: &ScopedPrice<'_, '_>,
) -> Result<(), Box<dyn Error>> {
    let observed = observation_from_deployed_evidence(id, finding, &fixture.resource, deployed)?;
    assert_eq!(
        classify(observed, Some(scoped.price())),
        Classification::NoMatch
    );
    let input = DeployedPolicyInput {
        id,
        finding,
        resource: &fixture.resource,
        evidence: deployed,
    };
    let batch = assess_deployed_batch(&[input], &[scoped.price()])?;
    assert!(batch.items.is_empty());
    assert_eq!(
        encode_deployed_scoped_savings(
            input,
            view,
            log,
            &fixture.index,
            fixture.evidence()?,
            safe,
            BillingPeriod::Monthly,
        )?,
        None
    );
    assert_eq!(
        encode_batch_scoped_savings(&batch, &[*scoped], view, log, safe, BillingPeriod::Monthly,)?,
        None
    );
    Ok(())
}

fn assert_boundaries<'data>(
    fixture: &Fixture,
    id: CheckId,
    finding: &Finding,
    view: &AssessmentView<'data>,
    log: &FindingLog,
    safe: &ShareSafeReport<'data>,
    deployed: &DeployedBalancerEvidence<'static>,
    scoped: &ScopedPrice<'_, '_>,
) -> Result<(), Box<dyn Error>> {
    let observed = observation_from_deployed_evidence(id, finding, &fixture.resource, deployed)?;
    let mut below = observed;
    below
        .signal
        .as_mut()
        .ok_or_else(|| std::io::Error::other("deployed signal is missing"))?
        .count = -1;
    assert_eq!(
        classify(below, None),
        Classification::Unknown(NotAssessedReason::InvalidSignal)
    );

    let short_interval = Interval {
        end_ms: interval().end_ms - 2,
        ..interval()
    };
    let short = match id {
        CheckId::LoadBalancerNoTargets => DeployedBalancerEvidence {
            target_groups_interval: Some(short_interval),
            target_health_interval: Some(short_interval),
            ..*deployed
        },
        CheckId::LoadBalancerEmptyListeners => DeployedBalancerEvidence {
            load_balancer_interval: Some(short_interval),
            listeners_interval: Some(short_interval),
            ..*deployed
        },
    };
    assert_adverse(
        fixture,
        id,
        finding,
        view,
        log,
        safe,
        &short,
        scoped,
        NotAssessedReason::InsufficientLookback,
    )?;

    let long_interval = Interval {
        end_ms: interval().end_ms + 1,
        ..interval()
    };
    let long = match id {
        CheckId::LoadBalancerNoTargets => DeployedBalancerEvidence {
            target_groups_interval: Some(long_interval),
            target_health_interval: Some(long_interval),
            ..*deployed
        },
        CheckId::LoadBalancerEmptyListeners => DeployedBalancerEvidence {
            load_balancer_interval: Some(long_interval),
            listeners_interval: Some(long_interval),
            ..*deployed
        },
    };
    assert_adverse(
        fixture,
        id,
        finding,
        view,
        log,
        safe,
        &long,
        scoped,
        NotAssessedReason::InvalidInterval,
    )?;
    Ok(())
}

#[test]
fn deployed_public_consumers_publish_only_complete_empty_examples() -> Result<(), Box<dyn Error>> {
    for id in CheckId::ALL {
        let fixture = Fixture::new()?;
        let finding = finding(id, &fixture.resource)?;
        let view = report_view(&finding, &fixture.resource)?;
        let log = finding_log(&finding)?;
        let safe = safe_report(&view)?;
        let deployed = deployed();
        let scoped = scoped_price(&fixture, id, &finding, &view, &log, &deployed)?;

        assert_valid(
            &fixture, id, &finding, &view, &log, &safe, &deployed, &scoped,
        )?;

        let excluded_roles = match id {
            CheckId::LoadBalancerNoTargets => [RoleEvidence::Failover, RoleEvidence::WarmTarget],
            CheckId::LoadBalancerEmptyListeners => [
                RoleEvidence::HealthCheckListener,
                RoleEvidence::SharedListener,
            ],
        };
        for role in excluded_roles {
            let excluded = DeployedBalancerEvidence {
                role_evidence: role,
                ..deployed
            };
            let excluded_scoped = scoped_price(&fixture, id, &finding, &view, &log, &excluded)?;
            let observation =
                observation_from_deployed_evidence(id, &finding, &fixture.resource, &excluded)?;
            let expected = match role {
                RoleEvidence::Failover => Decision::Excluded(Exclusion::Failover),
                RoleEvidence::WarmTarget => Decision::Excluded(Exclusion::WarmTarget),
                RoleEvidence::HealthCheckListener => {
                    Decision::Excluded(Exclusion::HealthCheckListener)
                }
                RoleEvidence::SharedListener => Decision::Excluded(Exclusion::SharedListener),
                RoleEvidence::Applicable | RoleEvidence::Unknown => {
                    return Err(std::io::Error::other("invalid test exclusion role").into());
                }
            };
            assert!(matches!(
                classify(observation, None),
                Classification::Match(Assessment {
                    decision,
                    pricing: Pricing::Unpriced(UnpricedReason::MissingPrice),
                    ..
                }) if decision == expected
            ));
            let input = DeployedPolicyInput {
                id,
                finding: &finding,
                resource: &fixture.resource,
                evidence: &excluded,
            };
            let batch = assess_deployed_batch(&[input], &[])?;
            assert_eq!(batch.items.len(), 1);
            assert_eq!(
                batch.items.first().and_then(|item| match item {
                    Item::Assessed(assessment)
                        if assessment.pricing
                            == Pricing::Unpriced(UnpricedReason::MissingPrice) =>
                    {
                        Some(assessment.decision)
                    }
                    _ => None,
                }),
                Some(expected)
            );
            assert_eq!(
                encode_deployed_scoped_savings(
                    input,
                    &view,
                    &log,
                    &fixture.index,
                    fixture.evidence()?,
                    &safe,
                    BillingPeriod::Monthly,
                )?,
                None
            );
            assert_eq!(
                encode_batch_scoped_savings(
                    &batch,
                    &[],
                    &view,
                    &log,
                    &safe,
                    BillingPeriod::Monthly,
                )?,
                None
            );
            assert_eq!(excluded_scoped.price().subject, finding.observation_key());
        }

        if id == CheckId::LoadBalancerNoTargets {
            let missing_target_count = DeployedBalancerEvidence {
                target_groups: Some(&MISSING_TARGET_HEALTH),
                ..deployed
            };
            assert_adverse(
                &fixture,
                id,
                &finding,
                &view,
                &log,
                &safe,
                &missing_target_count,
                &scoped,
                NotAssessedReason::IncompleteScope,
            )?;
        }

        assert_unpriced(&fixture, id, &finding, &deployed)?;

        let missing_source = match id {
            CheckId::LoadBalancerNoTargets => DeployedBalancerEvidence {
                target_groups: None,
                ..deployed
            },
            CheckId::LoadBalancerEmptyListeners => DeployedBalancerEvidence {
                load_balancer_observed: false,
                ..deployed
            },
        };
        assert_adverse(
            &fixture,
            id,
            &finding,
            &view,
            &log,
            &safe,
            &missing_source,
            &scoped,
            NotAssessedReason::MissingSource,
        )?;

        let missing_dependency = match id {
            CheckId::LoadBalancerNoTargets => DeployedBalancerEvidence {
                target_health_complete: false,
                ..deployed
            },
            CheckId::LoadBalancerEmptyListeners => DeployedBalancerEvidence {
                listeners_complete: false,
                ..deployed
            },
        };
        assert_adverse(
            &fixture,
            id,
            &finding,
            &view,
            &log,
            &safe,
            &missing_dependency,
            &scoped,
            NotAssessedReason::MissingDependencySource,
        )?;

        let missing_interval = match id {
            CheckId::LoadBalancerNoTargets => DeployedBalancerEvidence {
                target_health_interval: None,
                ..deployed
            },
            CheckId::LoadBalancerEmptyListeners => DeployedBalancerEvidence {
                listeners_interval: None,
                ..deployed
            },
        };
        assert_adverse(
            &fixture,
            id,
            &finding,
            &view,
            &log,
            &safe,
            &missing_interval,
            &scoped,
            NotAssessedReason::MissingInterval,
        )?;
        assert_no_match(
            &fixture,
            id,
            &finding,
            &view,
            &log,
            &safe,
            &active_deployed(id),
            &scoped,
        )?;
        assert_boundaries(
            &fixture, id, &finding, &view, &log, &safe, &deployed, &scoped,
        )?;

        assert_valid(
            &fixture, id, &finding, &view, &log, &safe, &deployed, &scoped,
        )?;
    }
    Ok(())
}

#[test]
fn deployed_batch_deduplicates_repeated_inputs_without_mixing_ids() -> Result<(), Box<dyn Error>> {
    let fixture = Fixture::new()?;
    let first = finding(CheckId::LoadBalancerNoTargets, &fixture.resource)?;
    let second = finding(CheckId::LoadBalancerEmptyListeners, &fixture.resource)?;
    let deployed = deployed();
    let first_input = DeployedPolicyInput {
        id: CheckId::LoadBalancerNoTargets,
        finding: &first,
        resource: &fixture.resource,
        evidence: &deployed,
    };
    let second_input = DeployedPolicyInput {
        id: CheckId::LoadBalancerEmptyListeners,
        finding: &second,
        resource: &fixture.resource,
        evidence: &deployed,
    };
    let batch =
        assess_deployed_batch(&[first_input, second_input, first_input, second_input], &[])?;
    assert_eq!(batch.items.len(), 2);
    for (id, finding) in [
        (CheckId::LoadBalancerNoTargets, &first),
        (CheckId::LoadBalancerEmptyListeners, &second),
    ] {
        let mut matching = batch.items.iter().filter(|item| item.id() == id);
        let item = matching
            .next()
            .ok_or_else(|| std::io::Error::other("expected policy item is missing"))?;
        assert!(matching.next().is_none());
        assert_eq!(item.subject(), &finding.observation_key());
        assert!(matches!(
            item,
            Item::Assessed(assessment)
                if matches!(
                    &**assessment,
                    Assessment {
                        id: actual_id,
                        pricing: Pricing::Unpriced(UnpricedReason::MissingPrice),
                        ..
                    } if *actual_id == id
                )
        ));
        assert_eq!(item.amount_minor(), None);
    }
    Ok(())
}
