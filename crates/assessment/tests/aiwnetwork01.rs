#[path = "networking_cost/support.rs"]
mod support;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::waste::wnetwork01::{
    Association, CheckId, CurrencyCode, Decision, DependencyScope, DeployedNetwork, Evidence,
    Interval, NetworkConsumerError, NetworkKind, NetworkReportError, PriceEvidence,
    PriceObservation, Protection, Provenance, Source, Unit, UnknownReason, UnpricedReason,
    assess_batch, assess_deployed, assess_report_batch, classify, interval_within_lookback,
    policy_for, stable_id, stable_resource_subject_id,
};
use inventory_core::inventory::{AccountId, ResourceId};
use proptest::prelude::*;
use proptest::test_runner::{Config as ProptestConfig, TestRunner};
use support::*;

const INTERVAL: Interval = Interval {
    start_ms: 1_748_649_600_000,
    end_ms: 1_748_736_000_000,
};

const SUBJECT: u64 = 41;
const HEADER_ONLY_SAVINGS_CSV: &str = "account,amount,currency,period,coverage\r\n";

fn report_view<'a>(
    findings: &'a [&'a Finding],
    keys: &'a [ResourceKey],
    source: &'a [u8],
    observed_at_ms: u64,
) -> Result<AssessmentView<'a>, Box<dyn std::error::Error>> {
    let mut coverage = Vec::new();
    coverage.try_reserve_exact(keys.len())?;
    for key in keys {
        coverage.push(ResourceCoverageEvidence::new(
            key,
            Eligibility::Eligible,
            true,
            source,
        ));
    }
    let source_links: Vec<_> = keys.iter().map(|key| (key, source)).collect();
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "network",
        status: SectionStatus::Complete,
        findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: u32::try_from(keys.len())?,
            observed: u32::try_from(keys.len())?,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &source_links,
        scope_explanations: &[],
        observed_at_ms,
    })?;
    Ok(builder.finish())
}

fn network_finding<'a>(
    key: &'a ResourceKey,
    check: CheckId,
    observed_at_ms: u64,
    amount: i128,
) -> Result<Finding, Box<dyn std::error::Error>> {
    let scope = format!("aws/{}", key.account.as_str());
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, scope.as_bytes())?,
        CoverageClass::Fresh,
        ReasonCode::None,
        observed_at_ms,
        1000,
        AmountBasis::Gross {
            usd_micros: u64::try_from(amount / 10_000)?,
        },
    )?;
    let rule = stable_id(check);
    Ok(Finding::new(
        rule.as_bytes(),
        b"1",
        key.id.as_str().as_bytes(),
        b"ec2://network-observation",
        EvidenceReference::from_bytes(*key.digest().as_bytes()),
        observed_at_ms,
        envelope,
    )?)
}

fn hygiene(check: CheckId) -> Evidence {
    let (kind, association, routes, source) = match check {
        CheckId::UnassociatedElasticIp => (
            NetworkKind::ElasticIp,
            Some(Association::Unassociated),
            None,
            Source::Ec2Addresses,
        ),
        CheckId::NatWithoutRouteReferences => (
            NetworkKind::NatGateway,
            None,
            Some(0),
            Source::Ec2NatGateways,
        ),
    };
    Evidence {
        subject: Some(SUBJECT),
        resource_identity: None,
        kind: Some(kind),
        association,
        route_references: routes,
        interval: Some(INTERVAL),
        observed_at_ms: Some(INTERVAL.end_ms),
        dependency_scope: Some(DependencyScope::Complete),
        source: Some(source),
        provenance: Some(Provenance::Observed),
        unit: Some(Unit::Hours),
        quantity: Some(HOUR_SCALE),
        protection: Some(Protection::Unprotected),
        active_counterexample: Some(false),
    }
}

fn priced(check: CheckId, amount: i128) -> PriceEvidence {
    PriceEvidence::Priced(PriceObservation {
        check,
        subject: Some(SUBJECT),
        interval: Some(INTERVAL),
        quantity: Some(HOUR_SCALE),
        unit: Some(Unit::Hours),
        source: Some(Source::AwsPriceIndex),
        provenance: Some(Provenance::Observed),
        currency: CurrencyCode::Usd,
        amount,
    })
}

fn identity(mut evidence: Evidence, resource: &ResourceKey) -> Evidence {
    evidence.resource_identity = Some(*resource.digest().as_bytes());
    evidence
}

fn deployed<'a>(
    check: CheckId,
    _subject: u64,
    mut evidence: Evidence,
    resource: &'a ResourceKey,
    resources: &'a [NetworkingResource<'a>],
    specs: &'a [ComponentRateSpec<'a>; 4],
    at: PriceInstant,
) -> DeployedNetwork<'a> {
    let subject_id = stable_resource_subject_id(resource);
    evidence.subject = Some(subject_id);
    DeployedNetwork {
        check,
        subject_id,
        subject_resource: resource,
        evidence: identity(evidence, resource),
        networking: support::evidence(resource, resources, specs, None, None, at),
        price_source: Some(Source::AwsPriceIndex),
        price_provenance: Some(Provenance::Observed),
    }
}

fn subject_of(decision: &Decision) -> Option<u64> {
    match decision {
        Decision::Protected { evidence }
        | Decision::NotAssessed { evidence, .. }
        | Decision::BelowThreshold { evidence, .. }
        | Decision::Priced { evidence, .. } => Some(evidence.subject),
        Decision::NoMatch | Decision::Unknown { .. } => None,
    }
}

