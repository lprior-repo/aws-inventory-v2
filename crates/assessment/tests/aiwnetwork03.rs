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

use inventory_assessment::prices::{
    p01::Currency,
    p02::{PriceInstant, ingest_offer_file},
    rate::{RateQuery, resolve_rate},
};
use inventory_assessment::report::redaction::RedactionPolicy;
use inventory_assessment::waste::wnetwork03::{
    BillingPartition, BlockReason, Consumer, Decision, DependencyScope, EvidenceSource, Interval,
    NetworkKind, Observation, PRICE_SCALE, PolicyId, Protection, ProvenQuantity, Provenance,
    Publication, Remediation, ReportConsumer, ReportError, ReportRequest, Request, Savings, Unit,
    UnknownReason, UnpricedReason, VPN_IDLE_BYTE_THRESHOLD, VPN_SERIES_DAYS, VpnSample, VpnSeries,
    assess,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;
use std::error::Error;
use std::fmt::{self, Debug};

const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

#[derive(Debug)]
struct TestError(&'static str);

impl fmt::Display for TestError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0)
    }
}

impl Error for TestError {}

fn unexpected(context: &'static str) -> Box<dyn Error> {
    Box::new(TestError(context))
}

fn require(condition: bool, context: &'static str) -> TestResult {
    if condition {
        Ok(())
    } else {
        Err(unexpected(context))
    }
}

