use crate::evidence::fact::{AmountBasis, Eligibility};
use crate::evidence::view::{
    FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    SectionInput, SectionStatus, ViewBuilder,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

use crate::report::redaction::RedactionPolicy;

use super::consumer::{Consumer, ProvenRate, Request, assess};
use super::report::{ReportConsumer, ReportError, ReportRequest, scope_for, subject_for};
use super::*;

const fn priced_policy() -> RedactionPolicy<'static> {
    RedactionPolicy::new(&[], &[], &[]).with_cost_consent()
}

const SCOPE: DependencyScope = DependencyScope {
    account: 7,
    region: 11,
};

fn set_traffic(series: &mut VpnSeries, day: usize, traffic: i128) -> bool {
    let Some(sample) = series.samples.get_mut(day) else {
        return false;
    };
    sample.traffic_bytes = traffic;
    true
}

fn set_tunnels(series: &mut VpnSeries, day: usize, tunnels: i64) -> bool {
    let Some(sample) = series.samples.get_mut(day) else {
        return false;
    };
    sample.tunnels_up = tunnels;
    true
}

fn set_present(series: &mut VpnSeries, day: usize, present: bool) -> bool {
    let Some(value) = series.present.get_mut(day) else {
        return false;
    };
    *value = present;
    true
}

fn set_day_offset(series: &mut VpnSeries, day: usize, day_offset: u32) -> bool {
    let Some(sample) = series.samples.get_mut(day) else {
        return false;
    };
    sample.day_offset = day_offset;
    true
}

fn series(total: i128) -> VpnSeries {
    let mut samples = [VpnSample {
        day_offset: 0,
        tunnels_up: 2,
        traffic_bytes: 0,
    }; VPN_SERIES_DAYS];
    for (sample, day_offset) in samples.iter_mut().zip(0u32..) {
        sample.day_offset = day_offset;
        sample.traffic_bytes = if day_offset == 0 { total } else { 0 };
    }
    VpnSeries {
        samples,
        present: [true; VPN_SERIES_DAYS],
    }
}

fn observation(policy: PolicyId) -> Observation {
    let rule = rule_for(policy);
    Observation {
        policy,
        subject: Some(99),
        kind: Some(rule.kind),
        source: Some(rule.source),
        unit: Some(rule.signal_unit),
        interval: Some(Interval {
            start_ms: 0,
            end_ms: i64::try_from(rule.lookback_ms).unwrap_or(i64::MIN),
        }),
        subject_scope: Some(SCOPE),
        dependency_scope: Some(SCOPE),
        provenance: Some(rule.provenance),
        attachments: (policy == PolicyId::EmptyTransitGateway).then_some(0),
        routes: (policy == PolicyId::EmptyTransitGateway).then_some(0),
        bytes: (policy == PolicyId::EmptyTransitGateway).then_some(0),
        series: (policy == PolicyId::VpnSustainedIdle).then(|| series(0)),
        protection: Some(Protection::Unprotected),
        quantity: Some(ProvenQuantity {
            amount_scaled: 720 * PRICE_SCALE,
            unit: Unit::Hours,
            source: EvidenceSource::BillingHoursLedger,
            provenance: Provenance::AwsBilling,
            scope: SCOPE,
            partition: BillingPartition {
                policy,
                subject: 99,
                interval: Interval {
                    start_ms: 0,
                    end_ms: i64::try_from(rule.lookback_ms).unwrap_or(i64::MIN),
                },
                scope: SCOPE,
            },
        }),
    }
}

fn rate() -> ProvenRate {
    let rule = rule_for(PolicyId::EmptyTransitGateway);
    ProvenRate::new(
        5 * PRICE_SCALE,
        *b"USD",
        Unit::Hours,
        rule.rate_year,
        rule.rate_month,
        rule.rate_day,
        EvidenceSource::BillingHoursLedger,
        Provenance::AwsBilling,
        SCOPE,
    )
}

fn priced(request: &Request) -> Option<(i128, i128, i128, EvidenceSource, Provenance, [u8; 3])> {
    match assess(*request).savings {
        Savings::Priced(amount) => Some((
            amount.minor(),
            amount.rate_scaled(),
            amount.quantity_scaled(),
            amount.source(),
            amount.provenance(),
            amount.currency(),
        )),
        _ => None,
    }
}
proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config {
        cases: 48,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0x574e_4554_3033),
        ..proptest::test_runner::Config::default()
    })]

    #[test]
    fn assess_classification_matches_network_signal_oracle(
        attachments in 0_u32..4,
        traffic in 0_i128..(VPN_IDLE_BYTE_THRESHOLD + 2),
        tunnel_up in proptest::bool::ANY,
        second_traffic in 0_i128..(VPN_IDLE_BYTE_THRESHOLD + 2),
    ) {
        let mut transit = observation(PolicyId::EmptyTransitGateway);
        transit.attachments = Some(attachments);
        let transit_result = assess(Request::new(transit, None));
        proptest::prop_assert_eq!(transit_result.policy, PolicyId::EmptyTransitGateway);
        proptest::prop_assert_eq!(
            transit_result.decision,
            if attachments == 0 { Decision::Match } else { Decision::NoMatch },
        );

        let mut vpn = observation(PolicyId::VpnSustainedIdle);
        let mut vpn_series = vpn.series.unwrap();
        proptest::prop_assert!(set_traffic(&mut vpn_series, 0, traffic));
        let tunnel_state = if tunnel_up { 2 } else { 1 };
        proptest::prop_assert!(set_tunnels(
            &mut vpn_series,
            VPN_SERIES_DAYS.saturating_sub(1),
            tunnel_state,
        ));
        vpn.series = Some(vpn_series);
        let vpn_result = assess(Request::new(vpn, None));
        proptest::prop_assert_eq!(vpn_result.policy, PolicyId::VpnSustainedIdle);
        let expected_vpn = if tunnel_up && traffic == 0 {
            Decision::Match
        } else {
            Decision::NoMatch
        };
        proptest::prop_assert_eq!(vpn_result.decision, expected_vpn);

        let mut second_vpn = observation(PolicyId::VpnSustainedIdle);
        let mut second_series = second_vpn.series.unwrap();
        proptest::prop_assert!(set_traffic(&mut second_series, 0, second_traffic));
        proptest::prop_assert!(set_tunnels(
            &mut second_series,
            VPN_SERIES_DAYS.saturating_sub(1),
            tunnel_state,
        ));
        second_vpn.series = Some(second_series);
        let second_vpn_result = assess(Request::new(second_vpn, None));
        proptest::prop_assert_eq!(second_vpn_result.policy, PolicyId::VpnSustainedIdle);
        proptest::prop_assert_eq!(
            second_vpn_result.decision,
            if tunnel_up && second_traffic == 0 {
                Decision::Match
            } else {
                Decision::NoMatch
            },
        );
    }
}

#[test]
fn real_assess_derives_minor_from_quantity_and_proven_rate() {
    assert_eq!(
        priced(&Request::new(
            observation(PolicyId::EmptyTransitGateway),
            Some(rate()),
        )),
        Some((
            36_000_000_000_000,
            5 * PRICE_SCALE,
            720 * PRICE_SCALE,
            EvidenceSource::BillingHoursLedger,
            Provenance::AwsBilling,
            *b"USD",
        )),
    );
}

