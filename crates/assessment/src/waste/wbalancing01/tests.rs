use super::core;
use super::*;
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    FindingLog, ObservationKey, ReasonCode,
};
use crate::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use crate::ops::networking_cost::{AddressOwnership, NetworkingCostError, NetworkingEvidence};
use crate::prices::p01::DecimalScaled;
use crate::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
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
use std::vec;
use std::vec::Vec;

const SUBJECT: u64 = 41;
const OTHER_SUBJECT: u64 = 42;
const SOURCE: &[u8] = b"inventory://finding";
const OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-12-19T00:00:00Z","products":{"LB-SKU":{"sku":"LB-SKU","attributes":{"regionCode":"us-east-1","servicecode":"AWSAppELB"}}},"terms":{"OnDemand":{"LB-SKU":{"LB-SKU.T1":{"sku":"LB-SKU","offerTermCode":"T1","effectiveDate":"2026-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"LB-SKU.T1.SharedRate":{"rateCode":"LB-SKU.T1.SharedRate","description":"load balancer hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"2"}}}}}}}}"#;
const REQUEST_OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-12-19T00:00:00Z","products":{"LB-SKU":{"sku":"LB-SKU","attributes":{"regionCode":"us-east-1","servicecode":"AWSAppELB"}}},"terms":{"OnDemand":{"LB-SKU":{"LB-SKU.T1":{"sku":"LB-SKU","offerTermCode":"T1","effectiveDate":"2026-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"LB-SKU.T1.SharedRate":{"rateCode":"LB-SKU.T1.SharedRate","description":"load balancer requests","unit":"Requests","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"2"}}}}}}}}"#;
const CUTOVER_OFFER_ONE: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-12-22T00:00:00Z","products":{"LB-SKU":{"sku":"LB-SKU","attributes":{"regionCode":"us-east-1","servicecode":"AWSAppELB"}}},"terms":{"OnDemand":{"LB-SKU":{"LB-SKU.T1":{"sku":"LB-SKU","offerTermCode":"T1","effectiveDate":"2026-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"LB-SKU.T1.SharedRate":{"rateCode":"LB-SKU.T1.SharedRate","description":"load balancer hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"2"}}}},"LB-SKU.T2":{"sku":"LB-SKU","offerTermCode":"T2","effectiveDate":"2026-12-20T12:00:00Z","termAttributes":{},"priceDimensions":{"LB-SKU.T1.SharedRate":{"rateCode":"LB-SKU.T1.SharedRate","description":"load balancer hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"3"}}}}}}}}}"#;
const CUTOVER_OFFER_TWO: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-12-23T00:00:00Z","products":{"LB-SKU":{"sku":"LB-SKU","attributes":{"regionCode":"us-east-1","servicecode":"AWSAppELB"}}},"terms":{"OnDemand":{"LB-SKU":{"LB-SKU.T1":{"sku":"LB-SKU","offerTermCode":"T1","effectiveDate":"2026-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"LB-SKU.T1.SharedRate":{"rateCode":"LB-SKU.T1.SharedRate","description":"load balancer hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"4"}}}},"LB-SKU.T2":{"sku":"LB-SKU","offerTermCode":"T2","effectiveDate":"2026-12-21T12:00:00Z","termAttributes":{},"priceDimensions":{"LB-SKU.T1.SharedRate":{"rateCode":"LB-SKU.T1.SharedRate","description":"load balancer hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"5"}}}}}}}}}"#;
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
    fn new() -> Self {
        Self::with_offer(OFFER)
    }

    fn with_offer(offer: &[u8]) -> Self {
        Self::with_index_region(offer, "us-east-1")
    }

    fn with_index_region(offer: &[u8], index_region: &str) -> Self {
        Self {
            index: ingest_offer_file(Partition::Aws, Region::parse(index_region).unwrap(), offer)
                .unwrap(),
            resource: ResourceKey {
                account: AccountId::parse("123456789012").unwrap(),
                region: Region::parse("us-east-1").unwrap(),
                kind: InventoryKind::parse("AWS::ElasticLoadBalancingV2::LoadBalancer").unwrap(),
                id: ResourceId::parse("net-prod").unwrap(),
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
        }
    }

    fn evidence_at(&self, at: &str) -> NetworkingEvidence<'_> {
        NetworkingEvidence {
            resource: &self.resource,
            resources: &self.resources,
            components: &self.specs,
            bytes_spec: None,
            variable_bytes: None,
            ownership: AddressOwnership::Unattested,
            at: PriceInstant::parse(at).unwrap(),
        }
    }

    fn evidence(&self) -> NetworkingEvidence<'_> {
        self.evidence_at("2026-12-19T00:00:00Z")
    }

    fn try_price<'a>(
        &'a self,
        observed: &Observation<ObservationKey>,
        original: &Finding,
        view: &AssessmentView<'_>,
        log: &FindingLog,
    ) -> Result<ScopedPrice<'a, 'a>, PricingAdapterError> {
        self.try_price_at(observed, original, view, log, self.evidence())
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
    ) -> ScopedPrice<'a, 'a> {
        self.try_price_at(observed, original, view, log, self.evidence_at(at))
            .unwrap()
    }

    fn price<'a>(
        &'a self,
        observed: &Observation<ObservationKey>,
        original: &Finding,
        view: &AssessmentView<'_>,
        log: &FindingLog,
    ) -> ScopedPrice<'a, 'a> {
        self.try_price(observed, original, view, log).unwrap()
    }
}