fn require_eq<A, B>(actual: A, expected: B, context: &'static str) -> TestResult
where
    A: PartialEq<B> + Debug,
    B: Debug,
{
    if actual == expected {
        Ok(())
    } else {
        Err(unexpected(context))
    }
}

fn resource(policy: PolicyId, id: &str) -> TestResult<ResourceKey> {
    let kind = match policy {
        PolicyId::EmptyTransitGateway => "AWS::EC2::TransitGateway",
        PolicyId::VpnSustainedIdle => "AWS::EC2::VPNConnection",
    };
    Ok(ResourceKey {
        account: AccountId::parse(ACCOUNT)?,
        region: Region::parse(REGION)?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

fn subject(resource: &ResourceKey) -> TestResult<u64> {
    let digest = resource.digest();
    let bytes: [u8; 8] = digest.as_bytes()[..8].try_into()?;
    Ok(u64::from_be_bytes(bytes))
}

fn scope(resource: &ResourceKey) -> TestResult<DependencyScope> {
    let digest = blake3::hash(resource.region.as_str().as_bytes());
    let region = digest
        .as_bytes()
        .iter()
        .take(4)
        .fold(0u32, |value, byte| (value << 8) | u32::from(*byte));
    let account = resource.account.as_str().parse::<u64>()?;
    Ok(DependencyScope { account, region })
}

fn series(total: i128) -> VpnSeries {
    VpnSeries {
        samples: std::array::from_fn(|day| VpnSample {
            day_offset: day as u32,
            tunnels_up: 2,
            traffic_bytes: if day == 0 { total } else { 0 },
        }),
        present: [true; VPN_SERIES_DAYS],
    }
}

fn observation(policy: PolicyId, resource: &ResourceKey) -> TestResult<Observation> {
    let (kind, source, unit, provenance, lookback_ms) = match policy {
        PolicyId::EmptyTransitGateway => (
            NetworkKind::TransitGateway,
            EvidenceSource::Ec2TransitGatewayAttachments,
            Unit::Attachments,
            Provenance::AwsEc2Api,
            30_i64 * 86_400_000,
        ),
        PolicyId::VpnSustainedIdle => (
            NetworkKind::VpnConnection,
            EvidenceSource::CloudWatchVpnTunnelMetrics,
            Unit::Bytes,
            Provenance::AwsCloudWatch,
            30_i64 * 86_400_000,
        ),
    };
    let subject = subject(resource)?;
    let scope = scope(resource)?;
    let interval = Interval {
        start_ms: 0,
        end_ms: i64::try_from(lookback_ms)?,
    };
    Ok(Observation {
        policy,
        subject: Some(subject),
        kind: Some(kind),
        source: Some(source),
        unit: Some(unit),
        interval: Some(interval),
        subject_scope: Some(scope),
        dependency_scope: Some(scope),
        provenance: Some(provenance),
        attachments: (policy == PolicyId::EmptyTransitGateway).then_some(0),
        routes: (policy == PolicyId::EmptyTransitGateway).then_some(0),
        bytes: (policy == PolicyId::EmptyTransitGateway).then_some(0),
        series: (policy == PolicyId::VpnSustainedIdle).then(|| series(0)),
        protection: Some(Protection::Unprotected),
        quantity: Some(ProvenQuantity {
            amount_scaled: 10 * PRICE_SCALE,
            unit: Unit::Hours,
            source: EvidenceSource::BillingHoursLedger,
            provenance: Provenance::AwsBilling,
            scope,
            partition: BillingPartition {
                policy,
                subject,
                interval,
                scope,
            },
        }),
    })
}

fn request(policy: PolicyId, resource: &ResourceKey) -> TestResult<Request> {
    Ok(Request::new(observation(policy, resource)?, None))
}

fn resolved_request(policy: PolicyId, resource: &ResourceKey) -> TestResult<Request> {
    resolved_request_at(policy, resource, "5.0", 10 * PRICE_SCALE)
}

fn resolved_request_at(
    policy: PolicyId,
    resource: &ResourceKey,
    price: &str,
    quantity_scaled: i128,
) -> TestResult<Request> {
    let region = resource.region.clone();
    let region_code = region.as_str();
    let usage_type = match policy {
        PolicyId::EmptyTransitGateway => "USE1-TGW-Hours",
        PolicyId::VpnSustainedIdle => "USE1-VPN-Hours",
    };
    let offer = r#"{"formatVersion":"v1.0","publicationDate":"2026-12-19T00:00:00Z","products":{"NETWORK-SKU":{"sku":"NETWORK-SKU","attributes":{"regionCode":"__REGION__","servicecode":"AmazonVPC","usagetype":"__USAGE_TYPE__"}}},"terms":{"OnDemand":{"NETWORK-SKU":{"NETWORK-SKU.JRTCKXETXF":{"sku":"NETWORK-SKU","offerTermCode":"JRTCKXETXF","effectiveDate":"2026-12-19T00:00:00Z","termAttributes":{},"priceDimensions":{"NETWORK-SKU.JRTCKXETXF.Hours":{"rateCode":"NETWORK-SKU.JRTCKXETXF.Hours","description":"network hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"5.0"}}}}}}}}"#
        .replace("__REGION__", region_code)
        .replace("__USAGE_TYPE__", usage_type)
        .replace("\"USD\":\"5.0\"", &format!("\"USD\":\"{price}\""));
    let index = ingest_offer_file(Partition::Aws, region.clone(), offer.as_bytes())?;
    let dimensions = [
        ("regionCode", region_code),
        ("servicecode", "AmazonVPC"),
        ("usagetype", usage_type),
    ];
    let query = RateQuery {
        region: &region,
        sku: "NETWORK-SKU",
        dimensions: &dimensions,
        term_type: "OnDemand",
        dimension_code: "NETWORK-SKU.JRTCKXETXF.Hours",
        currency: Currency::USD,
        at: PriceInstant::parse("2026-12-19T00:00:00Z")?,
        tier: 0,
    };
    let resolved =
        resolve_rate(&index, query).map_err(|_| unexpected("valid rate fixture resolves"))?;
    let mut observed = observation(policy, resource)?;
    if let Some(quantity) = observed.quantity.as_mut() {
        quantity.amount_scaled = quantity_scaled;
    }
    Ok(Request::from_resolved_price(observed, resolved)
        .ok_or_else(|| unexpected("validated billing rate must bind to the policy"))?)
}

fn report_request(policy: PolicyId, resource: &ResourceKey) -> TestResult<ReportRequest> {
    Ok(ReportRequest::new(
        request(policy, resource)?,
        resource.clone(),
    )?)
}

fn report_request_with_billing_price(
    policy: PolicyId,
    resource: &ResourceKey,
) -> TestResult<ReportRequest> {
    Ok(ReportRequest::new(
        resolved_request(policy, resource)?,
        resource.clone(),
    )?)
}

#[test]
fn real_price_index_rate_is_required_for_billing_assessment() -> TestResult {
    for (policy, id) in [
        (PolicyId::EmptyTransitGateway, "priced-tgw"),
        (PolicyId::VpnSustainedIdle, "priced-vpn"),
    ] {
        let resource = resource(policy, id)?;
        let valid = report_request_with_billing_price(policy, &resource)?;
        let valid_observation = valid.request.observation;
        let mut consumer = ReportConsumer::new();
        let accepted = apply_report_one(&mut consumer, valid.clone())?;
        assert_publication_evidence(&accepted, &valid_observation)?;
        require_eq(
            accepted.decision,
            Decision::Match,
            "real billing evidence matches",
        )?;
        let priced = match accepted.savings {
            Savings::Priced(amount) => amount,
            _ => {
                return Err(unexpected(
                    "resolved billing rate must produce priced savings",
                ));
            }
        };
        require_eq(priced.minor(), 500_000_000_000, "resolved billing amount")?;
        require_eq(priced.currency(), *b"USD", "resolved billing currency")?;
        require_eq(priced.unit(), Unit::Hours, "resolved billing unit")?;
        require_eq(
            priced.rate_scaled(),
            50_000_000_000,
            "resolved billing rate",
        )?;
        require_eq(
            priced.quantity_scaled(),
            10 * PRICE_SCALE,
            "resolved usage quantity",
        )?;
        require_eq(
            priced.source(),
            EvidenceSource::BillingHoursLedger,
            "billing source",
        )?;
        require_eq(
            priced.provenance(),
            Provenance::AwsBilling,
            "billing provenance",
        )?;
        require_eq(
            priced.scope(),
            scope(&resource)?,
            "billing dependency scope",
        )?;
        assert_report_projection(&consumer, &[policy], &["50.694444"])?;
        require_eq(
            consumer.findings().count(),
            1,
            "only the policy finding is published",
        )?;
        let repeated = apply_report_one(&mut consumer, valid.clone())?;
        require_eq(
            repeated,
            accepted,
            "repeated real billing evidence preserves its publication",
        )?;
        require_eq(
            consumer.findings().count(),
            1,
            "repeated evidence is idempotent",
        )?;
        let mut adverse_observation = valid_observation;
        adverse_observation.dependency_scope = None;
        let adverse = report_request_for_observation(adverse_observation, &resource)?;
        let rejected = apply_report_one(&mut consumer, adverse)?;
        require_eq(
            rejected.decision,
            Decision::Unknown(UnknownReason::MissingDependencyScope),
            "missing scope rejects pricing",
        )?;
        require_eq(
            rejected.savings,
            Savings::NotAssessed,
            "adverse scope has no savings",
        )?;
        require_eq(
            consumer.findings().count(),
            1,
            "adverse finding replaces successful finding",
        )?;
        assert_report_projection(&consumer, &[policy], &[""])?;
        let recovered = apply_report_one(&mut consumer, valid)?;
        assert_publication_evidence(&recovered, &valid_observation)?;
        require_eq(
            recovered.savings,
            accepted.savings,
            "recovery restores the identical priced component",
        )?;
        assert_report_projection(&consumer, &[policy], &["50.694444"])?;
        require_eq(
            consumer.findings().count(),
            1,
            "recovery leaves one finding",
        )?;
        let publication = consumer
            .findings()
            .next()
            .ok_or_else(|| unexpected("recovered finding must exist"))?;
        require_eq(
            publication.policy,
            policy,
            "typed output retains policy identity",
        )?;
    }
    Ok(())
}

const fn priced_policy() -> RedactionPolicy<'static> {
    RedactionPolicy::new(&[], &[], &[]).with_cost_consent()
}

#[test]
fn sub_micro_billed_total_is_not_reported_as_gross() -> TestResult {
    for (policy, id) in [
        (PolicyId::EmptyTransitGateway, "sub-micro-tgw"),
        (PolicyId::VpnSustainedIdle, "sub-micro-vpn"),
    ] {
        let resource = resource(policy, id)?;
        let fractional = ReportRequest::new(
            resolved_request_at(policy, &resource, "0.000001", PRICE_SCALE / 2)?,
            resource.clone(),
        )?;
        let mut consumer = ReportConsumer::new();
        let publication = apply_report_one(&mut consumer, fractional)?;
        let priced = match publication.savings {
            Savings::Priced(amount) => amount,
            _ => return Err(unexpected("billed total must stay priced")),
        };
        require_eq(priced.minor(), 5_000, "half-hour total in scaled units")?;
        assert_report_projection(&consumer, &[policy], &[""])?;
    }
    Ok(())
}

fn report_request_for_observation(
    observation: Observation,
    resource: &ResourceKey,
) -> TestResult<ReportRequest> {
    Ok(ReportRequest::new(
        Request::new(observation, None),
        resource.clone(),
    )?)
}

fn apply_one(consumer: &mut Consumer, request: Request) -> TestResult<Publication> {
    let mut output = consumer.apply(&[request])?;
    require_eq(output.len(), 1, "consumer must return one publication")?;
    output
        .pop()
        .ok_or_else(|| unexpected("missing consumer publication"))
}

fn apply_report_one(
    consumer: &mut ReportConsumer,
    request: ReportRequest,
) -> TestResult<Publication> {
    let mut output = consumer.apply(&[request])?;
    require_eq(
        output.len(),
        1,
        "report consumer must return one publication",
    )?;
    output
        .pop()
        .ok_or_else(|| unexpected("missing report publication"))
}

fn assert_publication_evidence(publication: &Publication, expected: &Observation) -> TestResult {
    require_eq(publication.policy, expected.policy, "wrong policy")?;
    require_eq(publication.subject, expected.subject, "wrong subject")?;
    require_eq(publication.decision, Decision::Match, "expected a match")?;
    let evidence = publication
        .evidence
        .ok_or_else(|| unexpected("match must retain evidence"))?;
    require_eq(evidence.source, expected.source, "wrong evidence source")?;
    require_eq(evidence.unit, expected.unit, "wrong evidence unit")?;
    require_eq(
        evidence.interval,
        expected.interval,
        "wrong evidence interval",
    )?;
    require_eq(
        evidence.scope,
        expected.dependency_scope,
        "wrong evidence scope",
    )?;
    require_eq(
        evidence.provenance,
        expected.provenance,
        "wrong evidence provenance",
    )?;
    require_eq(
        evidence.protection,
        expected.protection,
        "wrong protection evidence",
    )?;
    require_eq(
        evidence.attachments,
        expected.attachments,
        "wrong attachment evidence",
    )?;
    require_eq(evidence.series, expected.series, "wrong VPN evidence")?;
    require_eq(
        publication.remediation,
        Remediation::ReviewCleanup,
        "unprotected match permits review only",
    )?;
    Ok(())
}
fn assert_valid(publication: &Publication, expected: &Observation) -> TestResult {
    require_eq(publication.policy, expected.policy, "wrong policy")?;
    require_eq(publication.subject, expected.subject, "wrong subject")?;
    require_eq(publication.decision, Decision::Match, "expected a match")?;
    let evidence = publication
        .evidence
        .ok_or_else(|| unexpected("match must retain evidence"))?;
    require_eq(evidence.source, expected.source, "wrong evidence source")?;
    require_eq(evidence.unit, expected.unit, "wrong evidence unit")?;
    require_eq(
        evidence.interval,
        expected.interval,
        "wrong evidence interval",
    )?;
    require_eq(
        evidence.scope,
        expected.dependency_scope,
        "wrong evidence scope",
    )?;
    require_eq(
        evidence.provenance,
        expected.provenance,
        "wrong evidence provenance",
    )?;
    require_eq(
        evidence.protection,
        expected.protection,
        "wrong evidence protection",
    )?;
    require_eq(
        evidence.attachments,
        expected.attachments,
        "wrong attachment evidence",
    )?;
    require_eq(evidence.series, expected.series, "wrong VPN evidence")?;
    require_eq(
        publication.savings,
        Savings::Unpriced(UnpricedReason::RateUnavailable),
        "valid external fixture must remain explicitly unpriced",
    )?;
    require_eq(
        publication.remediation,
        Remediation::ReviewCleanup,
        "unprotected match must request review",
    )?;
    Ok(())
}

fn assert_unknown(
    publication: &Publication,
    policy: PolicyId,
    reason: UnknownReason,
) -> TestResult {
    require_eq(publication.policy, policy, "wrong adverse policy")?;
    require_eq(
        publication.decision,
        Decision::Unknown(reason),
        "adverse evidence must be unknown",
    )?;
    require(
        publication.evidence.is_none(),
        "unknown evidence must be absent",
    )?;
    require_eq(
        publication.savings,
        Savings::NotAssessed,
        "unknown evidence must not produce savings",
    )?;
    require_eq(
        publication.remediation,
        Remediation::NotAssessed,
        "unknown evidence must not request cleanup",
    )?;
    Ok(())
}

fn assert_no_match(publication: &Publication, policy: PolicyId) -> TestResult {
    require_eq(publication.policy, policy, "wrong counterexample policy")?;
    require_eq(
        publication.decision,
        Decision::NoMatch,
        "active counterexample must not match",
    )?;
    require(
        publication.evidence.is_none(),
        "no-match evidence must be absent",
    )?;
    require_eq(
        publication.savings,
        Savings::NoMatch,
        "no-match must not produce savings",
    )?;
    require_eq(
        publication.remediation,
        Remediation::NoMatch,
        "no-match must not request cleanup",
    )?;
    Ok(())
}

fn adverse_observations(valid: &Observation) -> [(Observation, UnknownReason); 3] {
    let mut missing_signal = *valid;
    match valid.policy {
        PolicyId::EmptyTransitGateway => missing_signal.attachments = None,
        PolicyId::VpnSustainedIdle => missing_signal.series = None,
    }
    let mut missing_interval = *valid;
    missing_interval.interval = None;
    let mut missing_scope = *valid;
    missing_scope.dependency_scope = None;
    [
        (missing_signal, UnknownReason::MissingSignal),
        (missing_interval, UnknownReason::MissingInterval),
        (missing_scope, UnknownReason::MissingDependencyScope),
    ]
}

fn active_observation(valid: &Observation) -> TestResult<Observation> {
    let mut active = *valid;
    match active.policy {
        PolicyId::EmptyTransitGateway => active.attachments = Some(1),
        PolicyId::VpnSustainedIdle => {
            let series = active
                .series
                .as_mut()
                .ok_or_else(|| unexpected("VPN fixture must have a series"))?;
            series.samples[VPN_SERIES_DAYS - 1].tunnels_up = 1;
        }
    }
    Ok(active)
}

fn assert_report_projection(
    consumer: &ReportConsumer,
    policies: &[PolicyId],
    amounts: &[&str],
) -> TestResult {
    require_eq(
        consumer.findings().count(),
        policies.len(),
        "report must contain one finding per policy and subject",
    )?;
    let ids = consumer.finding_ids()?;
    require_eq(ids.len(), policies.len(), "wrong projected finding count")?;
    let actual_policies = ids.iter().map(|(policy, _)| *policy).collect::<Vec<_>>();
    require_eq(
        actual_policies.as_slice(),
        policies,
        "wrong projected policy identities",
    )?;
    let csv = consumer.savings_csv(&priced_policy())?;
    require_eq(
        csv.lines().count(),
        policies.len() + 1,
        "CSV must contain exactly one row per finding",
    )?;
    let actual_amounts = csv
        .lines()
        .skip(1)
        .map(|line| line.split(',').nth(1))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| unexpected("CSV row is missing its amount field"))?;
    require_eq(
        actual_amounts.as_slice(),
        amounts,
        "unpriced or adverse findings must project blank amounts",
    )?;
    Ok(())
}

#[test]
fn consumer_sequences_keep_each_policy_independent() -> TestResult {
    for policy in [PolicyId::EmptyTransitGateway, PolicyId::VpnSustainedIdle] {
        let id = match policy {
            PolicyId::EmptyTransitGateway => "tgw-external-sequence",
            PolicyId::VpnSustainedIdle => "vpn-external-sequence",
        };
        let resource = resource(policy, id)?;
        let valid = request(policy, &resource)?;
        let mut consumer = Consumer::new();

        let first = apply_one(&mut consumer, valid)?;
        assert_valid(&first, &valid.observation)?;
        let repeated = apply_one(&mut consumer, valid)?;
        require_eq(repeated, first, "identical request must be idempotent")?;
        require_eq(
            consumer.findings().count(),
            1,
            "repeat must not add a finding",
        )?;
        require_eq(
            consumer.findings().next(),
            Some(&first),
            "repeat must preserve the published result",
        )?;

        for (observation, reason) in adverse_observations(&valid.observation) {
            let adverse = apply_one(&mut consumer, Request::new(observation, None))?;
            assert_unknown(&adverse, policy, reason)?;
            require_eq(
                consumer
                    .findings()
                    .next()
                    .map(|publication| publication.decision),
                Some(Decision::Unknown(reason)),
                "adverse result must replace the prior successful result",
            )?;
            require_eq(
                consumer
                    .findings()
                    .next()
                    .map(|publication| publication.savings),
                Some(Savings::NotAssessed),
                "adverse result must clear savings",
            )?;
        }

        let active = active_observation(&valid.observation)?;
        let no_match = apply_one(&mut consumer, Request::new(active, None))?;
        assert_no_match(&no_match, policy)?;
        require_eq(
            consumer
                .findings()
                .next()
                .map(|publication| publication.decision),
            Some(Decision::NoMatch),
            "active counterexample must replace unknown evidence",
        )?;

        let recovered = apply_one(&mut consumer, valid)?;
        assert_valid(&recovered, &valid.observation)?;
        require_eq(
            recovered,
            first,
            "valid evidence must recover the original result",
        )?;
        require_eq(
            consumer.findings().next(),
            Some(&recovered),
            "recovery must replace the adverse result",
        )?;
    }
    Ok(())
}

#[test]
fn report_sequences_project_only_current_unpriced_state() -> TestResult {
    for policy in [PolicyId::EmptyTransitGateway, PolicyId::VpnSustainedIdle] {
        let id = match policy {
            PolicyId::EmptyTransitGateway => "tgw-external-report",
            PolicyId::VpnSustainedIdle => "vpn-external-report",
        };
        let resource = resource(policy, id)?;
        let valid = report_request(policy, &resource)?;
        let mut consumer = ReportConsumer::new();

        let first = apply_report_one(&mut consumer, valid.clone())?;
        assert_valid(&first, &valid.request.observation)?;
        assert_report_projection(&consumer, &[policy], &[""])?;
        let repeated = apply_report_one(&mut consumer, valid.clone())?;
        require_eq(repeated, first, "report repeat must be idempotent")?;
        assert_report_projection(&consumer, &[policy], &[""])?;
        let stable_ids = consumer.finding_ids()?;

        for (observation, reason) in adverse_observations(&valid.request.observation) {
            let adverse = report_request_for_observation(observation, &resource)?;
            let publication = apply_report_one(&mut consumer, adverse)?;
            assert_unknown(&publication, policy, reason)?;
            assert_report_projection(&consumer, &[policy], &[""])?;
        }

        let active = report_request_for_observation(
            active_observation(&valid.request.observation)?,
            &resource,
        )?;
        let no_match = apply_report_one(&mut consumer, active)?;
        assert_no_match(&no_match, policy)?;
        assert_report_projection(&consumer, &[policy], &[""])?;

        let valid_observation = valid.request.observation;
        let recovered = apply_report_one(&mut consumer, valid)?;
        assert_valid(&recovered, &valid_observation)?;
        require_eq(
            recovered,
            first,
            "report recovery must preserve the valid result",
        )?;
        require_eq(
            consumer.finding_ids()?,
            stable_ids,
            "recovery must preserve the finding identity",
        )?;
        assert_report_projection(&consumer, &[policy], &[""])?;
    }
    Ok(())
}

#[test]
fn report_consumer_keeps_same_local_id_resources_scoped() -> TestResult {
    let policy = PolicyId::EmptyTransitGateway;
    let first = resource(policy, "tgw-cross-scope")?;
    let mut account_peer = first.clone();
    account_peer.account = AccountId::parse("210987654321")?;
    let mut region_peer = first.clone();
    region_peer.region = Region::parse("us-west-2")?;

    let first_request = report_request(policy, &first)?;
    let peer_request = report_request(policy, &account_peer)?;
    let region_request = report_request(policy, &region_peer)?;
    let mut consumer = ReportConsumer::new();
    consumer.apply(&[
        first_request.clone(),
        peer_request.clone(),
        region_request.clone(),
    ])?;
    assert_report_projection(&consumer, &[policy; 3], &[""; 3])?;
    let ids = consumer.finding_ids()?;
    require_eq(ids.len(), 3, "each scoped resource must get a finding")?;
    require_eq(
        ids[0].1,
        ids[1].1,
        "stable finding identity must use the resource-local key",
    )?;
    require_eq(ids[1].1, ids[2].1, "stable finding identity must be stable")?;

    let mismatched =
        report_request_for_observation(first_request.request.observation, &account_peer);
    require(
        mismatched.is_err_and(|error| {
            error
                .downcast_ref::<ReportError>()
                .is_some_and(|error| matches!(error, ReportError::ScopeMismatch))
        }),
        "request evidence must not bind to a same-ID resource in another scope",
    )?;
    assert_report_projection(&consumer, &[policy; 3], &[""; 3])?;

    consumer.apply(&[first_request.clone(), peer_request.clone(), region_request])?;
    require_eq(
        consumer.finding_ids()?,
        ids,
        "replay must preserve scoped findings",
    )?;
    assert_report_projection(&consumer, &[policy; 3], &[""; 3])?;
    Ok(())
}

#[test]
fn vpn_threshold_is_inclusive_and_active_traffic_is_no_match() -> TestResult {
    let vpn_resource = resource(PolicyId::VpnSustainedIdle, "vpn-external-threshold")?;
    let valid = request(PolicyId::VpnSustainedIdle, &vpn_resource)?;
    for (traffic, matches) in [
        (VPN_IDLE_BYTE_THRESHOLD, true),
        (VPN_IDLE_BYTE_THRESHOLD + 1, false),
    ] {
        let mut observation = valid.observation;
        let mut series = observation
            .series
            .ok_or_else(|| unexpected("threshold fixture must have a series"))?;
        series.samples[0].traffic_bytes = traffic;
        observation.series = Some(series);
        let publication = assess(Request::new(observation, None));
        if matches {
            assert_valid(&publication, &observation)?;
        } else {
            assert_no_match(&publication, PolicyId::VpnSustainedIdle)?;
        }
    }

    let tgw_resource = resource(PolicyId::EmptyTransitGateway, "tgw-external-threshold")?;
    let valid = request(PolicyId::EmptyTransitGateway, &tgw_resource)?;
    let mut active = valid.observation;
    active.attachments = Some(1);
    let publication = assess(Request::new(active, None));
    assert_no_match(&publication, PolicyId::EmptyTransitGateway)?;
    Ok(())
}

#[test]
fn later_day_vpn_traffic_counterexample_clears_report_and_recovers() -> TestResult {
    let policy = PolicyId::VpnSustainedIdle;
    let resource = resource(policy, "vpn-later-day-traffic")?;
    let valid = report_request(policy, &resource)?;
    let valid_observation = valid.request.observation;
    let mut consumer = ReportConsumer::new();

    let accepted = apply_report_one(&mut consumer, valid.clone())?;
    assert_valid(&accepted, &valid.request.observation)?;
    require_eq(accepted.decision, Decision::Match, "valid VPN must match")?;
    require_eq(
        consumer.findings().count(),
        1,
        "accepted result must publish",
    )?;
    assert_report_projection(&consumer, &[policy], &[""])?;

    let mut active_observation = valid.request.observation;
    let mut active_series = active_observation
        .series
        .ok_or_else(|| unexpected("VPN fixture must have its thirty-day series"))?;
    active_series.samples[VPN_SERIES_DAYS - 1].traffic_bytes = VPN_IDLE_BYTE_THRESHOLD + 1;
    active_observation.series = Some(active_series);
    let active = report_request_for_observation(active_observation, &resource)?;
    let rejected = apply_report_one(&mut consumer, active)?;
    assert_no_match(&rejected, policy)?;
    require_eq(
        rejected.evidence,
        None,
        "later-day traffic counterexample must not retain matching evidence",
    )?;
    require_eq(
        rejected.savings,
        Savings::NoMatch,
        "later-day traffic counterexample must clear savings",
    )?;
    require_eq(
        consumer.findings().count(),
        1,
        "adverse result replaces success",
    )?;
    assert_report_projection(&consumer, &[policy], &[""])?;

    let recovered = apply_report_one(&mut consumer, valid)?;
    assert_valid(&recovered, &valid_observation)?;
    require_eq(
        recovered.decision,
        Decision::Match,
        "valid VPN must recover",
    )?;
    assert_report_projection(&consumer, &[policy], &[""])?;
    Ok(())
}

#[test]
fn duplicate_batches_are_idempotent_and_conflicts_are_atomic() -> TestResult {
    let shared = resource(PolicyId::EmptyTransitGateway, "shared-external-subject")?;
    let transit = request(PolicyId::EmptyTransitGateway, &shared)?;
    let vpn = request(PolicyId::VpnSustainedIdle, &shared)?;
    let mut core = Consumer::new();
    let publications = core.apply(&[transit, transit, vpn, vpn])?;
    require_eq(publications.len(), 2, "duplicate keys must collapse")?;
    require_eq(
        publications[0].policy,
        PolicyId::EmptyTransitGateway,
        "consumer returns TGW finding first",
    )?;
    require_eq(
        publications[1].policy,
        PolicyId::VpnSustainedIdle,
        "consumer returns VPN finding second",
    )?;
    let transit_expected = assess(transit);
    let vpn_expected = assess(vpn);
    assert_valid(&publications[0], &transit.observation)?;
    assert_valid(&publications[1], &vpn.observation)?;
    require_eq(
        publications[0],
        transit_expected,
        "consumer returns expected TGW assessment",
    )?;
    require_eq(
        publications[1],
        vpn_expected,
        "consumer returns expected VPN assessment",
    )?;
    require_eq(
        core.findings().count(),
        2,
        "policy IDs must remain distinct",
    )?;
    require(
        publications
            .iter()
            .all(|publication| publication.decision == Decision::Match),
        "duplicate valid fixtures must remain matches",
    )?;

    let mut changed_observation = transit.observation;
    changed_observation.attachments = Some(1);
    let changed = Request::new(changed_observation, None);
    let before = core.findings().copied().collect::<Vec<_>>();
    require(
        core.apply(&[transit, changed]).is_err(),
        "conflicting duplicate evidence must be rejected",
    )?;
    require_eq(
        core.findings().copied().collect::<Vec<_>>(),
        before,
        "a conflicting batch must not partially update findings",
    )?;

    let transit_resource = resource(PolicyId::EmptyTransitGateway, "tgw-external-duplicate")?;
    let vpn_resource = resource(PolicyId::VpnSustainedIdle, "vpn-external-duplicate")?;
    let transit_report = report_request(PolicyId::EmptyTransitGateway, &transit_resource)?;
    let vpn_report = report_request(PolicyId::VpnSustainedIdle, &vpn_resource)?;
    let batch = [
        transit_report.clone(),
        transit_report.clone(),
        vpn_report.clone(),
        vpn_report.clone(),
    ];
    let mut reports = ReportConsumer::new();
    let publications = reports.apply(&batch)?;
    require_eq(publications.len(), 2, "report duplicates must collapse")?;
    assert_report_projection(
        &reports,
        &[PolicyId::EmptyTransitGateway, PolicyId::VpnSustainedIdle],
        &["", ""],
    )?;
    let ids = reports.finding_ids()?;
    let publications = reports.apply(&batch)?;
    require_eq(publications.len(), 2, "report repeat must stay idempotent")?;
    require_eq(
        reports.finding_ids()?,
        ids.clone(),
        "report IDs must be stable",
    )?;
    assert_report_projection(
        &reports,
        &[PolicyId::EmptyTransitGateway, PolicyId::VpnSustainedIdle],
        &["", ""],
    )?;

    let mut changed_observation = transit_report.request.observation;
    changed_observation.attachments = Some(1);
    let changed = report_request_for_observation(changed_observation, &transit_resource)?;
    require(
        reports.apply(&[transit_report, changed]).is_err(),
        "report conflict must be rejected",
    )?;
    require_eq(
        reports.finding_ids()?,
        ids,
        "report conflict must be atomic",
    )?;
    assert_report_projection(
        &reports,
        &[PolicyId::EmptyTransitGateway, PolicyId::VpnSustainedIdle],
        &["", ""],
    )?;
    Ok(())
}

#[test]
fn protection_and_retention_block_cleanup_for_both_policies() -> TestResult {
    for policy in [PolicyId::EmptyTransitGateway, PolicyId::VpnSustainedIdle] {
        let id = match policy {
            PolicyId::EmptyTransitGateway => "tgw-external-protection",
            PolicyId::VpnSustainedIdle => "vpn-external-protection",
        };
        let resource = resource(policy, id)?;
        let valid = request(policy, &resource)?;
        for (protection, reason) in [
            (Protection::Protected, BlockReason::Protected),
            (Protection::RetentionLocked, BlockReason::RetentionLocked),
        ] {
            let mut observation = valid.observation;
            observation.protection = Some(protection);
            let mut consumer = Consumer::new();
            let publication = apply_one(&mut consumer, Request::new(observation, None))?;
            require_eq(
                publication.decision,
                Decision::Match,
                "protected signal must match",
            )?;
            require(
                publication.evidence.is_some(),
                "protected signal must retain evidence",
            )?;
            require_eq(
                publication.savings,
                Savings::Blocked(reason),
                "protection must block savings",
            )?;
            require_eq(
                publication.remediation,
                Remediation::Blocked(reason),
                "protection must block cleanup guidance",
            )?;
        }
    }
    Ok(())
}