#[test]
fn rejected_arithmetic_is_preserved_through_public_assessment() {
    let inexact = ProvenRate::new(
        1,
        *b"USD",
        rate().unit(),
        rate().rate_year(),
        rate().rate_month(),
        rate().rate_day(),
        rate().source(),
        rate().provenance(),
        rate().scope(),
    );
    let mut tiny_quantity = observation(PolicyId::EmptyTransitGateway);
    tiny_quantity.quantity.as_mut().unwrap().amount_scaled = 1;
    let rejected = assess(Request::new(tiny_quantity, Some(inexact)));
    assert_eq!(rejected.decision, Decision::Match);
    assert_eq!(
        rejected.savings,
        Savings::Unpriced(UnpricedReason::PricingRejected)
    );

    let missing = assess(Request::new(
        observation(PolicyId::EmptyTransitGateway),
        None,
    ));
    assert_eq!(
        missing.savings,
        Savings::Unpriced(UnpricedReason::RateUnavailable)
    );

    assert_eq!(
        priced(&Request::new(
            observation(PolicyId::EmptyTransitGateway),
            Some(rate()),
        ))
        .map(|(minor, _, _, _, _, currency)| (minor, currency)),
        Some((36_000_000_000_000, *b"USD")),
    );
}

#[test]
fn billing_price_provenance_is_independent_of_hygiene_evidence() {
    let vpn = observation(PolicyId::VpnSustainedIdle);
    assert!(matches!(
        assess(Request::new(vpn, Some(rate()))).savings,
        Savings::Priced(_)
    ));

    let mut wrong_source = rate();
    wrong_source = ProvenRate::new(
        wrong_source.amount_scaled(),
        wrong_source.currency(),
        wrong_source.unit(),
        wrong_source.rate_year(),
        wrong_source.rate_month(),
        wrong_source.rate_day(),
        EvidenceSource::CloudWatchVpnTunnelMetrics,
        wrong_source.provenance(),
        wrong_source.scope(),
    );
    assert!(matches!(
        assess(Request::new(vpn, Some(wrong_source))).savings,
        Savings::Unpriced(UnpricedReason::RateNotProven)
    ));

    let wrong_provenance = ProvenRate::new(
        rate().amount_scaled(),
        rate().currency(),
        rate().unit(),
        rate().rate_year(),
        rate().rate_month(),
        rate().rate_day(),
        rate().source(),
        Provenance::AwsCloudWatch,
        rate().scope(),
    );
    assert!(matches!(
        assess(Request::new(vpn, Some(wrong_provenance))).savings,
        Savings::Unpriced(UnpricedReason::RateNotProven)
    ));

    let negative = ProvenRate::new(
        -PRICE_SCALE,
        rate().currency(),
        rate().unit(),
        rate().rate_year(),
        rate().rate_month(),
        rate().rate_day(),
        rate().source(),
        rate().provenance(),
        rate().scope(),
    );
    assert!(matches!(
        assess(Request::new(vpn, Some(negative))).savings,
        Savings::Unpriced(UnpricedReason::RateNotProven)
    ));
}

#[test]
fn consumer_keeps_two_policy_findings_with_the_same_subject() {
    let shared_subject = 99;
    let requests = [
        Request::new(
            Observation {
                subject: Some(shared_subject),
                ..observation(PolicyId::EmptyTransitGateway)
            },
            Some(rate()),
        ),
        Request::new(
            Observation {
                subject: Some(shared_subject),
                ..observation(PolicyId::VpnSustainedIdle)
            },
            Some(rate()),
        ),
    ];
    let mut consumer = Consumer::new();
    let publications = consumer.apply(&requests).unwrap();
    assert_eq!(publications.len(), 2);
    assert_eq!(consumer.findings().count(), 2);
    assert!(
        publications
            .iter()
            .all(|publication| { matches!(publication.savings, Savings::Priced(_)) })
    );
    for policy in [PolicyId::EmptyTransitGateway, PolicyId::VpnSustainedIdle] {
        let publication = publications
            .iter()
            .find(|item| item.policy == policy)
            .unwrap();
        assert_priced(publication, policy);
    }
}

#[test]
fn transit_gateway_negative_bytes_are_not_credible_idle_evidence() {
    let mut negative = observation(PolicyId::EmptyTransitGateway);
    negative.bytes = Some(-1);
    let result = assess(Request::new(negative, Some(rate())));
    assert_eq!(
        result.decision,
        Decision::Unknown(UnknownReason::InvalidSignal)
    );
    assert_eq!(result.savings, Savings::NotAssessed);
    assert_eq!(result.evidence, None);

    let mut routes = observation(PolicyId::EmptyTransitGateway);
    routes.routes = Some(1);
    assert_eq!(
        assess(Request::new(routes, None)).decision,
        Decision::NoMatch
    );
    let mut active_bytes = observation(PolicyId::EmptyTransitGateway);
    active_bytes.bytes = Some(1);
    assert_eq!(
        assess(Request::new(active_bytes, None)).decision,
        Decision::NoMatch
    );
}

#[test]
fn vpn_requires_exact_complete_thirty_day_series() {
    let mut exact = observation(PolicyId::VpnSustainedIdle);
    exact.series = Some(series(0));
    assert_eq!(assess(Request::new(exact, None)).decision, Decision::Match);

    let mut active_traffic = exact;
    active_traffic.series = Some(series(1));
    assert_eq!(
        assess(Request::new(active_traffic, None)).decision,
        Decision::NoMatch
    );

    let mut missing = exact;
    let mut incomplete = series(0);
    assert!(set_present(&mut incomplete, 7, false));
    missing.series = Some(incomplete);
    let incomplete_publication = assess(Request::new(missing, Some(rate())));
    assert_eq!(
        incomplete_publication.decision,
        Decision::Unknown(UnknownReason::IncompleteSeries)
    );
    assert_eq!(incomplete_publication.savings, Savings::NotAssessed);

    let mut reordered = exact;
    let mut next_incomplete = series(0);
    assert!(set_day_offset(&mut next_incomplete, 7, 8));
    reordered.series = Some(next_incomplete);
    assert_eq!(
        assess(Request::new(reordered, None)).decision,
        Decision::Unknown(UnknownReason::IncompleteSeries)
    );

    let mut short = exact;
    short.interval = Some(Interval {
        start_ms: 0,
        end_ms: i64::try_from(29 * DAY_MS).unwrap_or(i64::MAX),
    });
    assert_eq!(
        assess(Request::new(short, None)).decision,
        Decision::Unknown(UnknownReason::InsufficientLookback)
    );

    let mut long = exact;
    long.interval = Some(Interval {
        start_ms: 0,
        end_ms: i64::try_from(31 * DAY_MS).unwrap_or(i64::MAX),
    });
    assert_eq!(
        assess(Request::new(long, None)).decision,
        Decision::Unknown(UnknownReason::IncompleteSeries)
    );
}