#[test]
fn real_caller_isolates_each_deployed_network_id() -> FixtureResult<()> {
    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let specs = all_specs();

    let eip_resource = fixtures.resource("AWS::EC2::EIP")?;
    let eip_resources = [NetworkingResource {
        component: NetworkingComponent::PublicIpv4,
        hours: hours("1")?,
        shared_address: None,
    }];
    let eip = assess_deployed(
        &index,
        deployed(
            CheckId::UnassociatedElasticIp,
            stable_resource_subject_id(&eip_resource),
            hygiene(CheckId::UnassociatedElasticIp),
            &eip_resource,
            &eip_resources,
            &specs,
            fixtures.instant(),
        ),
    )?;
    ensure_eq(eip.savings(), Some(50_000_000), "EIP savings")?;
    let Decision::Priced {
        evidence: eip_evidence,
        component: eip_component,
    } = eip
    else {
        return Err("unassociated EIP must be priced through the real caller".into());
    };
    ensure_eq(eip_evidence.check, CheckId::UnassociatedElasticIp, "EIP ID")?;
    ensure_eq(eip_component.amount, 50_000_000, "EIP amount")?;
    ensure_eq(eip_component.quantity, HOUR_SCALE, "EIP quantity")?;
    ensure_eq(eip_component.interval, INTERVAL, "EIP interval")?;
    ensure_eq(
        eip_component.source,
        Source::Ec2Addresses,
        "EIP usage source",
    )?;
    ensure_eq(
        eip_component.price_source,
        Source::AwsPriceIndex,
        "EIP price source",
    )?;
    ensure_eq(
        eip_component.price_provenance,
        Provenance::Observed,
        "EIP price provenance",
    )?;

    let nat_resource = fixtures.resource("AWS::EC2::NatGateway")?;
    let nat_resources = [NetworkingResource {
        component: NetworkingComponent::NatGateway,
        hours: hours("1")?,
        shared_address: None,
    }];
    let nat_subject = stable_resource_subject_id(&nat_resource);
    let nat_input = deployed(
        CheckId::NatWithoutRouteReferences,
        nat_subject,
        hygiene(CheckId::NatWithoutRouteReferences),
        &nat_resource,
        &nat_resources,
        &specs,
        fixtures.instant(),
    );
    let nat = assess_deployed(&index, nat_input)?;
    ensure_eq(nat.savings(), Some(450_000_000), "NAT savings")?;
    let Decision::Priced {
        evidence: nat_evidence,
        component: nat_component,
    } = nat
    else {
        return Err("route-free NAT must be priced through the real caller".into());
    };
    ensure_eq(
        nat_evidence.check,
        CheckId::NatWithoutRouteReferences,
        "NAT ID",
    )?;
    ensure_eq(nat_component.amount, 450_000_000, "NAT amount")?;
    ensure_eq(nat_component.quantity, HOUR_SCALE, "NAT quantity")?;
    ensure_eq(nat_component.interval, INTERVAL, "NAT interval")?;
    ensure_eq(
        nat_component.source,
        Source::Ec2NatGateways,
        "NAT usage source",
    )?;
    ensure_eq(
        nat_component.price_source,
        Source::AwsPriceIndex,
        "NAT price source",
    )?;

    let mut other_resource = fixtures.resource("AWS::EC2::NatGateway")?;
    other_resource.id = ResourceId::parse("nat-other")?;
    let mismatched_networking = DeployedNetwork {
        subject_resource: &other_resource,
        evidence: identity(nat_input.evidence, &other_resource),
        networking: support::evidence(
            &other_resource,
            &nat_resources,
            &specs,
            None,
            None,
            fixtures.instant(),
        ),
        ..nat_input
    };
    let mismatched_resource = mismatched_networking;
    let mismatch_decision = assess_deployed(&index, mismatched_resource)?;
    ensure_eq(
        mismatch_decision,
        Decision::Unknown {
            check: CheckId::NatWithoutRouteReferences,
            reason: UnknownReason::SubjectMismatch,
        },
        "same-kind evidence cannot price a different resource key",
    )?;
    ensure_eq(
        mismatch_decision.savings(),
        None,
        "resource mismatch has no savings",
    )?;
    let missing_nat_routes = DeployedNetwork {
        evidence: Evidence {
            route_references: None,
            ..nat_input.evidence
        },
        ..nat_input
    };
    let missing_nat_decision = assess_deployed(&index, missing_nat_routes)?;
    ensure_eq(
        missing_nat_decision.savings(),
        None,
        "missing NAT route evidence has no savings",
    )?;
    ensure_eq(
        missing_nat_decision,
        Decision::Unknown {
            check: CheckId::NatWithoutRouteReferences,
            reason: UnknownReason::MissingSignal,
        },
        "missing NAT route evidence is not zero routes",
    )?;
    ensure_eq(
        assess_deployed(&index, nat_input)?.savings(),
        Some(450_000_000),
        "valid NAT recovers after missing route evidence",
    )?;
    let active_nat = DeployedNetwork {
        evidence: Evidence {
            active_counterexample: Some(true),
            route_references: Some(0),
            ..nat_input.evidence
        },
        ..nat_input
    };
    let active_nat_decision = assess_deployed(&index, active_nat)?;
    ensure_eq(
        active_nat_decision,
        Decision::NoMatch,
        "active NAT counterexample",
    )?;
    ensure_eq(
        active_nat_decision.savings(),
        None,
        "active NAT has no savings",
    )?;
    ensure(
        matches!(
            assess_batch(&index, &[nat_input, active_nat]),
            Err(NetworkConsumerError::ConflictingEvidence { .. })
        ),
        "active NAT conflicting with the valid row rejects the whole batch",
    )?;

    ensure_eq(
        classify(
            CheckId::NatWithoutRouteReferences,
            hygiene(CheckId::UnassociatedElasticIp),
            priced(CheckId::NatWithoutRouteReferences, 450_000_000),
        ),
        Decision::NoMatch,
        "EIP evidence cannot satisfy the NAT ID",
    )?;
    ensure_eq(
        classify(
            CheckId::UnassociatedElasticIp,
            hygiene(CheckId::NatWithoutRouteReferences),
            priced(CheckId::UnassociatedElasticIp, 50_000_000),
        ),
        Decision::NoMatch,
        "NAT evidence cannot satisfy the EIP ID",
    )?;
    Ok(())
}

