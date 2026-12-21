use inventory_assessment::waste::wnetwork03::{
    assess, rule_for, BillingPartition, BlockReason, Consumer, Decision, DependencyScope,
    EvidenceSource, Interval, Observation, PolicyId, Protection, ProvenQuantity, Provenance,
    Publication, Remediation, ReportConsumer, ReportRequest, Request, Savings, Unit, UnknownReason,
    UnpricedReason, VpnSample, VpnSeries, PRICE_SCALE, VPN_IDLE_BYTE_THRESHOLD, VPN_SERIES_DAYS,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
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
            tunnels_up: 0,
            traffic_bytes: if day == 0 { total } else { 0 },
        }),
        present: [true; VPN_SERIES_DAYS],
    }
}

fn observation(policy: PolicyId, resource: &ResourceKey) -> TestResult<Observation> {
    let rule = rule_for(policy);
    let subject = subject(resource)?;
    let scope = scope(resource)?;
    let interval = Interval {
        start_ms: 0,
        end_ms: i64::try_from(rule.lookback_ms)?,
    };
    Ok(Observation {
        policy,
        subject: Some(subject),
        kind: Some(rule.kind),
        source: Some(rule.source),
        unit: Some(rule.signal_unit),
        interval: Some(interval),
        subject_scope: Some(scope),
        dependency_scope: Some(scope),
        provenance: Some(rule.provenance),
        attachments: (policy == PolicyId::EmptyTransitGateway).then_some(0),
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

fn report_request(policy: PolicyId, resource: &ResourceKey) -> TestResult<ReportRequest> {
    Ok(ReportRequest::new(
        request(policy, resource)?,
        resource.clone(),
    )?)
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
    require_eq!(output.len(), 1, "consumer must return one publication")?;
    output
        .pop()
        .ok_or_else(|| unexpected("missing consumer publication"))
}

fn apply_report_one(
    consumer: &mut ReportConsumer,
    request: ReportRequest,
) -> TestResult<Publication> {
    let mut output = consumer.apply(&[request])?;
    require_eq!(
        output.len(),
        1,
        "report consumer must return one publication"
    )?;
    output
        .pop()
        .ok_or_else(|| unexpected("missing report publication"))
}

fn assert_valid(publication: &Publication, expected: &Observation) -> TestResult {
    require_eq!(publication.policy, expected.policy, "wrong policy")?;
    require_eq!(publication.subject, expected.subject, "wrong subject")?;
    require_eq!(publication.decision, Decision::Match, "expected a match")?;
    let evidence = publication
        .evidence
        .ok_or_else(|| unexpected("match must retain evidence"))?;
    require_eq!(evidence.source, expected.source, "wrong evidence source")?;
    require_eq!(evidence.unit, expected.unit, "wrong evidence unit")?;
    require_eq!(
        evidence.interval,
        expected.interval,
        "wrong evidence interval"
    )?;
    require_eq!(
        evidence.scope,
        expected.dependency_scope,
        "wrong evidence scope"
    )?;
    require_eq!(
        evidence.provenance,
        expected.provenance,
        "wrong evidence provenance"
    )?;
    require_eq!(
        evidence.protection,
        expected.protection,
        "wrong evidence protection"
    )?;
    require_eq!(
        evidence.attachments,
        expected.attachments,
        "wrong attachment evidence"
    )?;
    require_eq!(evidence.series, expected.series, "wrong VPN evidence")?;
    require_eq!(
        publication.savings,
        Savings::Unpriced(UnpricedReason::RateUnavailable),
        "valid external fixture must remain explicitly unpriced"
    )?;
    require_eq!(
        publication.remediation,
        Remediation::ReviewCleanup,
        "unprotected match must request review"
    )?;
    Ok(())
}

fn assert_unknown(
    publication: &Publication,
    policy: PolicyId,
    reason: UnknownReason,
) -> TestResult {
    require_eq!(publication.policy, policy, "wrong adverse policy")?;
    require_eq!(
        publication.decision,
        Decision::Unknown(reason),
        "adverse evidence must be unknown"
    )?;
    require!(
        publication.evidence.is_none(),
        "unknown evidence must be absent"
    )?;
    require_eq!(
        publication.savings,
        Savings::NotAssessed,
        "unknown evidence must not produce savings"
    )?;
    require_eq!(
        publication.remediation,
        Remediation::NotAssessed,
        "unknown evidence must not request cleanup"
    )?;
    Ok(())
}

fn assert_no_match(publication: &Publication, policy: PolicyId) -> TestResult {
    require_eq!(publication.policy, policy, "wrong counterexample policy")?;
    require_eq!(
        publication.decision,
        Decision::NoMatch,
        "active counterexample must not match"
    )?;
    require!(
        publication.evidence.is_none(),
        "no-match evidence must be absent"
    )?;
    require_eq!(
        publication.savings,
        Savings::NoMatch,
        "no-match must not produce savings"
    )?;
    require_eq!(
        publication.remediation,
        Remediation::NoMatch,
        "no-match must not request cleanup"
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
    require_eq!(
        consumer.findings().count(),
        policies.len(),
        "report must contain one finding per policy and subject"
    )?;
    let ids = consumer.finding_ids()?;
    require_eq!(ids.len(), policies.len(), "wrong projected finding count")?;
    let actual_policies = ids.iter().map(|(policy, _)| *policy).collect::<Vec<_>>();
    require_eq!(
        actual_policies.as_slice(),
        policies,
        "wrong projected policy identities"
    )?;
    let csv = consumer.savings_csv(true)?;
    require_eq!(
        csv.lines().count(),
        policies.len() + 1,
        "CSV must contain exactly one row per finding"
    )?;
    let actual_amounts = csv
        .lines()
        .skip(1)
        .map(|line| line.split(',').nth(1))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| unexpected("CSV row is missing its amount field"))?;
    require_eq!(
        actual_amounts.as_slice(),
        amounts,
        "unpriced or adverse findings must project blank amounts"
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
        require_eq!(repeated, first, "identical request must be idempotent")?;
        require_eq!(
            consumer.findings().count(),
            1,
            "repeat must not add a finding"
        )?;
        require_eq!(
            consumer.findings().next(),
            Some(&first),
            "repeat must preserve the published result"
        )?;

        for (observation, reason) in adverse_observations(&valid.observation) {
            let adverse = apply_one(&mut consumer, Request::new(observation, None))?;
            assert_unknown(&adverse, policy, reason)?;
            require_eq!(
                consumer
                    .findings()
                    .next()
                    .map(|publication| publication.decision),
                Some(Decision::Unknown(reason)),
                "adverse result must replace the prior successful result"
            )?;
            require_eq!(
                consumer
                    .findings()
                    .next()
                    .map(|publication| publication.savings),
                Some(Savings::NotAssessed),
                "adverse result must clear savings"
            )?;
        }

        let active = active_observation(&valid.observation)?;
        let no_match = apply_one(&mut consumer, Request::new(active, None))?;
        assert_no_match(&no_match, policy)?;
        require_eq!(
            consumer
                .findings()
                .next()
                .map(|publication| publication.decision),
            Some(Decision::NoMatch),
            "active counterexample must replace unknown evidence"
        )?;

        let recovered = apply_one(&mut consumer, valid)?;
        assert_valid(&recovered, &valid.observation)?;
        require_eq!(
            recovered,
            first,
            "valid evidence must recover the original result"
        )?;
        require_eq!(
            consumer.findings().next(),
            Some(&recovered),
            "recovery must replace the adverse result"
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
        require_eq!(repeated, first, "report repeat must be idempotent")?;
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
        require_eq!(
            recovered,
            first,
            "report recovery must preserve the valid result"
        )?;
        require_eq!(
            consumer.finding_ids()?,
            stable_ids,
            "recovery must preserve the finding identity"
        )?;
        assert_report_projection(&consumer, &[policy], &[""])?;
    }
    Ok(())
}

#[test]
fn vpn_threshold_is_inclusive_and_active_traffic_is_no_match() -> TestResult {
    let resource = resource(PolicyId::VpnSustainedIdle, "vpn-external-threshold")?;
    let valid = request(PolicyId::VpnSustainedIdle, &resource)?;
    for (traffic, matches) in [
        (VPN_IDLE_BYTE_THRESHOLD - 1, true),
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

    let resource = resource(PolicyId::EmptyTransitGateway, "tgw-external-threshold")?;
    let valid = request(PolicyId::EmptyTransitGateway, &resource)?;
    let mut active = valid.observation;
    active.attachments = Some(1);
    let publication = assess(Request::new(active, None));
    assert_no_match(&publication, PolicyId::EmptyTransitGateway)?;
    Ok(())
}

#[test]
fn duplicate_batches_are_idempotent_and_conflicts_are_atomic() -> TestResult {
    let shared = resource(PolicyId::EmptyTransitGateway, "shared-external-subject")?;
    let transit = request(PolicyId::EmptyTransitGateway, &shared)?;
    let vpn = request(PolicyId::VpnSustainedIdle, &shared)?;
    let mut core = Consumer::new();
    let publications = core.apply(&[transit, transit, vpn, vpn])?;
    require_eq!(publications.len(), 2, "duplicate keys must collapse")?;
    require_eq!(
        core.findings().count(),
        2,
        "policy IDs must remain distinct"
    )?;
    require!(
        publications
            .iter()
            .all(|publication| publication.decision == Decision::Match),
        "duplicate valid fixtures must remain matches"
    )?;

    let mut changed_observation = transit.observation;
    changed_observation.attachments = Some(1);
    let changed = Request::new(changed_observation, None);
    let before = core.findings().copied().collect::<Vec<_>>();
    require!(
        core.apply(&[transit, changed]).is_err(),
        "conflicting duplicate evidence must be rejected"
    )?;
    require_eq!(
        core.findings().copied().collect::<Vec<_>>(),
        before,
        "a conflicting batch must not partially update findings"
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
    require_eq!(publications.len(), 2, "report duplicates must collapse")?;
    assert_report_projection(
        &reports,
        &[PolicyId::EmptyTransitGateway, PolicyId::VpnSustainedIdle],
        &["", ""],
    )?;
    let ids = reports.finding_ids()?;
    let publications = reports.apply(&batch)?;
    require_eq!(publications.len(), 2, "report repeat must stay idempotent")?;
    require_eq!(
        reports.finding_ids()?,
        ids.clone(),
        "report IDs must be stable"
    )?;
    assert_report_projection(
        &reports,
        &[PolicyId::EmptyTransitGateway, PolicyId::VpnSustainedIdle],
        &["", ""],
    )?;

    let mut changed_observation = transit_report.request.observation;
    changed_observation.attachments = Some(1);
    let changed = report_request_for_observation(changed_observation, &transit_resource)?;
    require!(
        reports.apply(&[transit_report, changed]).is_err(),
        "report conflict must be rejected"
    )?;
    require_eq!(
        reports.finding_ids()?,
        ids,
        "report conflict must be atomic"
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
            require_eq!(
                publication.decision,
                Decision::Match,
                "protected signal must match"
            )?;
            require!(
                publication.evidence.is_some(),
                "protected signal must retain evidence"
            )?;
            require_eq!(
                publication.savings,
                Savings::Blocked(reason),
                "protection must block savings"
            )?;
            require_eq!(
                publication.remediation,
                Remediation::Blocked(reason),
                "protection must block cleanup guidance"
            )?;
        }
    }
    Ok(())
}