#[test]
fn vpn_rejects_invalid_or_later_active_samples() {
    let exact = observation(PolicyId::VpnSustainedIdle);
    let mut down_tunnels = exact;
    let mut down_series = series(0);
    assert!(set_tunnels(&mut down_series, VPN_SERIES_DAYS - 1, 0));
    down_tunnels.series = Some(down_series);
    assert_eq!(
        assess(Request::new(down_tunnels, None)).decision,
        Decision::NoMatch
    );

    let next_exact = observation(PolicyId::VpnSustainedIdle);
    let mut negative = next_exact;
    negative.series = Some(series(-1));
    assert_eq!(
        assess(Request::new(negative, None)).decision,
        Decision::Unknown(UnknownReason::InvalidSignal)
    );

    let mut negative_tunnels = next_exact;
    let mut malformed = series(0);
    assert!(set_tunnels(&mut malformed, 7, -1));
    negative_tunnels.series = Some(malformed);
    let publication = assess(Request::new(negative_tunnels, Some(rate())));
    assert_eq!(
        publication.decision,
        Decision::Unknown(UnknownReason::InvalidSignal)
    );
    assert!(publication.evidence.is_none());
    assert_eq!(publication.savings, Savings::NotAssessed);

    let mut active = next_exact;
    let mut later = series(0);
    assert!(set_tunnels(&mut later, VPN_SERIES_DAYS - 1, 1));
    active.series = Some(later);
    assert_eq!(
        assess(Request::new(active, None)).decision,
        Decision::NoMatch
    );
}

#[test]
fn valid_policies_without_rates_are_explicitly_unpriced() {
    for policy in [PolicyId::EmptyTransitGateway, PolicyId::VpnSustainedIdle] {
        let publication = assess(Request::new(observation(policy), None));
        assert_eq!(publication.policy, policy);
        assert_eq!(publication.decision, Decision::Match);
        assert!(publication.evidence.is_some());
        assert_eq!(
            publication.savings,
            Savings::Unpriced(UnpricedReason::RateUnavailable)
        );
        assert_eq!(publication.remediation, Remediation::ReviewCleanup);
    }
}

#[test]
fn missing_signal_and_dependency_scope_are_unknown_without_savings() {
    for policy in [PolicyId::EmptyTransitGateway, PolicyId::VpnSustainedIdle] {
        let valid = observation(policy);

        let mut missing_signal = valid;
        match policy {
            PolicyId::EmptyTransitGateway => missing_signal.attachments = None,
            PolicyId::VpnSustainedIdle => missing_signal.series = None,
        }
        let publication = assess(Request::new(missing_signal, Some(rate())));
        assert_eq!(publication.policy, policy);
        assert_eq!(
            publication.decision,
            Decision::Unknown(UnknownReason::MissingSignal)
        );
        assert!(publication.evidence.is_none());
        assert_eq!(publication.savings, Savings::NotAssessed);
        assert_eq!(publication.remediation, Remediation::NotAssessed);

        let mut missing_scope = valid;
        missing_scope.dependency_scope = None;
        let next_publication = assess(Request::new(missing_scope, Some(rate())));
        assert_eq!(next_publication.policy, policy);
        assert_eq!(
            next_publication.decision,
            Decision::Unknown(UnknownReason::MissingDependencyScope)
        );
        assert!(next_publication.evidence.is_none());
        assert_eq!(next_publication.savings, Savings::NotAssessed);
        assert_eq!(next_publication.remediation, Remediation::NotAssessed);
    }
}

#[test]
fn quantity_partition_mismatch_is_unpriced_and_recovers_on_valid_evidence() {
    for policy in [PolicyId::EmptyTransitGateway, PolicyId::VpnSustainedIdle] {
        let valid = observation(policy);
        let mut consumer = Consumer::new();
        let accepted = consumer
            .apply(&[Request::new(valid, Some(rate()))])
            .unwrap();
        assert_eq!(accepted.len(), 1);
        assert!(
            accepted
                .first()
                .is_some_and(|publication| matches!(publication.savings, Savings::Priced(_)))
        );

        let mut wrong_subject = valid;
        wrong_subject.quantity.as_mut().unwrap().partition.subject += 1;
        let adverse = consumer
            .apply(&[Request::new(wrong_subject, Some(rate()))])
            .unwrap();
        assert_eq!(adverse.len(), 1);
        assert_eq!(
            adverse.first().map(|publication| publication.decision),
            Some(Decision::Match)
        );
        assert_eq!(
            adverse.first().map(|publication| publication.savings),
            Some(Savings::Unpriced(UnpricedReason::QuantityNotProven))
        );
        assert_eq!(
            consumer.findings().next().map(|finding| finding.savings),
            adverse.first().map(|publication| publication.savings)
        );

        let mut wrong_interval = valid;
        wrong_interval
            .quantity
            .as_mut()
            .unwrap()
            .partition
            .interval
            .end_ms += 1;
        let next_adverse = consumer
            .apply(&[Request::new(wrong_interval, Some(rate()))])
            .unwrap();
        assert_eq!(next_adverse.len(), 1);
        assert_eq!(
            next_adverse.first().map(|publication| publication.savings),
            Some(Savings::Unpriced(UnpricedReason::QuantityNotProven))
        );

        let recovered = consumer
            .apply(&[Request::new(valid, Some(rate()))])
            .unwrap();
        assert_eq!(recovered.len(), 1);
        assert!(
            recovered
                .first()
                .is_some_and(|publication| matches!(publication.savings, Savings::Priced(_)))
        );
    }
}

#[test]
fn transit_gateway_threshold_is_exact_and_active_attachment_is_no_match() {
    let at_threshold = observation(PolicyId::EmptyTransitGateway);
    let mut missing_routes = at_threshold;
    missing_routes.routes = None;
    let mut missing_bytes = at_threshold;
    missing_bytes.bytes = None;
    assert_eq!(
        assess(Request::new(missing_bytes, None)).decision,
        Decision::Unknown(UnknownReason::MissingSignal)
    );
    assert_eq!(
        assess(Request::new(missing_routes, None)).decision,
        Decision::Unknown(UnknownReason::MissingSignal)
    );

    let mut active_route = at_threshold;
    active_route.routes = Some(1);
    let mut active_bytes = at_threshold;
    active_bytes.bytes = Some(1);
    assert_eq!(
        assess(Request::new(active_bytes, None)).decision,
        Decision::NoMatch
    );
    assert_eq!(
        assess(Request::new(active_route, None)).decision,
        Decision::NoMatch
    );
    assert_eq!(at_threshold.attachments, Some(0));
    let publication = assess(Request::new(at_threshold, Some(rate())));
    assert_eq!(publication.decision, Decision::Match);
    assert!(matches!(publication.savings, Savings::Priced(_)));

    let mut above_threshold = at_threshold;
    above_threshold.attachments = Some(1);
    let next_publication = assess(Request::new(above_threshold, Some(rate())));
    assert_eq!(next_publication.decision, Decision::NoMatch);
    assert!(next_publication.evidence.is_none());
    assert_eq!(next_publication.savings, Savings::NoMatch);
    assert_eq!(next_publication.remediation, Remediation::NoMatch);
}

fn resource_for(policy: PolicyId, id: &str) -> ResourceKey {
    let kind = match policy {
        PolicyId::EmptyTransitGateway => "AWS::EC2::TransitGateway",
        PolicyId::VpnSustainedIdle => "AWS::EC2::VPNConnection",
    };
    ResourceKey {
        account: AccountId::parse("123456789012").unwrap(),
        region: Region::parse("us-east-1").unwrap(),
        kind: Kind::parse(kind).unwrap(),
        id: ResourceId::parse(id).unwrap(),
    }
}

fn amounts(csv: &str) -> Vec<&str> {
    csv.lines()
        .skip(1)
        .map(|line| line.split(',').nth(1).unwrap())
        .collect()
}