#[test]
fn real_caller_preserves_an_explicit_unpriced_reason() -> FixtureResult<()> {
    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let resource = fixtures.resource("AWS::EC2::EIP")?;
    let resources = [NetworkingResource {
        component: NetworkingComponent::PublicIpv4,
        hours: hours("1")?,
        shared_address: None,
    }];
    let mut specs = all_specs();
    let eip_spec = specs.first_mut().ok_or("EIP rate fixture is absent")?;
    eip_spec.sku = "MISSING-EIP-SKU";
    eip_spec.dimension_code = "MISSING-EIP-RATE";
    let decision = assess_deployed(
        &index,
        deployed(
            CheckId::UnassociatedElasticIp,
            SUBJECT,
            hygiene(CheckId::UnassociatedElasticIp),
            &resource,
            &resources,
            &specs,
            fixtures.instant(),
        ),
    )?;
    ensure_eq(decision.savings(), None, "unpriced savings")?;
    ensure(!decision.cleanup_guidance_allowed(), "unpriced guidance")?;
    let Decision::NotAssessed { evidence, reason } = decision else {
        return Err("an unresolved real rate must be explicitly unpriced".into());
    };
    ensure_eq(
        evidence.check,
        CheckId::UnassociatedElasticIp,
        "unpriced ID",
    )?;
    ensure_eq(reason, UnpricedReason::SkuAbsent, "unpriced reason")?;
    Ok(())
}

#[test]
fn missing_evidence_and_active_counterexamples_fail_closed() -> FixtureResult<()> {
    let check = CheckId::UnassociatedElasticIp;
    let valid = hygiene(check);
    let price = priced(check, policy_for(check).threshold);
    let missing_signal = Evidence {
        association: None,
        ..valid
    };
    ensure_eq(
        classify(check, missing_signal, price),
        Decision::Unknown {
            check,
            reason: UnknownReason::MissingSignal,
        },
        "missing required signal",
    )?;
    let missing_interval = Evidence {
        interval: None,
        ..valid
    };
    ensure_eq(
        classify(check, missing_interval, price),
        Decision::Unknown {
            check,
            reason: UnknownReason::MissingInterval,
        },
        "missing interval",
    )?;
    let missing_scope = Evidence {
        dependency_scope: None,
        ..valid
    };
    ensure_eq(
        classify(check, missing_scope, price),
        Decision::Unknown {
            check,
            reason: UnknownReason::MissingDependencyScope,
        },
        "missing dependency scope",
    )?;
    let partial_scope = Evidence {
        dependency_scope: Some(DependencyScope::Partial),
        ..valid
    };
    ensure_eq(
        classify(check, partial_scope, price).savings(),
        None,
        "partial scope has no savings",
    )?;
    let missing_active = Evidence {
        active_counterexample: None,
        ..valid
    };
    ensure_eq(
        classify(check, missing_active, price),
        Decision::Unknown {
            check,
            reason: UnknownReason::MissingActiveCounterexample,
        },
        "missing counterexample observation",
    )?;
    let Decision::NotAssessed { reason, .. } = classify(check, valid, PriceEvidence::Missing)
    else {
        return Err("missing price evidence must be not-assessed".into());
    };
    ensure_eq(
        reason,
        UnpricedReason::EvidenceUnavailable,
        "missing price reason",
    )?;
    ensure_eq(
        classify(check, valid, PriceEvidence::Missing).savings(),
        None,
        "missing price has no savings",
    )?;
    let active = Evidence {
        active_counterexample: Some(true),
        ..valid
    };
    ensure_eq(
        classify(check, active, price),
        Decision::NoMatch,
        "active counterexample",
    )?;
    let associated = Evidence {
        association: Some(Association::Associated),
        ..valid
    };
    ensure_eq(
        classify(check, associated, price),
        Decision::NoMatch,
        "associated EIP",
    )?;
    let nat_check = CheckId::NatWithoutRouteReferences;
    let nat_routes = Evidence {
        route_references: Some(1),
        ..hygiene(nat_check)
    };
    ensure_eq(
        classify(
            nat_check,
            nat_routes,
            priced(nat_check, policy_for(nat_check).threshold),
        ),
        Decision::NoMatch,
        "referenced NAT",
    )?;
    Ok(())
}