fn interval() -> Interval {
    Interval {
        start_ms: 100,
        end_ms: 100 + core::LOOKBACK_MS,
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
        protection: Protection::None,
    }
}

fn price(observation: &Observation<u64>) -> Price<u64> {
    Price {
        id: observation.id,
        subject: observation.subject,
        interval: observation.interval.unwrap(),
        unit: PriceUnit::LoadBalancerHours,
        source: PriceSource::AwsPriceList,
        provenance: observation.provenance,
        quantity_scaled: 3 * core::MONEY_SCALE,
        rate_minor_per_scaled_hour: 2 * core::MONEY_SCALE,
        amount_minor: 6 * core::MONEY_SCALE,
    }
}

fn assessment<S: Copy + PartialEq>(
    observation: Observation<S>,
    price: Option<Price<S>>,
) -> Assessment<S> {
    match classify(observation, price) {
        Classification::Match(assessment) => assessment,
        _ => panic!("expected match"),
    }
}

fn assert_unknown(observation: Observation<u64>, expected: NotAssessedReason) {
    assert_eq!(
        classify(observation, None),
        Classification::Unknown(expected)
    );
    let batch = assess_batch(&[observation], &[]).unwrap();
    assert_eq!(batch.items.len(), 1);
    assert_eq!(batch.items[0].id(), observation.id);
    assert_eq!(batch.items[0].amount_minor(), None);
    assert_eq!(
        batch.items[0],
        Item::Unknown {
            id: observation.id,
            subject: observation.subject,
            reason: expected,
        }
    );
}

fn assert_unpriced(observation: Observation<u64>, price: Price<u64>, expected: UnpricedReason) {
    let result = assessment(observation, Some(price));
    assert_eq!(result.id, observation.id);
    assert_eq!(result.pricing, Pricing::Unpriced(expected));
    assert_eq!(result.decision, Decision::NotAssessed);
    let batch = assess_batch(&[observation], &[price]).unwrap();
    assert_eq!(batch.items.len(), 1);
    assert_eq!(batch.items[0].amount_minor(), None);
}

#[test]
fn table_driven_policies_have_distinct_stable_contracts() {
    assert_ne!(CheckId::ALL[0].as_str(), CheckId::ALL[1].as_str());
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
            }
            CheckId::LoadBalancerEmptyListeners => {
                assert_eq!(policy.core.source, AwsSource::DescribeLoadBalancers);
                assert_eq!(policy.core.dependency_source, AwsSource::DescribeListeners);
            }
        }
        assert_eq!(
            policy.exclusions,
            [Exclusion::Protection, Exclusion::RetentionLock]
        );
        assert!(!policy.units.is_empty());
        assert!(!policy.evidenced_signal.is_empty());
        assert!(!policy.remediation_guidance.is_empty());
    }
    assert_eq!(
        CheckId::ALL[0].policy().core.unit,
        SignalUnit::RegisteredTargets
    );
    assert_eq!(CheckId::ALL[1].policy().core.unit, SignalUnit::Listeners);
    assert_ne!(
        CheckId::ALL[0].policy().remediation,
        CheckId::ALL[1].policy().remediation
    );
}