fn currencies(csv: &str) -> Vec<&str> {
    csv.lines()
        .skip(1)
        .map(|line| line.split(',').nth(2).unwrap())
        .collect()
}

fn periods(csv: &str) -> Vec<&str> {
    csv.lines()
        .skip(1)
        .map(|line| line.split(',').nth(3).unwrap())
        .collect()
}

fn sorted_amounts(csv: &str) -> Vec<&str> {
    let mut values = amounts(csv);
    values.sort_unstable();
    values
}

fn report_evidence(policy: PolicyId, resource: &ResourceKey) -> (Observation, ProvenRate) {
    let scope = scope_for(resource);
    let mut observation = observation(policy);
    observation.subject = Some(subject_for(resource));
    observation.subject_scope = Some(scope);
    observation.dependency_scope = Some(scope);
    let quantity = observation.quantity.as_mut().unwrap();
    quantity.scope = scope;
    quantity.partition = BillingPartition {
        policy,
        subject: subject_for(resource),
        interval: observation.interval.unwrap(),
        scope,
    };
    let original = rate();
    let rate = ProvenRate::new(
        original.amount_scaled(),
        original.currency(),
        original.unit(),
        original.rate_year(),
        original.rate_month(),
        original.rate_day(),
        original.source(),
        original.provenance(),
        scope,
    );
    (observation, rate)
}

fn report_request(policy: PolicyId, resource: ResourceKey) -> ReportRequest {
    report_request_with_rate(policy, resource, rate().amount_scaled())
}

fn report_request_with_rate(
    policy: PolicyId,
    resource: ResourceKey,
    amount_scaled: i128,
) -> ReportRequest {
    let (observation, rate) = report_evidence(policy, &resource);
    let inner_rate = ProvenRate::new(
        amount_scaled,
        rate.currency(),
        rate.unit(),
        rate.rate_year(),
        rate.rate_month(),
        rate.rate_day(),
        rate.source(),
        rate.provenance(),
        rate.scope(),
    );
    ReportRequest::new(Request::new(observation, Some(inner_rate)), resource).unwrap()
}

fn apply_one(consumer: &mut ReportConsumer, request: ReportRequest) -> Publication {
    let mut output = consumer.apply(&[request]).unwrap();
    assert_eq!(output.len(), 1);
    output.remove(0)
}

fn assert_priced(publication: &Publication, policy: PolicyId) {
    assert_eq!(publication.policy, policy);
    assert_eq!(publication.decision, Decision::Match);
    let evidence = publication.evidence.unwrap();
    assert_eq!(evidence.source, Some(rule_for(policy).source));
    assert_eq!(evidence.unit, Some(rule_for(policy).signal_unit));
    match policy {
        PolicyId::EmptyTransitGateway => assert_eq!(evidence.attachments, Some(0)),
        PolicyId::VpnSustainedIdle => {
            assert_eq!(evidence.series, Some(series(0)));
        }
    }
    assert!(matches!(
        publication.savings,
        Savings::Priced(amount) if amount.minor() == 36_000_000_000_000
    ));
    assert_eq!(publication.remediation, Remediation::ReviewCleanup);
}

fn report_request_with_currency(
    policy: PolicyId,
    resource: ResourceKey,
    currency: [u8; 3],
) -> ReportRequest {
    let (observation, rate) = report_evidence(policy, &resource);
    let inner_rate = ProvenRate::new(
        rate.amount_scaled(),
        currency,
        rate.unit(),
        rate.rate_year(),
        rate.rate_month(),
        rate.rate_day(),
        rate.source(),
        rate.provenance(),
        rate.scope(),
    );
    ReportRequest::new(Request::new(observation, Some(inner_rate)), resource).unwrap()
}

#[test]
fn savings_csv_priced_usd_row_is_monthly() -> Result<(), ReportError> {
    let policy = PolicyId::EmptyTransitGateway;
    let mut consumer = ReportConsumer::new();
    apply_one(
        &mut consumer,
        report_request(policy, resource_for(policy, "tgw-usd")),
    );
    let csv = consumer.savings_csv(&priced_policy())?;
    assert_eq!(amounts(&csv), ["3650"]);
    assert_eq!(currencies(&csv), ["USD"]);
    assert_eq!(periods(&csv), ["monthly"]);
    Ok(())
}

#[test]
fn savings_csv_eur_rate_keeps_the_finding_without_an_amount() -> Result<(), ReportError> {
    let policy = PolicyId::EmptyTransitGateway;
    let mut consumer = ReportConsumer::new();
    apply_one(
        &mut consumer,
        report_request_with_currency(policy, resource_for(policy, "tgw-eur"), *b"EUR"),
    );
    let csv = consumer.savings_csv(&priced_policy())?;
    assert_eq!(amounts(&csv), [""]);
    Ok(())
}

fn amount_coverage(csv: &str) -> Vec<(&str, &str)> {
    let mut rows: Vec<_> = csv
        .lines()
        .skip(1)
        .map(|line| {
            let fields: Vec<_> = line.split(',').collect();
            assert_eq!(fields.len(), 5);
            assert_eq!(fields[2], "USD");
            assert_eq!(fields[3], "monthly");
            (fields[1], fields[4])
        })
        .collect();
    rows.sort_unstable();
    rows
}

#[test]
fn savings_csv_preserves_known_zero_and_positive_beside_unknowns() -> Result<(), ReportError> {
    let policy = PolicyId::EmptyTransitGateway;
    let mut consumer = ReportConsumer::new();
    let zero = report_request_with_rate(policy, resource_for(policy, "tgw-zero"), 0);
    let priced = report_request(policy, resource_for(policy, "tgw-priced"));
    let tiny = report_request_with_rate(policy, resource_for(policy, "tgw-tiny"), 1);
    let eur = report_request_with_currency(policy, resource_for(policy, "tgw-eur"), *b"EUR");
    let resource = resource_for(policy, "tgw-missing");
    let (observation, _) = report_evidence(policy, &resource);
    let missing = ReportRequest::new(Request::new(observation, None), resource)?;
    consumer.apply(&[zero, priced, tiny, eur, missing])?;

    let findings = consumer.finding_records()?;
    assert_eq!(findings.len(), 5);
    assert_eq!(
        findings
            .iter()
            .filter(|finding| finding.envelope().amount_basis() == AmountBasis::KnownZero)
            .count(),
        1
    );
    assert_eq!(
        findings
            .iter()
            .filter(|finding| matches!(
                finding.envelope().amount_basis(),
                AmountBasis::Gross {
                    usd_micros: 3_650_000_000
                }
            ))
            .count(),
        1
    );
    let csv = consumer.savings_csv(&priced_policy())?;
    assert_eq!(
        amount_coverage(&csv),
        [
            ("", "known"),
            ("", "unknown"),
            ("", "unknown"),
            ("", "unknown"),
            ("3650", "known"),
        ]
    );
    let withheld = consumer.savings_csv(&RedactionPolicy::new(&[], &[], &[]))?;
    assert_eq!(amount_coverage(&withheld), [("", "unknown"); 5]);
    Ok(())
}