#[test]
fn threshold_duplicates_conflicts_and_reordering_are_deterministic() -> FixtureResult<()> {
    for check in [
        CheckId::UnassociatedElasticIp,
        CheckId::NatWithoutRouteReferences,
    ] {
        let threshold = policy_for(check).threshold;
        let evidence = hygiene(check);
        let below_threshold = threshold
            .checked_sub(1)
            .ok_or("policy threshold cannot be decremented")?;
        ensure_eq(
            classify(check, evidence, priced(check, below_threshold)).savings(),
            Some(0),
            "below threshold is an evidenced zero",
        )?;
        ensure_eq(
            classify(check, evidence, priced(check, threshold)).savings(),
            Some(threshold),
            "exact threshold matches",
        )?;
        let above_threshold = threshold
            .checked_add(1)
            .ok_or("policy threshold cannot be incremented")?;
        ensure_eq(
            classify(check, evidence, priced(check, above_threshold)).savings(),
            Some(above_threshold),
            "above threshold matches",
        )?;
    }

    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let resource = fixtures.resource("AWS::EC2::EIP")?;
    let resources = [NetworkingResource {
        component: NetworkingComponent::PublicIpv4,
        hours: hours("1")?,
        shared_address: None,
    }];
    let specs = all_specs();
    let input = deployed(
        CheckId::UnassociatedElasticIp,
        SUBJECT,
        hygiene(CheckId::UnassociatedElasticIp),
        &resource,
        &resources,
        &specs,
        fixtures.instant(),
    );
    let mut other_resource = fixtures.resource("AWS::EC2::EIP")?;
    other_resource.id = ResourceId::parse("net-other")?;
    let mismatched_resource = DeployedNetwork {
        subject_resource: &other_resource,
        networking: support::evidence(
            &other_resource,
            &resources,
            &specs,
            None,
            None,
            fixtures.instant(),
        ),
        ..input
    };
    let mismatch_decision = assess_deployed(&index, mismatched_resource)?;
    ensure_eq(
        mismatch_decision,
        Decision::Unknown {
            check: CheckId::UnassociatedElasticIp,
            reason: UnknownReason::SubjectMismatch,
        },
        "same-kind evidence cannot price a different resource key",
    )?;
    ensure_eq(
        mismatch_decision.savings(),
        None,
        "resource mismatch has no savings",
    )?;
    let duplicate = assess_batch(&index, &[input, input])?;
    ensure_eq(duplicate.len(), 1, "exact duplicate deduplication")?;

    let conflicting_quantity = HOUR_SCALE
        .checked_mul(2)
        .ok_or("fixture quantity overflow")?;
    let conflicting_evidence = Evidence {
        quantity: Some(conflicting_quantity),
        ..hygiene(CheckId::UnassociatedElasticIp)
    };
    let conflicting = deployed(
        CheckId::UnassociatedElasticIp,
        stable_resource_subject_id(&resource),
        conflicting_evidence,
        &resource,
        &resources,
        &specs,
        fixtures.instant(),
    );
    ensure(
        matches!(
            assess_batch(&index, &[input, conflicting]),
            Err(NetworkConsumerError::ConflictingEvidence { .. })
        ),
        "conflicting duplicate evidence fails the whole batch",
    )?;

    let mut later_resource = fixtures.resource("AWS::EC2::EIP")?;
    later_resource.id = ResourceId::parse("net-later")?;
    let later_subject = stable_resource_subject_id(&later_resource);
    let mismatched_subject = DeployedNetwork {
        subject_id: stable_resource_subject_id(&resource) ^ 1,
        ..input
    };
    let subject_mismatch = assess_deployed(&index, mismatched_subject)?;
    ensure_eq(
        subject_mismatch.savings(),
        None,
        "caller subject mismatch has no savings",
    )?;
    let mismatched_subject_for_later_resource = DeployedNetwork {
        subject_id: stable_resource_subject_id(&resource),
        subject_resource: &resource,
        networking: support::evidence(
            &later_resource,
            &resources,
            &specs,
            None,
            None,
            fixtures.instant(),
        ),
        ..deployed(
            CheckId::UnassociatedElasticIp,
            stable_resource_subject_id(&resource),
            identity(input.evidence, &resource),
            &resource,
            &resources,
            &specs,
            fixtures.instant(),
        )
    };
    let mismatched_subject_decision =
        assess_deployed(&index, mismatched_subject_for_later_resource)?;
    ensure_eq(
        mismatched_subject_decision,
        Decision::Unknown {
            check: CheckId::UnassociatedElasticIp,
            reason: UnknownReason::SubjectMismatch,
        },
        "subject resource A cannot bind pricing resource B",
    )?;
    ensure_eq(
        mismatched_subject_decision.savings(),
        None,
        "cross-resource price evidence has no savings",
    )?;
    let mismatched_resource_identity = DeployedNetwork {
        evidence: identity(input.evidence, &later_resource),
        ..input
    };
    let identity_mismatch = assess_deployed(&index, mismatched_resource_identity)?;
    ensure_eq(
        identity_mismatch,
        Decision::Unknown {
            check: CheckId::UnassociatedElasticIp,
            reason: UnknownReason::SubjectMismatch,
        },
        "evidence for a different resource cannot price this resource",
    )?;
    let mismatched_evidence = DeployedNetwork {
        evidence: Evidence {
            resource_identity: None,
            ..input.evidence
        },
        ..input
    };
    let evidence_mismatch = assess_deployed(&index, mismatched_evidence)?;
    ensure_eq(
        evidence_mismatch,
        Decision::Unknown {
            check: CheckId::UnassociatedElasticIp,
            reason: UnknownReason::SubjectMismatch,
        },
        "resource evidence must bind the pricing resource",
    )?;
    ensure_eq(
        subject_mismatch,
        Decision::Unknown {
            check: CheckId::UnassociatedElasticIp,
            reason: UnknownReason::SubjectMismatch,
        },
        "caller subject cannot price a different resource",
    )?;
    ensure_eq(
        subject_mismatch.savings(),
        None,
        "subject mismatch has no savings",
    )?;
    let later = deployed(
        CheckId::UnassociatedElasticIp,
        later_subject,
        hygiene(CheckId::UnassociatedElasticIp),
        &later_resource,
        &resources,
        &specs,
        fixtures.instant(),
    );
    let forward = assess_batch(&index, &[input, later])?;
    let reverse = assess_batch(&index, &[later, input])?;
    ensure_eq(&forward, &reverse, "batch reordering")?;
    ensure_eq(forward.len(), 2, "exactly two batch results were expected")?;
    let (first, second) = forward
        .as_slice()
        .split_first()
        .ok_or("two batch results were expected")?;
    let second = second.first().ok_or("two batch results were expected")?;
    ensure_eq(
        subject_of(first),
        Some(stable_resource_subject_id(&resource)),
        "sorted first subject",
    )?;
    ensure_eq(
        subject_of(second),
        Some(later_subject),
        "sorted second subject",
    )?;
    Ok(())
}