#[test]
fn deployed_examples_isolate_id_evidence_and_production_price() {
    for id in CheckId::ALL {
        let fixture = PricingFixture::new();
        let finding = report_finding(id, &fixture.resource);
        let view = report_view(&finding, &fixture.resource);
        let log = finding_log(&finding);
        let observed = observation(id, finding.observation_key());
        let scoped = fixture.price(&observed, &finding, &view, &log);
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
        let result = assessment(observed, Some(priced));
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

        let batch = assess_batch(&[observed], &[priced]).unwrap();
        assert_eq!(batch.items, vec![Item::Assessed(result)]);
        assert_eq!(batch.items[0].amount_minor(), Some(6 * core::MONEY_SCALE));

        let wrong_id = if id == CheckId::ALL[0] {
            CheckId::ALL[1]
        } else {
            CheckId::ALL[0]
        };
        let cross_id = assessment(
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
}

#[test]
fn deployed_cutover_offers_select_the_rate_effective_at_the_observation_instant() {
    for id in CheckId::ALL {
        let fixture = PricingFixture::with_offer(CUTOVER_OFFER_ONE);
        let finding = report_finding(id, &fixture.resource);
        let view = report_view(&finding, &fixture.resource);
        let log = finding_log(&finding);
        let observed = observation(id, finding.observation_key());

        let before = fixture.price_at(&observed, &finding, &view, &log, "2026-12-20T11:59:59Z");
        assert_eq!(before.rate().term_type(), "OnDemand");
        assert_eq!(before.rate().offer_term_code(), "T1");
        assert_eq!(
            before.rate().effective_interval().starts_at(),
            PriceInstant::parse("2026-01-01T00:00:00Z").unwrap()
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

        let cutover = fixture.price_at(&observed, &finding, &view, &log, "2026-12-20T12:00:00Z");
        assert_eq!(cutover.rate().offer_term_code(), "T2");
        assert_eq!(
            cutover.rate().effective_interval().starts_at(),
            PriceInstant::parse("2026-12-20T12:00:00Z").unwrap()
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
            Some(PriceInstant::parse("2026-12-20T12:00:00Z").unwrap())
        );
        let after = fixture.price_at(&observed, &finding, &view, &log, "2026-12-20T12:00:01Z");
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

        let second_offer = PricingFixture::with_offer(CUTOVER_OFFER_TWO);
        let before_second_cutover =
            second_offer.price_at(&observed, &finding, &view, &log, "2026-12-21T11:59:59Z");
        assert_eq!(before_second_cutover.rate().offer_term_code(), "T1");
        assert_eq!(
            before_second_cutover
                .rate()
                .effective_interval()
                .starts_at(),
            PriceInstant::parse("2026-01-01T00:00:00Z").unwrap()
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
            Some(PriceInstant::parse("2026-12-21T12:00:00Z").unwrap())
        );
        assert_eq!(
            before_second_cutover.rate().amount().currency(),
            crate::prices::p01::Currency::USD
        );
        let second_cutover =
            second_offer.price_at(&observed, &finding, &view, &log, "2026-12-21T12:00:00Z");
        assert_eq!(second_cutover.rate().offer_term_code(), "T2");
        assert_eq!(
            second_cutover.rate().effective_interval().starts_at(),
            PriceInstant::parse("2026-12-21T12:00:00Z").unwrap()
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
        let recovered =
            second_offer.price_at(&observed, &finding, &view, &log, "2026-12-21T12:00:01Z");
        assert_eq!(recovered.rate().offer_term_code(), "T2");
        assert_eq!(
            recovered.rate().effective_interval().starts_at(),
            PriceInstant::parse("2026-12-21T12:00:00Z").unwrap()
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
            second_offer.price_at(&observed, &finding, &view, &log, "2026-12-20T12:00:00Z");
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
            PriceInstant::parse("2026-01-01T00:00:00Z").unwrap()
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
            Some(PriceInstant::parse("2026-12-21T12:00:00Z").unwrap())
        );
        let rejected_after_first_offer_cutover =
            fixture.price_at(&observed, &finding, &view, &log, "2026-12-21T12:00:00Z");
        assert_eq!(
            rejected_after_first_offer_cutover.price().amount_minor,
            9 * core::MONEY_SCALE
        );
        assert_eq!(
            rejected_after_first_offer_cutover.rate().offer_term_code(),
            "T2"
        );
        assert_eq!(
            rejected_after_first_offer_cutover
                .rate()
                .effective_interval()
                .starts_at(),
            PriceInstant::parse("2026-12-20T12:00:00Z").unwrap()
        );
    }
}

#[test]
fn missing_price_is_explicitly_unpriced_not_a_billing_claim() {
    for id in CheckId::ALL {
        let observed = observation(id, SUBJECT);
        let result = assessment(observed, None);
        assert_eq!(
            result.pricing,
            Pricing::Unpriced(UnpricedReason::MissingPrice)
        );
        assert_eq!(result.decision, Decision::NotAssessed);
        let batch = assess_batch(&[observed], &[]).unwrap();
        assert_eq!(batch.items[0].amount_minor(), None);
    }
}

#[test]
fn removed_required_fields_are_unknown_immediately_after_success() {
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
        let mut changed = valid;
        changed.dependency_source = None;
        cases.push((changed, NotAssessedReason::MissingDependencySource));
        let mut changed = valid;
        changed.provenance = None;
        cases.push((changed, NotAssessedReason::MissingProvenance));
        let mut changed = valid;
        changed.interval = None;
        cases.push((changed, NotAssessedReason::MissingInterval));
        let mut changed = valid;
        changed.interval.as_mut().unwrap().complete = false;
        cases.push((changed, NotAssessedReason::IncompleteInterval));
        let mut changed = valid;
        changed.interval = Some(Interval {
            start_ms: 9,
            end_ms: 9,
            complete: true,
        });
        cases.push((changed, NotAssessedReason::InvalidInterval));
        let mut changed = valid;
        changed.interval.as_mut().unwrap().end_ms -= 1;
        cases.push((changed, NotAssessedReason::InsufficientLookback));
        let mut changed = valid;
        changed.scope = EvidenceScope::Partial;
        cases.push((changed, NotAssessedReason::IncompleteScope));
        let mut changed = valid;
        changed.scope = EvidenceScope::Unknown;
        cases.push((changed, NotAssessedReason::IncompleteScope));
        let mut changed = valid;
        changed.signal = None;
        cases.push((changed, NotAssessedReason::MissingSignal));
        let mut changed = valid;
        changed.signal.as_mut().unwrap().count = -1;
        cases.push((changed, NotAssessedReason::InvalidSignal));

        for (changed, reason) in cases {
            assert_unknown(changed, reason);
        }
        assert!(matches!(
            classify(valid, Some(valid_price)),
            Classification::Match(_)
        ));
    }
}

#[test]
fn active_counterexamples_never_match_or_publish() {
    for id in CheckId::ALL {
        let valid = observation(id, SUBJECT);
        let mut cases = Vec::new();
        let mut changed = valid;
        changed.signal.as_mut().unwrap().count = 1;
        cases.push(changed);
        let mut changed = valid;
        changed.kind = Kind::Other;
        cases.push(changed);
        let mut changed = valid;
        changed.source = Some(AwsSource::Other);
        cases.push(changed);
        let mut changed = valid;
        changed.dependency_source = Some(AwsSource::Other);
        cases.push(changed);
        let mut changed = valid;
        changed.source = valid.dependency_source;
        changed.dependency_source = valid.source;
        cases.push(changed);
        let mut changed = valid;
        changed.signal.as_mut().unwrap().unit = if id == CheckId::ALL[0] {
            SignalUnit::Listeners
        } else {
            SignalUnit::RegisteredTargets
        };
        cases.push(changed);
        for changed in cases {
            assert_eq!(
                classify(changed, Some(price(&valid))),
                Classification::NoMatch
            );
            assert!(
                assess_batch(&[changed], &[price(&valid)])
                    .unwrap()
                    .items
                    .is_empty()
            );
        }
    }
}

#[test]
fn exact_threshold_and_lookback_boundaries_are_deterministic() {
    for id in CheckId::ALL {
        let valid = observation(id, SUBJECT);
        let mut below = valid;
        below.signal.as_mut().unwrap().count = -1;
        assert_eq!(
            classify(below, None),
            Classification::Unknown(NotAssessedReason::InvalidSignal)
        );
        assert!(matches!(classify(valid, None), Classification::Match(_)));
        let mut above = valid;
        above.signal.as_mut().unwrap().count = 1;
        assert_eq!(classify(above, None), Classification::NoMatch);

        let mut short = valid;
        short.interval.as_mut().unwrap().end_ms -= 1;
        assert_eq!(
            classify(short, None),
            Classification::Unknown(NotAssessedReason::InsufficientLookback)
        );
        assert!(matches!(classify(valid, None), Classification::Match(_)));
        let mut longer = valid;
        longer.interval.as_mut().unwrap().end_ms += 1;
        assert!(matches!(classify(longer, None), Classification::Match(_)));
    }
}

#[test]
fn price_join_rejects_every_unproven_binding() {
    for id in CheckId::ALL {
        let observed = observation(id, SUBJECT);
        let valid = price(&observed);
        let mut cases = Vec::new();
        let mut changed = valid;
        changed.subject = OTHER_SUBJECT;
        cases.push((changed, UnpricedReason::SubjectMismatch));
        let mut changed = valid;
        changed.id = if id == CheckId::ALL[0] {
            CheckId::ALL[1]
        } else {
            CheckId::ALL[0]
        };
        cases.push((changed, UnpricedReason::CheckMismatch));
        let mut changed = valid;
        changed.interval.end_ms += 1;
        cases.push((changed, UnpricedReason::IntervalMismatch));
        let mut changed = valid;
        changed.unit = PriceUnit::Other;
        cases.push((changed, UnpricedReason::UnitMismatch));
        let mut changed = valid;
        changed.source = PriceSource::Unknown;
        cases.push((changed, UnpricedReason::UnknownSource));
        let mut changed = valid;
        changed.provenance = None;
        cases.push((changed, UnpricedReason::MissingProvenance));
        let mut changed = valid;
        changed.provenance = Some(provenance(99));
        cases.push((changed, UnpricedReason::ProvenanceMismatch));
        let mut changed = valid;
        changed.quantity_scaled = -1;
        cases.push((changed, UnpricedReason::InvalidQuantity));
        let mut changed = valid;
        changed.rate_minor_per_scaled_hour = -1;
        cases.push((changed, UnpricedReason::InvalidQuantity));
        let mut changed = valid;
        changed.amount_minor = -1;
        cases.push((changed, UnpricedReason::InvalidAmount));
        let mut changed = valid;
        changed.quantity_scaled = i128::MAX;
        changed.rate_minor_per_scaled_hour = 2;
        cases.push((changed, UnpricedReason::AmountOverflow));
        let mut changed = valid;
        changed.quantity_scaled = 1;
        changed.rate_minor_per_scaled_hour = 1;
        changed.amount_minor = 0;
        cases.push((changed, UnpricedReason::InexactAmount));
        let mut changed = valid;
        changed.amount_minor += core::MONEY_SCALE;
        cases.push((changed, UnpricedReason::AmountQuantityMismatch));
        for (changed, reason) in cases {
            assert_unpriced(observed, changed, reason);
        }
    }
}

#[test]
fn credible_zero_is_distinct_from_unknown_and_no_match() {
    for id in CheckId::ALL {
        let observed = observation(id, SUBJECT);
        let mut zero = price(&observed);
        zero.quantity_scaled = 0;
        zero.amount_minor = 0;
        let result = assessment(observed, Some(zero));
        assert_eq!(result.decision, Decision::NoSavings);
        assert_eq!(result.pricing, Pricing::Priced(zero));
        assert_eq!(assessment(observed, None).decision, Decision::NotAssessed);
    }
}

#[test]
fn protection_and_retention_block_cleanup_recommendation() {
    for id in CheckId::ALL {
        for (protection, expected) in [
            (Protection::Protected, Decision::Protected),
            (Protection::RetentionLocked, Decision::RetentionBlocked),
        ] {
            let mut observed = observation(id, SUBJECT);
            observed.protection = protection;
            let result = assessment(observed, Some(price(&observed)));
            assert_eq!(result.decision, expected);
            assert_ne!(result.decision, Decision::RemediationRecommended);
        }
    }
}

#[test]
fn duplicates_conflicts_reordering_and_recovery_preserve_one_result() {
    for id in CheckId::ALL {
        let observed = observation(id, SUBJECT);
        let priced = price(&observed);
        let duplicate = assess_batch(&[observed, observed], &[priced, priced]).unwrap();
        assert_eq!(duplicate.items.len(), 1);
        assert_eq!(duplicate.items[0].amount_minor(), Some(priced.amount_minor));

        let mut conflicting_observation = observed;
        conflicting_observation.provenance = Some(provenance(99));
        let conflict = assess_batch(&[observed, conflicting_observation], &[priced]).unwrap();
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
        let conflict = assess_batch(&[observed], &[priced, conflicting_price]).unwrap();
        assert_eq!(conflict.items.len(), 1);
        assert_eq!(conflict.items[0].amount_minor(), None);
        assert!(matches!(
            &conflict.items[0],
            Item::Assessed(Assessment {
                pricing: Pricing::Unpriced(UnpricedReason::ConflictingPrice),
                ..
            })
        ));

        let first = observation(id, SUBJECT);
        let second = observation(id, OTHER_SUBJECT);
        let first_price = price(&first);
        let second_price = price(&second);
        let forward = assess_batch(&[first, second], &[first_price, second_price]).unwrap();
        let reverse = assess_batch(&[second, first], &[second_price, first_price]).unwrap();
        assert_eq!(forward, reverse);
        assert_eq!(forward.items.len(), 2);

        let mut removed = first;
        removed.interval = None;
        let after_removal = assess_batch(&[removed], &[first_price]).unwrap();
        assert_eq!(after_removal.items[0].amount_minor(), None);
        let recovered = assess_batch(&[first], &[first_price]).unwrap();
        assert_eq!(
            recovered.items[0].amount_minor(),
            forward.items[0].amount_minor()
        );
    }
}

#[test]
fn two_ids_for_one_subject_do_not_share_price_or_double_count() {
    let targets = observation(CheckId::ALL[0], SUBJECT);
    let listeners = observation(CheckId::ALL[1], SUBJECT);
    let targets_price = price(&targets);
    let listeners_price = price(&listeners);
    let batch = assess_batch(
        &[targets, listeners, targets, listeners],
        &[
            targets_price,
            listeners_price,
            targets_price,
            listeners_price,
        ],
    )
    .unwrap();
    assert_eq!(batch.items.len(), 2);
    assert_eq!(batch.items[0].id(), CheckId::ALL[0]);
    assert_eq!(batch.items[1].id(), CheckId::ALL[1]);
    assert_eq!(
        batch.items[0].amount_minor(),
        Some(targets_price.amount_minor)
    );
    assert_eq!(
        batch.items[1].amount_minor(),
        Some(listeners_price.amount_minor)
    );
}

#[test]
fn production_adapter_rejects_non_hour_units() {
    let fixture = PricingFixture::with_offer(REQUEST_OFFER);
    let finding = report_finding(CheckId::ALL[0], &fixture.resource);
    let view = report_view(&finding, &fixture.resource);
    let log = finding_log(&finding);
    let observed = observation(CheckId::ALL[0], finding.observation_key());
    assert!(matches!(
        fixture.try_price(&observed, &finding, &view, &log),
        Err(PricingAdapterError::Networking(NetworkingCostError::Price(
            NetworkingPriceError::UnsupportedFixedRate
        )))
    ));
}

#[test]
fn production_adapter_rejects_wrong_scope_index_and_quantity() {
    let fixture = PricingFixture::new();
    let finding = report_finding(CheckId::ALL[0], &fixture.resource);
    let view = report_view(&finding, &fixture.resource);
    let log = finding_log(&finding);
    let observed = observation(CheckId::ALL[0], finding.observation_key());

    let mut wrong_service = PricingFixture::new();
    let spec = wrong_service
        .specs
        .iter_mut()
        .find(|spec| spec.component == NetworkingComponent::LoadBalancer)
        .unwrap();
    spec.service_code = "AmazonEC2";
    spec.dimensions = EC2_DIMENSIONS;
    assert!(matches!(
        wrong_service.try_price(&observed, &finding, &view, &log),
        Err(PricingAdapterError::MissingLoadBalancerRate)
    ));

    let wrong_region = PricingFixture::with_index_region(OFFER, "us-west-2");
    assert!(matches!(
        wrong_region.try_price(&observed, &finding, &view, &log),
        Err(PricingAdapterError::Networking(NetworkingCostError::Price(
            NetworkingPriceError::Resolution(ItemRateError::RegionAbsent)
        )))
    ));

    let mut negative_hours = PricingFixture::new();
    negative_hours.resources[0].hours = DecimalScaled::from_scaled(-1);
    assert!(matches!(
        negative_hours.try_price(&observed, &finding, &view, &log),
        Err(PricingAdapterError::Networking(
            NetworkingCostError::NegativeHours
        ))
    ));
}

fn report_finding(id: CheckId, resource: &ResourceKey) -> Finding {
    report_finding_at_period(id, resource, 17)
}

fn report_finding_at_period(id: CheckId, resource: &ResourceKey, period: u64) -> Finding {
    report_finding_with_evidence(id, resource, period, 17)
}

fn report_finding_with_evidence(
    id: CheckId,
    resource: &ResourceKey,
    period: u64,
    evidence: u8,
) -> Finding {
    report_finding_observed_at(id, resource, period, evidence, 1)
}

fn report_finding_observed_at(
    id: CheckId,
    resource: &ResourceKey,
    period: u64,
    evidence: u8,
    observed_at_ms: u64,
) -> Finding {
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, b"scope").unwrap(),
        CoverageClass::Fresh,
        ReasonCode::None,
        observed_at_ms,
        1000,
        AmountBasis::Gross {
            usd_micros: 6_000_000,
        },
    )
    .unwrap();
    Finding::new(
        id.as_str().as_bytes(),
        b"1",
        resource.id.as_str().as_bytes(),
        SOURCE,
        EvidenceReference::from_bytes([evidence; 32]),
        period,
        envelope,
    )
    .unwrap()
}

fn finding_log(finding: &Finding) -> FindingLog {
    let mut log = FindingLog::new();
    log.record(finding).unwrap();
    log
}

fn report_view<'a>(finding: &'a Finding, resource: &'a ResourceKey) -> AssessmentView<'a> {
    let mut builder = ViewBuilder::new();
    add_report_section(&mut builder, "waste", finding, resource);
    builder.finish()
}

fn add_report_section<'a>(
    builder: &mut ViewBuilder<'a>,
    id: &'a str,
    finding: &'a Finding,
    resource: &'a ResourceKey,
) {
    let coverage = [ResourceCoverageEvidence::new(
        resource,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    builder
        .add_section(SectionInput {
            id,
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
        })
        .unwrap();
}

fn duplicate_report_view<'a>(
    finding: &'a Finding,
    first_resource: &'a ResourceKey,
    second_resource: &'a ResourceKey,
) -> AssessmentView<'a> {
    let mut builder = ViewBuilder::new();
    add_report_section(&mut builder, "a", finding, first_resource);
    add_report_section(&mut builder, "b", finding, second_resource);
    builder.finish()
}