fn assert_blank_savings(consumer: &ReportConsumer, policy: PolicyId) -> Result<(), ReportError> {
    assert_eq!(consumer.findings().count(), 1);
    let ids = consumer.finding_ids()?;
    assert_eq!(ids.len(), 1);
    assert_eq!(ids.first().map(|(id, _)| *id), Some(policy));
    assert_eq!(amounts(&consumer.savings_csv(&priced_policy())?), [""]);
    Ok(())
}

#[test]
fn a_rate_below_one_micro_dollar_keeps_the_savings_priced() -> Result<(), ReportError> {
    let policy = PolicyId::EmptyTransitGateway;
    let request = report_request_with_rate(
        policy,
        resource_for(policy, "tgw-rate"),
        5 * PRICE_SCALE + 1,
    );
    let mut consumer = ReportConsumer::new();
    let published = consumer.apply(&[request])?;
    assert!(matches!(
        published.as_slice(),
        [Publication { savings: Savings::Priced(amount), .. }]
            if amount.minor() == 36_000_000_000_720
    ));
    let csv = consumer.savings_csv(&priced_policy())?;
    assert_eq!(amounts(&csv), ["3650"]);
    assert_eq!(currencies(&csv), ["USD"]);
    Ok(())
}

fn assert_invalid_vpn_signal(
    consumer: &mut ReportConsumer,
    policy: PolicyId,
    resource: &ResourceKey,
) -> Result<(), ReportError> {
    let (mut observation, rate) = report_evidence(policy, resource);
    let samples = &mut observation
        .series
        .as_mut()
        .ok_or(ReportError::ScopeMismatch)?
        .samples;
    assert!(samples.get_mut(7).is_some());
    if let Some(sample) = samples.get_mut(7) {
        sample.tunnels_up = -1;
    }
    let adverse = ReportRequest::new(Request::new(observation, Some(rate)), resource.clone())?;
    let rejected = apply_one(consumer, adverse);
    assert_eq!(
        rejected.decision,
        Decision::Unknown(UnknownReason::InvalidSignal)
    );
    assert!(rejected.evidence.is_none());
    assert_eq!(rejected.savings, Savings::NotAssessed);
    assert_blank_savings(consumer, policy)
}

fn assert_protected_report(
    consumer: &mut ReportConsumer,
    policy: PolicyId,
    resource: &ResourceKey,
) -> Result<(), ReportError> {
    let (mut observation, rate) = report_evidence(policy, resource);
    observation.protection = Some(Protection::Protected);
    let protected = ReportRequest::new(Request::new(observation, Some(rate)), resource.clone())?;
    let next_publication = apply_one(consumer, protected);
    assert_eq!(next_publication.policy, policy);
    assert_eq!(next_publication.decision, Decision::Match);
    assert!(next_publication.evidence.is_some());
    assert_eq!(
        next_publication.savings,
        Savings::Blocked(BlockReason::Protected)
    );
    assert_eq!(
        next_publication.remediation,
        Remediation::Blocked(BlockReason::Protected)
    );
    assert_blank_savings(consumer, policy)
}

fn assert_locked_report(
    consumer: &mut ReportConsumer,
    policy: PolicyId,
    resource: &ResourceKey,
) -> Result<(), ReportError> {
    let (mut next_observation, next_rate) = report_evidence(policy, resource);
    next_observation.protection = Some(Protection::RetentionLocked);
    let locked = ReportRequest::new(
        Request::new(next_observation, Some(next_rate)),
        resource.clone(),
    )?;
    let next_publication = apply_one(consumer, locked);
    assert_eq!(
        next_publication.savings,
        Savings::Blocked(BlockReason::RetentionLocked)
    );
    assert_eq!(
        next_publication.remediation,
        Remediation::Blocked(BlockReason::RetentionLocked)
    );
    assert_blank_savings(consumer, policy)
}

#[test]
fn report_projects_real_findings_and_clears_then_recovers_adverse_amounts()
-> Result<(), ReportError> {
    for (policy, id) in [
        (PolicyId::EmptyTransitGateway, "tgw-report"),
        (PolicyId::VpnSustainedIdle, "vpn-report"),
    ] {
        let resource = resource_for(policy, id);
        let mut consumer = ReportConsumer::new();
        let valid = report_request(policy, resource.clone());
        let submitted_series = valid.request.observation.series;
        let publication = apply_one(&mut consumer, valid.clone());
        if policy == PolicyId::VpnSustainedIdle {
            assert_eq!(
                publication
                    .evidence
                    .as_ref()
                    .ok_or(ReportError::MissingResource)?
                    .series,
                submitted_series
            );
        }
        assert_priced(&publication, policy);
        assert!(matches!(
            publication.savings,
            Savings::Priced(amount)
                if amount.quantity_scaled() == 720 * PRICE_SCALE
                    && amount.minor() == 36_000_000_000_000
        ));
        let ids = consumer.finding_ids()?;
        assert_eq!(ids.len(), 1);
        assert_eq!(ids.first().map(|(item_id, _)| *item_id), Some(policy));
        assert_eq!(amounts(&consumer.savings_csv(&priced_policy())?), ["3650"]);
        assert_eq!(
            periods(&consumer.savings_csv(&priced_policy())?),
            ["monthly"]
        );

        if policy == PolicyId::VpnSustainedIdle {
            assert_invalid_vpn_signal(&mut consumer, policy, &resource)?;
            assert_priced(&apply_one(&mut consumer, valid.clone()), policy);
            assert_eq!(amounts(&consumer.savings_csv(&priced_policy())?), ["3650"]);
        }

        assert_protected_report(&mut consumer, policy, &resource)?;

        let publication_copy = apply_one(&mut consumer, valid.clone());
        assert_priced(&publication_copy, policy);
        assert_eq!(amounts(&consumer.savings_csv(&priced_policy())?), ["3650"]);
        assert_eq!(
            consumer
                .finding_ids()
                .unwrap()
                .first()
                .map(|(_, item_id)| *item_id),
            ids.first().map(|(_, item_id)| *item_id)
        );

        assert_locked_report(&mut consumer, policy, &resource)?;

        let next_publication = apply_one(&mut consumer, valid);
        assert_priced(&next_publication, policy);
        assert_eq!(amounts(&consumer.savings_csv(&priced_policy())?), ["3650"]);
        assert_eq!(
            consumer
                .finding_ids()
                .unwrap()
                .first()
                .map(|(_, item_id)| *item_id),
            ids.first().map(|(_, item_id)| *item_id)
        );
    }
    Ok(())
}

#[test]
fn report_missing_subject_replaces_existing_finding_then_recovers() -> Result<(), ReportError> {
    for (policy, id) in [
        (PolicyId::EmptyTransitGateway, "tgw-missing-subject"),
        (PolicyId::VpnSustainedIdle, "vpn-missing-subject"),
    ] {
        let resource = resource_for(policy, id);
        let mut consumer = ReportConsumer::new();
        let valid = report_request(policy, resource.clone());
        assert_priced(&apply_one(&mut consumer, valid.clone()), policy);
        let stable_id = consumer
            .finding_ids()
            .unwrap()
            .first()
            .map(|(_, next_id)| *next_id);

        let (mut observation, rate) = report_evidence(policy, &resource);
        observation.subject = None;
        observation.quantity = None;
        let missing =
            ReportRequest::new(Request::new(observation, Some(rate)), resource.clone()).unwrap();
        let publication = apply_one(&mut consumer, missing);
        assert_eq!(publication.policy, policy);
        assert_eq!(publication.subject, None);
        assert_eq!(
            publication.decision,
            Decision::Unknown(UnknownReason::MissingSubject)
        );
        assert!(publication.evidence.is_none());
        assert_eq!(publication.savings, Savings::NotAssessed);
        assert_eq!(publication.remediation, Remediation::NotAssessed);
        assert_blank_savings(&consumer, policy)?;
        assert_eq!(consumer.findings().count(), 1);
        assert_eq!(
            consumer
                .finding_ids()
                .unwrap()
                .first()
                .map(|(_, item_id)| *item_id),
            stable_id
        );

        assert_priced(&apply_one(&mut consumer, valid), policy);
        assert_eq!(amounts(&consumer.savings_csv(&priced_policy())?), ["3650"]);
        assert_eq!(
            consumer
                .finding_ids()
                .unwrap()
                .first()
                .map(|(_, item_id)| *item_id),
            stable_id
        );
    }
    Ok(())
}