#[test]
fn eip_adverse_and_protected_results_do_not_publish_cleanup_savings() -> FixtureResult<()> {
    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let specs = all_specs();
    let resource = fixtures.resource("AWS::EC2::EIP")?;
    let resources = [NetworkingResource {
        component: NetworkingComponent::PublicIpv4,
        hours: hours("1")?,
        shared_address: None,
    }];
    let input = deployed(
        CheckId::UnassociatedElasticIp,
        stable_resource_subject_id(&resource),
        hygiene(CheckId::UnassociatedElasticIp),
        &resource,
        &resources,
        &specs,
        fixtures.instant(),
    );
    let observed_at = u64::try_from(INTERVAL.end_ms)?;
    let finding = network_finding(
        &resource,
        CheckId::UnassociatedElasticIp,
        observed_at,
        50_000_000,
    )?;
    let findings = [&finding];
    let keys = [&resource];
    let view = report_view(&findings, &keys, b"eip-protection-fixture", observed_at)?;
    let safe = share_view(
        &view,
        &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
    )?;
    let valid_report = assess_report_batch(&index, &[input], &view, &safe)?;
    ensure(
        valid_report
            .savings_csv()
            .contains(",0.005,USD,hourly,known\r\n"),
        "valid EIP first publishes its priced result",
    )?;
    ensure(
        valid_report
            .decisions()
            .first()
            .is_some_and(Decision::cleanup_guidance_allowed),
        "valid EIP cleanup guidance is available for review",
    )?;
    let active = DeployedNetwork {
        evidence: Evidence {
            active_counterexample: Some(true),
            ..input.evidence
        },
        ..input
    };
    let rejected = assess_report_batch(&index, &[active], &view, &safe)?;
    ensure(
        rejected.decisions().is_empty(),
        "active EIP is omitted rather than retaining a stale decision",
    )?;
    ensure(
        rejected.savings_csv() == HEADER_ONLY_SAVINGS_CSV,
        "active EIP immediately clears savings",
    )?;
    for protection in [Protection::Protected, Protection::RetentionBlocked] {
        let protected = DeployedNetwork {
            evidence: Evidence {
                protection: Some(protection),
                ..input.evidence
            },
            ..input
        };
        let report = assess_report_batch(&index, &[protected], &view, &safe)?;
        ensure_eq(
            report.decisions().len(),
            1,
            "EIP protection remains the current result",
        )?;
        ensure(
            report.savings_csv() == HEADER_ONLY_SAVINGS_CSV,
            "protected EIP emits no cleanup savings",
        )?;
        let decision = report
            .decisions()
            .first()
            .ok_or("protected EIP decision is absent")?;
        ensure(
            matches!(decision, Decision::Protected { evidence } if evidence.protection == protection),
            "protection reason remains explicit",
        )?;
        ensure(
            !decision.cleanup_guidance_allowed(),
            "protected EIP blocks cleanup guidance",
        )?;
    }
    let active = DeployedNetwork {
        evidence: Evidence {
            active_counterexample: Some(true),
            ..input.evidence
        },
        ..input
    };
    let rejected = assess_report_batch(&index, &[active], &view, &safe)?;
    ensure(
        rejected.decisions().is_empty(),
        "active EIP after success publishes no stale result",
    )?;
    ensure(
        rejected.savings_csv() == HEADER_ONLY_SAVINGS_CSV,
        "active EIP after success publishes no savings",
    )?;
    ensure(
        matches!(
            assess_report_batch(&index, &[input, active], &view, &safe),
            Err(NetworkReportError::Assessment(
                NetworkConsumerError::ConflictingEvidence { .. }
            ))
        ),
        "active EIP conflicting with a valid report row blocks publication",
    )?;
    Ok(())
}