fn assert_real_report_valid_then_adverse(id: CheckId) {
    let fixture = PricingFixture::new();
    let finding = report_finding(id, &fixture.resource);
    let view = report_view(&finding, &fixture.resource);
    let log = finding_log(&finding);
    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    let safe_report = share_view(&view, &policy).unwrap();
    let observed = observation(id, finding.observation_key());
    let scoped = fixture.price(&observed, &finding, &view, &log);

    let valid = classify(observed, Some(scoped.price()));
    let batch = assess_batch(&[observed], &[scoped.price()]).unwrap();
    let batch_csv = encode_batch_scoped_savings(
        &batch,
        &[scoped],
        &view,
        &log,
        &safe_report,
        BillingPeriod::Hourly,
    )
    .unwrap()
    .unwrap();
    assert!(batch_csv.ends_with("123456789012,2,USD,hourly,known\r\n"));
    let mut removed = observed;
    removed.interval = None;
    let adverse = assess_batch(&[observed, removed], &[scoped.price()]).unwrap();
    assert_eq!(adverse.items.len(), 1);
    assert_eq!(
        encode_batch_scoped_savings(
            &adverse,
            &[scoped],
            &view,
            &log,
            &safe_report,
            BillingPeriod::Hourly,
        )
        .unwrap(),
        None
    );
    assert!(matches!(valid, Classification::Match(_)));
    let valid_batch = assess_batch(&[observed], &[scoped.price()]).unwrap();
    assert_eq!(
        valid_batch.items[0].amount_minor(),
        Some(6 * core::MONEY_SCALE)
    );
    let csv = encode_scoped_savings(
        &view,
        &log,
        &safe_report,
        &valid,
        &scoped,
        BillingPeriod::Hourly,
    )
    .unwrap()
    .unwrap();
    assert!(csv.ends_with("123456789012,2,USD,hourly,known\r\n"));
    let duplicate_batch =
        assess_batch(&[observed, observed], &[scoped.price(), scoped.price()]).unwrap();
    assert_eq!(duplicate_batch, valid_batch);
    assert_eq!(
        encode_batch_scoped_savings(
            &duplicate_batch,
            &[scoped],
            &view,
            &log,
            &safe_report,
            BillingPeriod::Hourly,
        )
        .unwrap(),
        Some(csv.clone())
    );
    for period in [
        BillingPeriod::Daily,
        BillingPeriod::Weekly,
        BillingPeriod::Monthly,
        BillingPeriod::Quarterly,
        BillingPeriod::Annual,
    ] {
        assert_eq!(
            encode_scoped_savings(&view, &log, &safe_report, &valid, &scoped, period).unwrap(),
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
    let missing_batch = assess_batch(&[missing], &[scoped.price()]).unwrap();
    assert_eq!(missing_batch.items[0].amount_minor(), None);
    assert_eq!(
        encode_scoped_savings(
            &view,
            &log,
            &safe_report,
            &missing_classification,
            &scoped,
            BillingPeriod::Hourly,
        )
        .unwrap(),
        None
    );

    let recovered = classify(observed, Some(scoped.price()));
    let recovered_csv = encode_scoped_savings(
        &view,
        &log,
        &safe_report,
        &recovered,
        &scoped,
        BillingPeriod::Hourly,
    )
    .unwrap()
    .unwrap();
    assert_eq!(recovered_csv, csv);

    let mut active = observed;
    active.signal.as_mut().unwrap().count = 1;
    let active_classification = classify(active, Some(scoped.price()));
    assert_eq!(active_classification, Classification::NoMatch);
    assert!(
        assess_batch(&[active], &[scoped.price()])
            .unwrap()
            .items
            .is_empty()
    );
    assert_eq!(
        encode_scoped_savings(
            &view,
            &log,
            &safe_report,
            &active_classification,
            &scoped,
            BillingPeriod::Hourly,
        )
        .unwrap(),
        None
    );
}

#[test]
fn real_findings_and_savings_csv_publish_valid_then_block_each_adverse_id() {
    for id in CheckId::ALL {
        assert_real_report_valid_then_adverse(id);
    }
}

#[test]
fn batch_consumer_projects_both_policy_ids_from_the_shared_current_view() {
    let fixture = PricingFixture::new();
    let targets = report_finding(CheckId::LoadBalancerNoTargets, &fixture.resource);
    let listeners = report_finding(CheckId::LoadBalancerEmptyListeners, &fixture.resource);
    let mut log = FindingLog::new();
    log.record(&targets).unwrap();
    log.record(&listeners).unwrap();

    let mut builder = ViewBuilder::new();
    add_report_section(&mut builder, "targets", &targets, &fixture.resource);
    add_report_section(&mut builder, "listeners", &listeners, &fixture.resource);
    let view = builder.finish();
    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    let safe_report = share_view(&view, &policy).unwrap();

    let targets_observation =
        observation(CheckId::LoadBalancerNoTargets, targets.observation_key());
    let listeners_observation = observation(
        CheckId::LoadBalancerEmptyListeners,
        listeners.observation_key(),
    );
    let targets_price = fixture.price(&targets_observation, &targets, &view, &log);
    let listeners_price = fixture.price(&listeners_observation, &listeners, &view, &log);
    let batch = assess_batch(
        &[targets_observation, listeners_observation],
        &[targets_price.price(), listeners_price.price()],
    )
    .unwrap();
    let csv = encode_batch_scoped_savings(
        &batch,
        &[targets_price, listeners_price],
        &view,
        &log,
        &safe_report,
        BillingPeriod::Hourly,
    )
    .unwrap()
    .unwrap();
    assert_eq!(csv.lines().count(), 3);
    assert_eq!(csv.matches(",2,USD,hourly,known").count(), 2);
    assert_eq!(
        encode_batch_scoped_savings(
            &batch,
            &[targets_price],
            &view,
            &log,
            &safe_report,
            BillingPeriod::Hourly,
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
            BillingPeriod::Hourly,
        ),
        Err(BatchSavingsError::AmbiguousScopedPrice)
    );
}

#[test]
fn real_cross_resource_and_cross_period_prices_are_rejected_for_each_id() {
    for id in CheckId::ALL {
        let fixture = PricingFixture::new();
        let finding = report_finding(id, &fixture.resource);
        let view = report_view(&finding, &fixture.resource);
        let log = finding_log(&finding);
        let observed = observation(id, finding.observation_key());
        let scoped = fixture.price(&observed, &finding, &view, &log);
        let valid = classify(observed, Some(scoped.price()));
        assert!(matches!(valid, Classification::Match(_)));
        assert_eq!(scoped.resource(), &fixture.resource);
        assert_eq!(scoped.period(), 17);

        let crossed_resource = ResourceKey {
            account: AccountId::parse("210987654321").unwrap(),
            region: Region::parse("us-west-2").unwrap(),
            kind: InventoryKind::parse("AWS::ElasticLoadBalancingV2::LoadBalancer").unwrap(),
            id: ResourceId::parse("net-prod").unwrap(),
        };
        let crossed_finding = report_finding(id, &crossed_resource);
        assert_eq!(crossed_finding.stable_id(), finding.stable_id());
        let crossed_view = report_view(&crossed_finding, &crossed_resource);
        let crossed_log = finding_log(&crossed_finding);
        assert!(matches!(
            fixture.try_price(&observed, &finding, &crossed_view, &crossed_log),
            Err(PricingAdapterError::Identity(
                IdentityError::ResourceMismatch
            ))
        ));
        let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
        let crossed_safe = share_view(&crossed_view, &policy).unwrap();
        assert!(matches!(
            encode_scoped_savings(
                &crossed_view,
                &crossed_log,
                &crossed_safe,
                &valid,
                &scoped,
                BillingPeriod::Hourly,
            ),
            Err(SavingsReportError::Identity(
                IdentityError::ResourceMismatch
            ))
        ));

        let later_finding = report_finding_at_period(id, &fixture.resource, 18);
        assert_eq!(later_finding.stable_id(), finding.stable_id());
        assert_ne!(later_finding.observation_key(), finding.observation_key());
        let later_view = report_view(&later_finding, &fixture.resource);
        let later_log = finding_log(&later_finding);
        let later_safe = share_view(&later_view, &policy).unwrap();
        assert!(matches!(
            fixture.try_price(&observed, &finding, &later_view, &later_log),
            Err(PricingAdapterError::Identity(IdentityError::PeriodMismatch))
        ));
        assert!(matches!(
            encode_scoped_savings(
                &later_view,
                &later_log,
                &later_safe,
                &valid,
                &scoped,
                BillingPeriod::Hourly,
            ),
            Err(SavingsReportError::Identity(IdentityError::PeriodMismatch))
        ));
    }
}

#[test]
fn same_period_replacement_and_view_log_divergence_reject_old_prices() {
    for id in CheckId::ALL {
        let fixture = PricingFixture::new();
        let original = report_finding(id, &fixture.resource);
        let original_view = report_view(&original, &fixture.resource);
        let original_log = finding_log(&original);
        let observed = observation(id, original.observation_key());
        let scoped = fixture.price(&observed, &original, &original_view, &original_log);
        let valid = classify(observed, Some(scoped.price()));
        let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
        let original_safe = share_view(&original_view, &policy).unwrap();

        let replaced = report_finding_with_evidence(id, &fixture.resource, 17, 18);
        assert_eq!(replaced.stable_id(), original.stable_id());
        assert_eq!(replaced.observation_key(), original.observation_key());
        assert_ne!(
            replaced.selected_provenance().evidence_reference(),
            original.selected_provenance().evidence_reference()
        );
        let replaced_view = report_view(&replaced, &fixture.resource);
        let replaced_log = finding_log(&replaced);
        let replaced_safe = share_view(&replaced_view, &policy).unwrap();
        assert!(matches!(
            fixture.try_price(&observed, &original, &replaced_view, &replaced_log),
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
                BillingPeriod::Hourly,
            ),
            Err(SavingsReportError::Identity(
                IdentityError::EvidenceMismatch
            ))
        ));

        let reprovenanced = report_finding_observed_at(id, &fixture.resource, 17, 17, 1001);
        assert_eq!(reprovenanced.observation_key(), original.observation_key());
        assert_eq!(
            reprovenanced.selected_provenance().evidence_reference(),
            original.selected_provenance().evidence_reference()
        );
        assert_ne!(
            reprovenanced.selected_provenance().observation(),
            original.selected_provenance().observation()
        );
        let reprovenanced_view = report_view(&reprovenanced, &fixture.resource);
        let reprovenanced_log = finding_log(&reprovenanced);
        let reprovenanced_safe = share_view(&reprovenanced_view, &policy).unwrap();
        assert!(matches!(
            fixture.try_price(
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
                BillingPeriod::Hourly,
            ),
            Err(SavingsReportError::Identity(
                IdentityError::EvidenceMismatch
            ))
        ));

        assert!(matches!(
            fixture.try_price(&observed, &original, &original_view, &replaced_log),
            Err(PricingAdapterError::Identity(IdentityError::LogMismatch))
        ));
        assert!(matches!(
            encode_scoped_savings(
                &original_view,
                &replaced_log,
                &original_safe,
                &valid,
                &scoped,
                BillingPeriod::Hourly,
            ),
            Err(SavingsReportError::Identity(IdentityError::LogMismatch))
        ));
    }
}

#[test]
fn duplicate_resource_orderings_are_ambiguous_at_price_and_report_gates() {
    for id in CheckId::ALL {
        let fixture = PricingFixture::new();
        let finding = report_finding(id, &fixture.resource);
        let view = report_view(&finding, &fixture.resource);
        let log = finding_log(&finding);
        let observed = observation(id, finding.observation_key());
        let scoped = fixture.price(&observed, &finding, &view, &log);
        let valid = classify(observed, Some(scoped.price()));
        let other_resource = ResourceKey {
            account: AccountId::parse("210987654321").unwrap(),
            region: Region::parse("us-west-2").unwrap(),
            kind: InventoryKind::parse("AWS::ElasticLoadBalancingV2::LoadBalancer").unwrap(),
            id: ResourceId::parse("net-prod").unwrap(),
        };
        let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();

        for (first, second) in [
            (&fixture.resource, &other_resource),
            (&other_resource, &fixture.resource),
        ] {
            let duplicate_view = duplicate_report_view(&finding, first, second);
            let duplicate_safe = share_view(&duplicate_view, &policy).unwrap();
            assert!(matches!(
                fixture.try_price(&observed, &finding, &duplicate_view, &log),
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
                    BillingPeriod::Hourly,
                ),
                Err(SavingsReportError::Identity(
                    IdentityError::AmbiguousFinding
                ))
            ));
        }
    }
}

#[test]
fn consumer_input_bounds_are_enforced() {
    let observed = observation(CheckId::ALL[0], SUBJECT);
    let observations = vec![observed; core::MAX_OBSERVATIONS + 1];
    assert_eq!(
        assess_batch(&observations, &[]),
        Err(BatchError::TooManyObservations)
    );
    let priced = price(&observed);
    let prices = vec![priced; core::MAX_PRICES + 1];
    assert_eq!(assess_batch(&[], &prices), Err(BatchError::TooManyPrices));
}