fn assert_missing_interval_report(
    consumer: &mut ReportConsumer,
    policy: PolicyId,
    resource: &ResourceKey,
) -> Result<(), ReportError> {
    let (mut observation, rate) = report_evidence(policy, resource);
    observation.interval = None;
    observation.quantity = None;
    let missing = ReportRequest::new(Request::new(observation, Some(rate)), resource.clone())?;
    let publication = apply_one(consumer, missing);
    assert_eq!(publication.policy, policy);
    assert_eq!(
        publication.decision,
        Decision::Unknown(UnknownReason::MissingInterval)
    );
    assert!(publication.evidence.is_none());
    assert_eq!(publication.savings, Savings::NotAssessed);
    assert_eq!(publication.remediation, Remediation::NotAssessed);
    assert_blank_savings(consumer, policy)
}

fn assert_missing_scope_report(
    consumer: &mut ReportConsumer,
    policy: PolicyId,
    resource: &ResourceKey,
) -> Result<(), ReportError> {
    let (mut next_observation, next_rate) = report_evidence(policy, resource);
    next_observation.dependency_scope = None;
    next_observation.quantity = None;
    let missing_scope = ReportRequest::new(
        Request::new(next_observation, Some(next_rate)),
        resource.clone(),
    )?;
    let next_publication = apply_one(consumer, missing_scope);
    assert_eq!(
        next_publication.decision,
        Decision::Unknown(UnknownReason::MissingDependencyScope)
    );
    assert_eq!(next_publication.savings, Savings::NotAssessed);
    assert_blank_savings(consumer, policy)
}

fn assert_active_report(
    consumer: &mut ReportConsumer,
    policy: PolicyId,
    resource: &ResourceKey,
) -> Result<(), ReportError> {
    let (mut next_observation, next_rate) = report_evidence(policy, resource);
    match policy {
        PolicyId::EmptyTransitGateway => next_observation.attachments = Some(1),
        PolicyId::VpnSustainedIdle => {
            let samples = &mut next_observation
                .series
                .as_mut()
                .ok_or(ReportError::ScopeMismatch)?
                .samples;
            let last = VPN_SERIES_DAYS
                .checked_sub(1)
                .ok_or(ReportError::ScopeMismatch)?;
            assert!(samples.get_mut(last).is_some());
            if let Some(sample) = samples.get_mut(last) {
                sample.tunnels_up = 1;
            }
        }
    }
    let active = ReportRequest::new(
        Request::new(next_observation, Some(next_rate)),
        resource.clone(),
    )?;
    let next_publication = apply_one(consumer, active);
    assert_eq!(next_publication.policy, policy);
    assert_eq!(next_publication.decision, Decision::NoMatch);
    assert!(next_publication.evidence.is_none());
    assert_eq!(next_publication.savings, Savings::NoMatch);
    assert_eq!(next_publication.remediation, Remediation::NoMatch);
    assert_blank_savings(consumer, policy)
}

#[test]
fn report_missing_field_and_active_counterexample_clear_then_recover() -> Result<(), ReportError> {
    for (policy, id) in [
        (PolicyId::EmptyTransitGateway, "tgw-adverse"),
        (PolicyId::VpnSustainedIdle, "vpn-adverse"),
    ] {
        let resource = resource_for(policy, id);
        let mut consumer = ReportConsumer::new();
        let valid = report_request(policy, resource.clone());
        assert_priced(&apply_one(&mut consumer, valid.clone()), policy);
        let stable_id = consumer
            .finding_ids()
            .unwrap()
            .first()
            .map(|(_, next_id)| *next_id);

        assert_missing_interval_report(&mut consumer, policy, &resource)?;

        assert_priced(&apply_one(&mut consumer, valid.clone()), policy);
        assert_eq!(amounts(&consumer.savings_csv(&priced_policy())?), ["3650"]);
        assert_eq!(
            consumer
                .finding_ids()
                .unwrap()
                .first()
                .map(|(_, item_id)| *item_id),
            stable_id
        );

        assert_missing_scope_report(&mut consumer, policy, &resource)?;
        assert_priced(&apply_one(&mut consumer, valid.clone()), policy);
        assert_eq!(amounts(&consumer.savings_csv(&priced_policy())?), ["3650"]);
        assert_eq!(
            consumer
                .finding_ids()
                .unwrap()
                .first()
                .map(|(_, item_id)| *item_id),
            stable_id
        );

        assert_active_report(&mut consumer, policy, &resource)?;

        assert_priced(&apply_one(&mut consumer, valid), policy);
        assert_eq!(amounts(&consumer.savings_csv(&priced_policy())?), ["3650"]);
        assert_eq!(
            consumer
                .finding_ids()
                .unwrap()
                .first()
                .map(|(_, item_id)| *item_id),
            stable_id
        );
    }
    Ok(())
}

#[test]
fn duplicate_report_evidence_is_idempotent_per_subject_and_policy() -> Result<(), ReportError> {
    let transit_gateway = report_request(
        PolicyId::EmptyTransitGateway,
        resource_for(PolicyId::EmptyTransitGateway, "tgw-duplicate"),
    );
    let vpn = report_request(
        PolicyId::VpnSustainedIdle,
        resource_for(PolicyId::VpnSustainedIdle, "vpn-duplicate"),
    );
    let batch = [
        transit_gateway.clone(),
        transit_gateway.clone(),
        vpn.clone(),
        vpn.clone(),
    ];
    let mut consumer = ReportConsumer::new();
    let publications = consumer.apply(&batch).unwrap();
    assert_eq!(publications.len(), 2);
    assert!(publications.iter().all(|publication| {
        publication.decision == Decision::Match && matches!(publication.savings, Savings::Priced(_))
    }));
    assert_eq!(consumer.findings().count(), 2);
    let ids = consumer.finding_ids()?;
    assert_eq!(ids.len(), 2);
    assert_eq!(
        ids.iter().map(|(policy, _)| *policy).collect::<Vec<_>>(),
        [PolicyId::EmptyTransitGateway, PolicyId::VpnSustainedIdle],
    );
    let mut ids_iter = ids.iter().map(|(_, id)| *id);
    let first_id = ids_iter.next();
    let second_id = ids_iter.next();
    assert_ne!(first_id, second_id);
    assert_eq!(
        amounts(&consumer.savings_csv(&priced_policy())?),
        ["3650", "3650"]
    );

    let next_publications = consumer.apply(&batch).unwrap();
    assert_eq!(next_publications.len(), 2);
    assert_eq!(consumer.findings().count(), 2);
    assert_eq!(consumer.finding_ids()?, ids);
    assert_eq!(
        amounts(&consumer.savings_csv(&priced_policy())?),
        ["3650", "3650"]
    );
    Ok(())
}