#[test]
fn nat_adverse_and_protected_results_do_not_publish_cleanup_savings() -> FixtureResult<()> {
    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let specs = all_specs();
    let resource = fixtures.resource("AWS::EC2::NatGateway")?;
    let resources = [NetworkingResource {
        component: NetworkingComponent::NatGateway,
        hours: hours("1")?,
        shared_address: None,
    }];
    let input = deployed(
        CheckId::NatWithoutRouteReferences,
        stable_resource_subject_id(&resource),
        hygiene(CheckId::NatWithoutRouteReferences),
        &resource,
        &resources,
        &specs,
        fixtures.instant(),
    );
    let observed_at = u64::try_from(INTERVAL.end_ms)?;
    let finding = network_finding(
        &resource,
        CheckId::NatWithoutRouteReferences,
        observed_at,
        450_000_000,
    )?;
    let findings = [&finding];
    let keys = [&resource];
    let view = report_view(&findings, &keys, b"nat-protection-fixture", observed_at)?;
    let safe = share_view(
        &view,
        &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
    )?;
    let valid_report = assess_report_batch(&index, &[input], &view, &safe)?;
    ensure(
        valid_report
            .savings_csv()
            .contains(",0.045,USD,hourly,known\r\n"),
        "valid NAT first publishes its priced result",
    )?;
    ensure(
        valid_report
            .decisions()
            .first()
            .is_some_and(Decision::cleanup_guidance_allowed),
        "valid NAT cleanup guidance is available for review",
    )?;
    let active = DeployedNetwork {
        evidence: Evidence {
            active_counterexample: Some(true),
            route_references: Some(0),
            ..input.evidence
        },
        ..input
    };
    let rejected = assess_report_batch(&index, &[active], &view, &safe)?;
    ensure(
        rejected.decisions().is_empty(),
        "active NAT is omitted rather than retaining a stale decision",
    )?;
    ensure(
        rejected.savings_csv() == HEADER_ONLY_SAVINGS_CSV,
        "active NAT immediately clears savings",
    )?;
    for protection in [Protection::Protected, Protection::RetentionBlocked] {
        let protected = DeployedNetwork {
            evidence: Evidence {
                protection: Some(protection),
                ..input.evidence
            },
            ..input
        };
        let report = assess_report_batch(&index, &[protected], &view, &safe)?;
        ensure_eq(
            report.decisions().len(),
            1,
            "NAT protection remains the current result",
        )?;
        ensure(
            report.savings_csv() == HEADER_ONLY_SAVINGS_CSV,
            "protected NAT emits no cleanup savings",
        )?;
        let decision = report
            .decisions()
            .first()
            .ok_or("protected NAT decision is absent")?;
        ensure(
            matches!(decision, Decision::Protected { evidence } if evidence.protection == protection),
            "protection reason remains explicit",
        )?;
        ensure(
            !decision.cleanup_guidance_allowed(),
            "protected NAT blocks cleanup guidance",
        )?;
    }
    let active = DeployedNetwork {
        evidence: Evidence {
            active_counterexample: Some(true),
            route_references: Some(0),
            ..input.evidence
        },
        ..input
    };
    let rejected = assess_report_batch(&index, &[active], &view, &safe)?;
    ensure(
        rejected.decisions().is_empty(),
        "active NAT after success publishes no stale result",
    )?;
    ensure(
        rejected.savings_csv() == HEADER_ONLY_SAVINGS_CSV,
        "active NAT after success publishes no savings",
    )?;
    ensure(
        matches!(
            assess_report_batch(&index, &[input, active], &view, &safe),
            Err(NetworkReportError::Assessment(
                NetworkConsumerError::ConflictingEvidence { .. }
            ))
        ),
        "active NAT conflicting with a valid report row blocks publication",
    )?;
    Ok(())
}

#[test]
fn batch_keeps_the_two_ids_independent_without_double_counting() -> FixtureResult<()> {
    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let specs = all_specs();
    let eip_resource = fixtures.resource("AWS::EC2::EIP")?;
    let eip_resources = [NetworkingResource {
        component: NetworkingComponent::PublicIpv4,
        hours: hours("1")?,
        shared_address: None,
    }];
    let eip_subject = stable_resource_subject_id(&eip_resource);
    let eip = deployed(
        CheckId::UnassociatedElasticIp,
        eip_subject,
        hygiene(CheckId::UnassociatedElasticIp),
        &eip_resource,
        &eip_resources,
        &specs,
        fixtures.instant(),
    );
    let nat_resource = fixtures.resource("AWS::EC2::NatGateway")?;
    let nat_resources = [NetworkingResource {
        component: NetworkingComponent::NatGateway,
        hours: hours("1")?,
        shared_address: None,
    }];
    let nat = deployed(
        CheckId::NatWithoutRouteReferences,
        stable_resource_subject_id(&nat_resource),
        hygiene(CheckId::NatWithoutRouteReferences),
        &nat_resource,
        &nat_resources,
        &specs,
        fixtures.instant(),
    );
    let decisions = assess_batch(&index, &[eip, nat, eip, nat])?;
    ensure_eq(decisions.len(), 2, "one item per subject and ID")?;
    let (eip_decision, remaining) = decisions
        .as_slice()
        .split_first()
        .ok_or("EIP and NAT decisions were expected")?;
    let nat_decision = remaining.first().ok_or("NAT decision was expected")?;
    ensure_eq(
        eip_decision.check(),
        Some(CheckId::UnassociatedElasticIp),
        "EIP remains a separate ID",
    )?;
    ensure_eq(
        nat_decision.check(),
        Some(CheckId::NatWithoutRouteReferences),
        "NAT remains a separate ID",
    )?;
    let observed_at = u64::try_from(INTERVAL.end_ms)?;
    let eip_finding = network_finding(
        &eip_resource,
        CheckId::UnassociatedElasticIp,
        observed_at,
        50_000_000,
    )?;
    let nat_finding = network_finding(
        &nat_resource,
        CheckId::NatWithoutRouteReferences,
        observed_at,
        450_000_000,
    )?;
    let findings = [&eip_finding, &nat_finding];
    let keys = [&eip_resource, &nat_resource];
    let view = report_view(&findings, &keys, b"network-fixture", observed_at)?;
    let safe = share_view(
        &view,
        &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
    )?;
    let report = assess_report_batch(&index, &[eip, nat], &view, &safe)?;
    ensure_eq(report.decisions().len(), 2, "report caller keeps both IDs")?;
    let eip_subject = stable_resource_subject_id(&eip_resource);
    let nat_subject = stable_resource_subject_id(&nat_resource);
    ensure(
        report.decisions().iter().any(|decision| {
            decision.check() == Some(CheckId::UnassociatedElasticIp)
                && subject_of(decision) == Some(eip_subject)
                && decision.savings() == Some(50_000_000)
        }),
        "report caller binds the EIP finding and component to its ID",
    )?;
    ensure(
        report.decisions().iter().any(|decision| {
            decision.check() == Some(CheckId::NatWithoutRouteReferences)
                && subject_of(decision) == Some(nat_subject)
                && decision.savings() == Some(450_000_000)
        }),
        "report caller binds the NAT finding and component to its ID",
    )?;
    ensure(
        report.savings_csv().contains(",0.005,USD,hourly,known\r\n")
            && report.savings_csv().contains(",0.045,USD,hourly,known\r\n"),
        "public report caller publishes only the two priced fixture components",
    )?;
    let adverse_nat = DeployedNetwork {
        evidence: Evidence {
            active_counterexample: Some(true),
            route_references: Some(0),
            ..nat.evidence
        },
        ..nat
    };
    let rejected_report = assess_report_batch(&index, &[eip, adverse_nat], &view, &safe)?;
    ensure_eq(
        rejected_report.decisions().len(),
        1,
        "report retains only the unaffected EIP decision",
    )?;
    let remaining_decisions = rejected_report.decisions();
    let only_decision = remaining_decisions
        .first()
        .ok_or("the unaffected EIP decision is absent")?;
    ensure_eq(
        only_decision.check(),
        Some(CheckId::UnassociatedElasticIp),
        "the only report decision belongs to the EIP ID",
    )?;
    ensure(
        remaining_decisions.iter().any(|decision| {
            decision.check() == Some(CheckId::UnassociatedElasticIp)
                && subject_of(decision) == Some(eip_subject)
                && decision.savings() == Some(50_000_000)
        }),
        "active NAT does not displace the independent EIP result",
    )?;
    ensure(
        rejected_report
            .savings_csv()
            .contains(",0.005,USD,hourly,known\r\n")
            && !rejected_report
                .savings_csv()
                .contains(",0.045,USD,hourly,known\r\n"),
        "adverse NAT emits no priced row and does not retain prior savings",
    )?;
    Ok(())
}

#[test]
fn valid_then_removed_then_recovered_never_leaves_a_stale_result() -> FixtureResult<()> {
    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let resource = fixtures.resource("AWS::EC2::EIP")?;
    let resources = [NetworkingResource {
        component: NetworkingComponent::PublicIpv4,
        hours: hours("1")?,
        shared_address: None,
    }];
    let specs = all_specs();
    let valid = deployed(
        CheckId::UnassociatedElasticIp,
        SUBJECT,
        hygiene(CheckId::UnassociatedElasticIp),
        &resource,
        &resources,
        &specs,
        fixtures.instant(),
    );
    ensure(
        matches!(assess_deployed(&index, valid)?, Decision::Priced { .. }),
        "initial valid case",
    )?;
    let forged = DeployedNetwork {
        networking: NetworkingEvidence {
            at: PriceInstant::parse("2025-06-02T00:00:00Z")?,
            ..valid.networking
        },
        ..valid
    };
    let forged_decision = assess_deployed(&index, forged)?;
    ensure_eq(forged_decision.savings(), None, "forged instant savings")?;
    ensure_eq(
        forged_decision,
        Decision::Unknown {
            check: CheckId::UnassociatedElasticIp,
            reason: UnknownReason::PriceInstantMismatch,
        },
        "forged price instant after valid success",
    )?;
    let mismatched_interval = DeployedNetwork {
        evidence: Evidence {
            interval: Some(Interval {
                start_ms: 0,
                end_ms: 86_400_000,
            }),
            observed_at_ms: Some(86_400_000),
            ..valid.evidence
        },
        ..valid
    };
    ensure_eq(
        assess_deployed(&index, mismatched_interval)?,
        Decision::Unknown {
            check: CheckId::UnassociatedElasticIp,
            reason: UnknownReason::PriceInstantMismatch,
        },
        "1970 evidence interval with a 2025 price instant",
    )?;
    ensure(
        matches!(assess_deployed(&index, valid)?, Decision::Priced { .. }),
        "valid recovery after forged instant",
    )?;
    let removed = DeployedNetwork {
        evidence: Evidence {
            interval: None,
            ..valid.evidence
        },
        ..valid
    };
    let rejected = assess_deployed(&index, removed)?;
    ensure_eq(rejected.savings(), None, "removed evidence savings")?;
    ensure_eq(
        rejected,
        Decision::Unknown {
            check: CheckId::UnassociatedElasticIp,
            reason: UnknownReason::MissingInterval,
        },
        "evidence removed immediately after success",
    )?;
    let active = DeployedNetwork {
        evidence: Evidence {
            active_counterexample: Some(true),
            ..valid.evidence
        },
        ..valid
    };
    let active_decision = assess_deployed(&index, active)?;
    ensure_eq(active_decision.savings(), None, "active case savings")?;
    ensure_eq(
        active_decision,
        Decision::NoMatch,
        "active case after success",
    )?;
    let missing_scope = DeployedNetwork {
        evidence: Evidence {
            dependency_scope: None,
            ..valid.evidence
        },
        ..valid
    };
    ensure_eq(
        assess_deployed(&index, missing_scope)?,
        Decision::Unknown {
            check: CheckId::UnassociatedElasticIp,
            reason: UnknownReason::MissingDependencyScope,
        },
        "dependency scope removed after success",
    )?;
    ensure(
        matches!(assess_deployed(&index, valid)?, Decision::Priced { .. }),
        "recovery case",
    )?;

    for protection in [Protection::Protected, Protection::RetentionBlocked] {
        let protected = DeployedNetwork {
            evidence: Evidence {
                protection: Some(protection),
                ..valid.evidence
            },
            ..valid
        };
        let decision = assess_deployed(&index, protected)?;
        ensure(
            matches!(decision, Decision::Protected { .. }),
            "protection blocks match guidance",
        )?;
        ensure_eq(decision.savings(), None, "protected savings")?;
        ensure(
            !decision.cleanup_guidance_allowed(),
            "protected cleanup guidance",
        )?;
    }
    Ok(())
}