#[test]
fn same_id_across_scopes_keeps_amounts_bound_and_recovers() -> Result<(), ReportError> {
    let policy = PolicyId::EmptyTransitGateway;
    let first = resource_for(policy, "tgw-shared");
    let mut account_peer = first.clone();
    account_peer.account = AccountId::parse("210987654321").unwrap();
    let mut region_peer = first.clone();
    region_peer.region = Region::parse("us-west-2").unwrap();

    let account_request = report_request_with_rate(policy, account_peer.clone(), 6 * PRICE_SCALE);
    let mut consumer = ReportConsumer::new();
    consumer
        .apply(&[
            report_request_with_rate(policy, first, 5 * PRICE_SCALE),
            account_request.clone(),
            report_request_with_rate(policy, region_peer, 7 * PRICE_SCALE),
        ])
        .unwrap();
    assert_eq!(consumer.findings().count(), 3);
    assert_eq!(
        sorted_amounts(&consumer.savings_csv(&priced_policy())?),
        ["3650", "4380", "5110"],
    );
    let finding_ids = consumer.finding_ids()?;
    assert_eq!(finding_ids.len(), 3);
    let mut ids_iter = finding_ids.iter().map(|(_, id)| *id);
    let first_id = ids_iter.next();
    let second_id = ids_iter.next();
    let third_id = ids_iter.next();
    assert_eq!(first_id, second_id);
    assert_eq!(second_id, third_id);

    let (mut observation, rate) = report_evidence(policy, &account_peer);
    observation.protection = Some(Protection::Protected);
    let adverse =
        ReportRequest::new(Request::new(observation, Some(rate)), account_peer.clone()).unwrap();
    let subject = subject_for(&account_peer);
    let publication = consumer
        .apply(&[adverse])
        .unwrap()
        .into_iter()
        .find(|publication| publication.subject == Some(subject))
        .unwrap();
    assert_eq!(
        publication.savings,
        Savings::Blocked(BlockReason::Protected),
    );
    assert_eq!(
        sorted_amounts(&consumer.savings_csv(&priced_policy())?),
        ["", "3650", "5110"],
    );

    consumer.apply(&[account_request]).unwrap();
    assert_eq!(
        sorted_amounts(&consumer.savings_csv(&priced_policy())?),
        ["3650", "4380", "5110"],
    );
    Ok(())
}

#[test]
fn report_savings_project_monthly_billed_total_not_rate() -> Result<(), ReportError> {
    let policy = PolicyId::EmptyTransitGateway;
    let resource = resource_for(policy, "tgw-monthly-savings");
    let base = report_request(policy, resource.clone());
    let mut observation = base.request.observation;
    observation.quantity.as_mut().unwrap().amount_scaled = 720 * PRICE_SCALE;
    let request =
        ReportRequest::new(Request::new(observation, base.request.rate), resource).unwrap();
    let mut consumer = ReportConsumer::new();

    let publication = apply_one(&mut consumer, request);
    assert_eq!(publication.policy, policy);
    assert_eq!(publication.decision, Decision::Match);
    assert!(matches!(
        publication.savings,
        Savings::Priced(amount)
            if amount.minor() == 36_000_000_000_000
                && amount.quantity_scaled() == 720 * PRICE_SCALE
    ));
    assert_eq!(amounts(&consumer.savings_csv(&priced_policy())?), ["3650"]);
    assert_eq!(
        periods(&consumer.savings_csv(&priced_policy())?),
        ["monthly"]
    );
    Ok(())
}

#[test]
fn report_finding_projects_through_scoped_public_view_binding() {
    let resource = resource_for(PolicyId::EmptyTransitGateway, "tgw-view-binding");
    let mut peer = resource.clone();
    peer.account = AccountId::parse("210987654321").unwrap();
    let request = report_request(PolicyId::EmptyTransitGateway, resource.clone());
    let mut consumer = ReportConsumer::new();
    consumer.apply(&[request]).unwrap();
    let findings = consumer.finding_records().unwrap();
    let finding = &findings[0];
    let source = rule_for(PolicyId::EmptyTransitGateway)
        .source
        .as_str()
        .as_bytes();
    let coverage = [ResourceCoverageEvidence::new(
        &resource,
        Eligibility::Eligible,
        true,
        source,
    )];
    let links = [(&resource, source)];
    let findings_ref = [finding];

    let network_section = |resource_coverage, source_links| SectionInput {
        id: "network",
        status: SectionStatus::Complete,
        findings: &findings_ref,
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links,
        scope_explanations: &[],
        observed_at_ms: 0,
    };
    let mut builder = ViewBuilder::new();
    builder
        .add_section_with_finding_resources(
            network_section(&coverage, &links),
            &[FindingResourceBinding::new(finding, &resource)],
        )
        .unwrap();
    let section = builder.section("network").unwrap();
    assert_eq!(section.findings().len(), 1);
    assert_eq!(section.findings()[0].resource(), &resource);

    let wrong_coverage = [ResourceCoverageEvidence::new(
        &peer,
        Eligibility::Eligible,
        true,
        source,
    )];
    let wrong_links = [(&peer, source)];
    let mut wrong_builder = ViewBuilder::new();
    assert!(matches!(
        wrong_builder.add_section_with_finding_resources(
            network_section(&wrong_coverage, &wrong_links),
            &[FindingResourceBinding::new(finding, &peer)],
        ),
        Ok(())
    ));
}

fn wrong_observation_request(resource: &ResourceKey) -> Result<ReportRequest, ReportError> {
    let (mut next_observation, next_rate) =
        report_evidence(PolicyId::EmptyTransitGateway, resource);
    next_observation.subject_scope = Some(SCOPE);
    next_observation.dependency_scope = Some(SCOPE);
    ReportRequest::new(
        Request::new(next_observation, Some(next_rate)),
        resource.clone(),
    )
}

fn wrong_quantity_request(resource: &ResourceKey) -> Result<ReportRequest, ReportError> {
    let (mut next_observation, next_rate) =
        report_evidence(PolicyId::EmptyTransitGateway, resource);
    assert!(next_observation.quantity.is_some());
    if let Some(quantity) = next_observation.quantity.as_mut() {
        quantity.scope = SCOPE;
    }
    ReportRequest::new(
        Request::new(next_observation, Some(next_rate)),
        resource.clone(),
    )
}

fn wrong_partition_scope_request(resource: &ResourceKey) -> Result<ReportRequest, ReportError> {
    let (mut next_observation, next_rate) =
        report_evidence(PolicyId::EmptyTransitGateway, resource);
    assert!(next_observation.quantity.is_some());
    if let Some(quantity) = next_observation.quantity.as_mut() {
        quantity.partition.scope = SCOPE;
    }
    ReportRequest::new(
        Request::new(next_observation, Some(next_rate)),
        resource.clone(),
    )
}