#[test]
fn lookback_interval_overflow_fails_closed() -> FixtureResult<()> {
    ensure(
        !interval_within_lookback(i64::MIN, i64::MAX, i64::MAX, 86_400_000),
        "overflowing interval fails closed",
    )?;
    Ok(())
}

#[test]
fn deployed_active_counterexample_never_prices_eip_or_nat() -> FixtureResult<()> {
    // Bounded property inputs keep p06's real integer arithmetic far from its limits.
    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let specs = all_specs();
    let eip_resource = fixtures.resource("AWS::EC2::EIP")?;
    let nat_resource = fixtures.resource("AWS::EC2::NatGateway")?;
    let mut runner = TestRunner::new(ProptestConfig {
        cases: 24,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1B0_0001),
        ..ProptestConfig::default()
    });
    runner
        .run(&(any::<bool>(), 1_u8..=4_u8), |(active, usage_hours)| {
            let billed_hours = i128::from(usage_hours)
                .checked_mul(HOUR_SCALE)
                .ok_or_else(|| TestCaseError::fail("generated billed hours overflow"))?;
            let hours_value = hours(&format!("{usage_hours}.0"))
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let eip_resources = [NetworkingResource {
                component: NetworkingComponent::PublicIpv4,
                hours: hours_value,
                shared_address: None,
            }];
            let nat_resources = [NetworkingResource {
                component: NetworkingComponent::NatGateway,
                hours: hours_value,
                shared_address: None,
            }];

            for (check, resource, resources, unit_rate) in [
                (
                    CheckId::UnassociatedElasticIp,
                    &eip_resource,
                    &eip_resources,
                    50_000_000_i128,
                ),
                (
                    CheckId::NatWithoutRouteReferences,
                    &nat_resource,
                    &nat_resources,
                    450_000_000_i128,
                ),
            ] {
                let mut evidence = hygiene(check);
                evidence.quantity = Some(billed_hours);
                evidence.active_counterexample = Some(active);
                let input = deployed(
                    check,
                    stable_resource_subject_id(resource),
                    evidence,
                    resource,
                    resources,
                    &specs,
                    fixtures.instant(),
                );
                let decision = assess_deployed(&index, input)
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                if active {
                    prop_assert_eq!(decision, Decision::NoMatch);
                    prop_assert_eq!(decision.savings(), None);
                    prop_assert!(!decision.cleanup_guidance_allowed());
                } else {
                    let expected =
                        unit_rate
                            .checked_mul(i128::from(usage_hours))
                            .ok_or_else(|| {
                                TestCaseError::fail("generated expected savings overflow")
                            })?;
                    prop_assert_eq!(decision.check(), Some(check));
                    prop_assert_eq!(decision.savings(), Some(expected));
                    prop_assert!(decision.cleanup_guidance_allowed());
                }
            }
            Ok(())
        })
        .map_err(|error| format!("generated deployed network case failed: {error}"))?;
    Ok(())
}

#[test]
fn price_binding_mismatch_is_unknown_not_a_negative_or_zero() -> FixtureResult<()> {
    let check = CheckId::UnassociatedElasticIp;
    let evidence = hygiene(check);
    let wrong_subject = PriceEvidence::Priced(PriceObservation {
        subject: Some(SUBJECT.checked_add(1).ok_or("subject fixture overflow")?),
        ..match priced(check, policy_for(check).threshold) {
            PriceEvidence::Priced(observation) => observation,
            PriceEvidence::Unpriced(_) | PriceEvidence::Missing => {
                return Err("fixture must be priced".into());
            }
        }
    });
    let decision = classify(check, evidence, wrong_subject);
    ensure_eq(decision.savings(), None, "mismatched price savings")?;
    ensure_eq(
        decision,
        Decision::Unknown {
            check,
            reason: UnknownReason::PriceEvidenceMismatch,
        },
        "price subject binding",
    )?;
    Ok(())
}