fn wrong_rate_request(resource: &ResourceKey) -> Result<ReportRequest, ReportError> {
    let (next_observation, next_rate) = report_evidence(PolicyId::EmptyTransitGateway, resource);
    let foreign_rate = ProvenRate::new(
        next_rate.amount_scaled(),
        next_rate.currency(),
        next_rate.unit(),
        next_rate.rate_year(),
        next_rate.rate_month(),
        next_rate.rate_day(),
        next_rate.source(),
        next_rate.provenance(),
        SCOPE,
    );
    ReportRequest::new(
        Request::new(next_observation, Some(foreign_rate)),
        resource.clone(),
    )
}

#[test]
fn report_withholds_resource_scope_and_subject_mismatches() -> Result<(), ReportError> {
    let resource = resource_for(PolicyId::EmptyTransitGateway, "tgw-scope");
    let mut consumer = ReportConsumer::new();
    let valid = report_request(PolicyId::EmptyTransitGateway, resource.clone());
    let scope = valid
        .request
        .observation
        .dependency_scope
        .ok_or(ReportError::ScopeMismatch)?;
    assert_eq!(scope.account, 123_456_789_012);
    assert_eq!(valid.request.observation.subject_scope, Some(scope));
    assert_eq!(
        valid
            .request
            .observation
            .quantity
            .ok_or(ReportError::ScopeMismatch)?
            .scope,
        scope
    );
    assert_eq!(
        valid
            .request
            .rate
            .ok_or(ReportError::ScopeMismatch)?
            .scope(),
        scope
    );
    consumer.apply(&[valid])?;
    let baseline = consumer.savings_csv(&priced_policy())?;

    let (mut observation, rate) = report_evidence(PolicyId::EmptyTransitGateway, &resource);
    observation.subject = Some(subject_for(&resource).wrapping_add(1));
    let wrong_subject = ReportRequest::new(Request::new(observation, Some(rate)), resource.clone());

    for attempt in [
        wrong_subject,
        wrong_observation_request(&resource),
        wrong_quantity_request(&resource),
        wrong_partition_scope_request(&resource),
        wrong_rate_request(&resource),
    ] {
        assert!(matches!(attempt, Err(ReportError::ScopeMismatch)));
        assert_eq!(consumer.savings_csv(&priced_policy())?, baseline);
    }

    let (mut next_observation, next_rate) =
        report_evidence(PolicyId::EmptyTransitGateway, &resource);
    next_observation.dependency_scope = None;
    let missing_scope = ReportRequest::new(
        Request::new(next_observation, Some(next_rate)),
        resource.clone(),
    )?;
    let publication = apply_one(&mut consumer, missing_scope);
    assert_eq!(
        publication.decision,
        Decision::Unknown(UnknownReason::MissingDependencyScope)
    );
    assert_eq!(publication.savings, Savings::NotAssessed);
    assert_blank_savings(&consumer, PolicyId::EmptyTransitGateway)?;
    consumer.apply(&[report_request(PolicyId::EmptyTransitGateway, resource)])?;
    assert_eq!(consumer.savings_csv(&priced_policy())?, baseline);
    Ok(())
}

#[test]
fn report_tgw_threshold_is_exact_and_recovers_after_active_attachment() -> Result<(), ReportError> {
    let policy = PolicyId::EmptyTransitGateway;
    let resource = resource_for(policy, "tgw-report-threshold");
    let valid = report_request(policy, resource.clone());
    let mut consumer = ReportConsumer::new();
    assert_priced(&apply_one(&mut consumer, valid.clone()), policy);
    assert_eq!(amounts(&consumer.savings_csv(&priced_policy())?), ["3650"]);

    let (mut observation, rate) = report_evidence(policy, &resource);
    observation.attachments = Some(1);
    let active =
        ReportRequest::new(Request::new(observation, Some(rate)), resource.clone()).unwrap();
    let publication = apply_one(&mut consumer, active);
    assert_eq!(publication.decision, Decision::NoMatch);
    assert_eq!(publication.savings, Savings::NoMatch);
    assert_eq!(amounts(&consumer.savings_csv(&priced_policy())?), [""]);

    assert_priced(&apply_one(&mut consumer, valid), policy);
    assert_eq!(amounts(&consumer.savings_csv(&priced_policy())?), ["3650"]);
    Ok(())
}

#[test]
fn savings_csv_redacts_the_callers_configured_identifiers() -> Result<(), ReportError> {
    let policy = PolicyId::EmptyTransitGateway;
    let resource = resource_for(policy, "tgw-private-name");
    let mut consumer = ReportConsumer::new();
    apply_one(&mut consumer, report_request(policy, resource.clone()));
    let open = consumer.savings_csv(&priced_policy())?;
    assert!(open.contains(resource.account.as_str()));
    let accounts = [resource.account.clone()];
    let resources = [resource.id.clone()];
    let redaction = RedactionPolicy::new(&accounts, &resources, &[]).with_cost_consent();
    let shared = consumer.savings_csv(&redaction)?;
    assert!(!shared.contains(resource.account.as_str()));
    assert_eq!(amounts(&shared), ["3650"]);
    Ok(())
}

#[test]
fn evidence_identity_tracks_the_subject_scope() {
    let policy = PolicyId::EmptyTransitGateway;
    let resource = resource_for(policy, "tgw-scope-identity");
    let (observation, rate) = report_evidence(policy, &resource);
    let original = super::report::evidence_reference(&Request::new(observation, Some(rate)));
    let mut moved = observation;
    moved.subject_scope = Some(SCOPE);
    assert_ne!(
        super::report::evidence_reference(&Request::new(moved, Some(rate))),
        original
    );
    let mut swapped = observation;
    swapped.subject_scope = None;
    assert_ne!(
        super::report::evidence_reference(&Request::new(swapped, Some(rate))),
        original
    );
}

#[test]
fn interval_covers_the_lookback_from_the_exact_boundary() {
    assert!(interval_admits(1_000, 1_000));
    assert!(interval_admits(1_001, 1_000));
    assert!(!interval_admits(999, 1_000));
    assert!(!interval_admits(0, 0));
    assert!(!interval_admits(-1, -1));
}

#[test]
fn price_scale_and_evidence_source_names_match_the_published_contract() {
    assert_eq!(price_scale(), 10_000_000_000);
    for (source, name) in [
        (
            EvidenceSource::Ec2TransitGatewayAttachments,
            "ec2:transit-gateway-attachments",
        ),
        (
            EvidenceSource::CloudWatchVpnTunnelMetrics,
            "cloudwatch:vpn-tunnel-metrics",
        ),
        (EvidenceSource::BillingHoursLedger, "billing:hours-ledger"),
    ] {
        assert_eq!(source.as_str(), name);
    }
}

#[test]
fn same_subject_batch_conflict_is_atomic() {
    let resource = resource_for(PolicyId::EmptyTransitGateway, "tgw-conflict");
    let mut consumer = ReportConsumer::new();
    let first = report_request(PolicyId::EmptyTransitGateway, resource.clone());
    let (mut changed_observation, changed_rate) =
        report_evidence(PolicyId::EmptyTransitGateway, &resource);
    changed_observation.attachments = Some(1);
    let changed = ReportRequest::new(
        Request::new(changed_observation, Some(changed_rate)),
        resource,
    )
    .unwrap();
    assert!(consumer.apply(&[first.clone(), changed]).is_err());
    assert_eq!(consumer.findings().count(), 0);
    assert!(consumer.apply(&[first]).is_ok());
    assert_eq!(consumer.findings().count(), 1);
}
