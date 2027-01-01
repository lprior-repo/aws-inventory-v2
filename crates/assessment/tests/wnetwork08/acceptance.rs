#[path = "../networking_cost/support.rs"]
mod existing;
#[path = "support.rs"]
mod fixture;

use proptest::prelude::*;
use proptest::test_runner::{Config as ProptestConfig, TestRunner};
use std::collections::BTreeMap;

use existing::{ComponentCharge, NetworkingComponent, NetworkingCostError, NetworkingResource};
use existing::{
    Currency, FixtureResult, Fixtures, Kind, Money, PriceIndex, PriceInstant, ResourceId,
    ResourceKey, VariableTraffic, ensure, ensure_eq, resolve_networking_price,
};
use fixture::{ABOVE_THRESHOLD, NatInput};
use inventory_assessment::ops::networking_cost::NetworkingEvidence;
use inventory_assessment::waste::wnetwork08 as waste;
use waste::{
    Assessment, DependencyScope, EvidenceSource, Finding, NetworkingObservation, NotAssessedReason,
    ObservationInterval, POLICY, POLICY_SPECIFICATION, PolicyId, Remediation, ResourceKind,
    SubjectEvidence, Unit, UnpricedReason, assess, assess_networking, assess_report,
};

struct RealFixture {
    fixtures: Fixtures,
    index: PriceIndex,
    resource: ResourceKey,
    resolver: NatInput,
}

impl RealFixture {
    fn new() -> FixtureResult<Self> {
        let fixtures = Fixtures::new()?;
        let index = fixtures.index()?;
        let resource = fixtures.resource("AWS::EC2::NatGateway")?;
        let resolver = NatInput::new()?;
        Ok(Self {
            fixtures,
            index,
            resource,
            resolver,
        })
    }

    fn input_for<'a>(
        &'a self,
        resource: &'a ResourceKey,
        bytes: Option<i128>,
    ) -> FixtureResult<NetworkingEvidence<'a>> {
        self.resolver.evidence(resource, &self.fixtures, bytes)
    }

    fn input(&self, bytes: Option<i128>) -> FixtureResult<NetworkingEvidence<'_>> {
        self.input_for(&self.resource, bytes)
    }

    fn bound(&self, evidence: SubjectEvidence) -> NetworkingObservation<'_> {
        NetworkingObservation {
            evidence,
            resource: &self.resource,
            at: self.fixtures.instant(),
        }
    }
}

fn assess_policy(fixture: &RealFixture, evidence: SubjectEvidence) -> Assessment {
    assess_networking(fixture.bound(evidence), &fixture.index, None)
}

type RequiredFieldRemoval = (NotAssessedReason, fn(&mut SubjectEvidence));
fn observation(subject: u64, bytes: Option<i128>) -> SubjectEvidence {
    SubjectEvidence {
        subject,
        kind: Some(ResourceKind::NatGateway),
        interval: Some(ObservationInterval {
            start_unix_ms: 1_748_735_940_000,
            end_unix_ms: 1_748_736_000_000,
        }),
        source: Some(EvidenceSource::AwsVpcFlowLogs),
        scope: Some(DependencyScope::CrossZoneNat),
        cross_zone_nat_bytes: bytes,
        assessment_at_unix_ms: 1_748_736_000_000,
        active_counterexample: false,
        cleanup_protected: false,
    }
}

#[test]
fn policy_specification_is_stable_and_complete() -> FixtureResult<()> {
    ensure_eq(
        POLICY_SPECIFICATION.id,
        "unnecessary_cross_zone_nat_bytes",
        "stable ID",
    )?;
    ensure_eq(
        POLICY_SPECIFICATION.eligible_kind,
        "AWS::EC2::NatGateway",
        "eligible kind",
    )?;
    ensure_eq(
        POLICY_SPECIFICATION.aws_source,
        "AWS::VPC::FlowLogs",
        "AWS source",
    )?;
    ensure_eq(POLICY_SPECIFICATION.units, "bytes", "units")?;
    ensure_eq(
        POLICY_SPECIFICATION.threshold_bytes,
        POLICY.threshold_bytes,
        "threshold",
    )?;
    ensure_eq(
        POLICY_SPECIFICATION.lookback_ms,
        POLICY.lookback_ms,
        "lookback",
    )?;
    ensure(!POLICY_SPECIFICATION.evidenced_signal.is_empty(), "signal")?;
    ensure(!POLICY_SPECIFICATION.exclusions.is_empty(), "exclusions")?;
    ensure(!POLICY_SPECIFICATION.remediation.is_empty(), "remediation")?;
    Ok(())
}

#[test]
fn deployed_example_isolates_id_evidence_and_unpriced_status() -> FixtureResult<()> {
    let fixture = RealFixture::new()?;
    let evidence = observation(7, Some(ABOVE_THRESHOLD));
    let result = assess_policy(&fixture, evidence);
    let Assessment::Unpriced { finding, reason } = result else {
        return Err(
            "deployed example must be explicitly unpriced without an authentic byte rate".into(),
        );
    };
    ensure_eq(
        reason,
        UnpricedReason::PriceUnavailable,
        "missing authentic NAT byte rate",
    )?;
    ensure_eq(
        finding.id,
        PolicyId::UnnecessaryCrossZoneNatBytes,
        "only this ID",
    )?;
    ensure_eq(
        finding.id.as_str(),
        "unnecessary_cross_zone_nat_bytes",
        "public ID",
    )?;
    ensure_eq(finding.subject, 7, "subject")?;
    ensure_eq(
        finding.interval,
        evidence.interval.ok_or("interval required")?,
        "interval",
    )?;
    ensure_eq(finding.source, EvidenceSource::AwsVpcFlowLogs, "source")?;
    ensure_eq(finding.scope, DependencyScope::CrossZoneNat, "scope")?;
    ensure_eq(finding.unit, Unit::Bytes, "unit")?;
    ensure_eq(finding.bytes, ABOVE_THRESHOLD, "quantity")?;
    ensure_eq(
        finding.remediation,
        Some(Remediation::ReviewCrossZoneRouting),
        "remediation",
    )?;
    Ok(())
}

#[test]
fn shared_price_fixtures_preserve_variable_and_owned_address_evidence() -> FixtureResult<()> {
    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let specs = existing::all_specs();
    let load_balancer = fixtures.resource("AWS::ElasticLoadBalancingV2::LoadBalancer")?;
    let resources = [NetworkingResource {
        component: NetworkingComponent::LoadBalancer,
        hours: existing::hours("1")?,
        shared_address: None,
    }];
    let bytes = existing::bytes_spec(&existing::LB_BYTES_DIMS);
    let priced = resolve_networking_price(
        &index,
        existing::evidence(
            &load_balancer,
            &resources,
            &specs,
            Some(bytes),
            Some(existing::HOUR_SCALE),
            fixtures.instant(),
        ),
    )?;
    ensure(
        priced.is_complete(),
        "known load-balancer bytes complete the quote",
    )?;
    let ComponentCharge::Priced(load_balancer_charge) =
        existing::charge_for(&priced, NetworkingComponent::LoadBalancer)?
    else {
        return Err("load-balancer fixed charge must be priced".into());
    };
    ensure_eq(
        load_balancer_charge.amount(),
        Money::new(250_000_000, Currency::USD),
        "fixture load-balancer fixed quote",
    )?;
    let VariableTraffic::Bytes {
        priced: byte_charge,
        ..
    } = priced.variable()
    else {
        return Err("known fixture bytes must carry an authenticated quote".into());
    };
    ensure_eq(
        byte_charge.amount(),
        Money::new(90_000_000, Currency::USD),
        "fixture load-balancer byte quote",
    )?;

    let nat = fixtures.resource("AWS::EC2::NatGateway")?;
    let nat_and_address = [
        NetworkingResource {
            component: NetworkingComponent::NatGateway,
            hours: existing::hours("1")?,
            shared_address: None,
        },
        NetworkingResource {
            component: NetworkingComponent::PublicIpv4,
            hours: existing::hours("1")?,
            shared_address: Some("eipalloc-nat"),
        },
    ];
    let owned = resolve_networking_price(
        &index,
        existing::evidence_with_owned(
            &nat,
            &nat_and_address,
            &specs,
            &["eipalloc-nat"],
            fixtures.instant(),
        ),
    )?;
    ensure(
        owned.is_fixed_complete(),
        "owned NAT address has a complete fixed quote",
    )?;
    let ComponentCharge::Priced(address_charge) =
        existing::charge_for(&owned, NetworkingComponent::PublicIpv4)?
    else {
        return Err("owned public address charge must be priced".into());
    };
    ensure_eq(
        address_charge.amount(),
        Money::new(50_000_000, Currency::USD),
        "owned NAT address fixed quote",
    )?;
    existing::ensure_err(
        resolve_networking_price(
            &index,
            existing::evidence(
                &load_balancer,
                &resources,
                &specs,
                Some(bytes),
                Some(-1),
                fixtures.instant(),
            ),
        )
        .err(),
        NetworkingCostError::NegativeBytes,
        "fixture resolver rejects negative variable bytes",
    )?;
    Ok(())
}

#[test]
fn real_p06_consumer_preserves_evidenced_unpriced_result() -> FixtureResult<()> {
    let fixture = RealFixture::new()?;
    let input = fixture.input(None)?;
    let resolved_price = resolve_networking_price(&fixture.index, input)?;
    let fixed_total: Money = resolved_price.fixed_total();
    ensure_eq(
        fixed_total.currency(),
        Currency::USD,
        "fixed NAT quote is in the resolver currency",
    )?;
    ensure(
        matches!(resolved_price.variable(), VariableTraffic::Unknown),
        "fixture does not invent an unsupported NAT byte rate",
    )?;
    let evidence = observation(11, Some(ABOVE_THRESHOLD));
    let result = assess_networking(fixture.bound(evidence), &fixture.index, Some(input));
    ensure(
        matches!(
            result,
            Assessment::Unpriced {
                reason: UnpricedReason::PriceUnavailable,
                ..
            }
        ),
        "real consumer must report missing NAT byte pricing",
    )?;
    ensure_eq(
        result.priced_amount(),
        None,
        "no unsupported unit conversion",
    )?;
    let finding = result.finding().ok_or("evidenced finding required")?;
    ensure_eq(
        finding.id,
        PolicyId::UnnecessaryCrossZoneNatBytes,
        "consumer stable ID",
    )?;
    ensure_eq(finding.subject, 11, "consumer subject")?;
    ensure_eq(finding.bytes, ABOVE_THRESHOLD, "consumer bytes")?;
    let report = assess_report(&[fixture.bound(evidence)], &fixture.index, &BTreeMap::new());
    ensure_eq(
        report.published_amounts(),
        BTreeMap::new(),
        "unknown NAT price is not published",
    )?;
    Ok(())
}

#[test]
fn missing_kind_precedes_interval_mismatch_on_single_and_report_paths() -> FixtureResult<()> {
    let fixture = RealFixture::new()?;
    let mut evidence = observation(17, Some(ABOVE_THRESHOLD));
    evidence.kind = None;
    evidence.assessment_at_unix_ms += 1;
    let bound = fixture.bound(evidence);
    let expected = Assessment::NotAssessed {
        subject: 17,
        reason: NotAssessedReason::MissingEligibleKind,
    };
    ensure_eq(
        assess_networking(bound, &fixture.index, None),
        expected,
        "single path validates kind before interval",
    )?;
    let report = assess_report(&[bound], &fixture.index, &BTreeMap::new());
    ensure_eq(
        report.items().first().map(|item| item.assessment()),
        Some(expected),
        "report path agrees with the single path",
    )?;
    Ok(())
}

#[test]
fn resource_and_subject_kinds_must_match_before_pricing() -> FixtureResult<()> {
    let fixture = RealFixture::new()?;
    let nat_input = fixture.input(Some(ABOVE_THRESHOLD))?;
    let valid_observation = fixture.bound(observation(12, Some(ABOVE_THRESHOLD)));
    let valid = assess_networking(valid_observation, &fixture.index, None);
    ensure(
        matches!(valid, Assessment::Unpriced { .. }),
        "NAT before mismatch is accepted",
    )?;

    let mut mismatched_evidence = observation(13, Some(ABOVE_THRESHOLD));
    mismatched_evidence.kind = Some(ResourceKind::Other);
    let result = assess_networking(
        fixture.bound(mismatched_evidence),
        &fixture.index,
        Some(nat_input),
    );
    ensure_eq(result, Assessment::NoMatch, "NAT key with non-NAT evidence")?;
    ensure_eq(
        result.priced_amount(),
        None,
        "kind mismatch cannot publish price",
    )?;

    let non_nat_resource = ResourceKey {
        kind: Kind::parse("AWS::EC2::VPC")?,
        ..fixture.resource.clone()
    };
    let non_nat_input = fixture.input_for(&non_nat_resource, Some(ABOVE_THRESHOLD))?;
    let non_nat_observation = NetworkingObservation {
        evidence: observation(14, Some(ABOVE_THRESHOLD)),
        resource: &non_nat_resource,
        at: fixture.fixtures.instant(),
    };
    let missing_kind_for_non_nat = NetworkingObservation {
        evidence: SubjectEvidence {
            subject: 16,
            kind: None,
            ..observation(16, Some(ABOVE_THRESHOLD))
        },
        resource: &non_nat_resource,
        at: fixture.fixtures.instant(),
    };
    ensure_eq(
        assess_networking(missing_kind_for_non_nat, &fixture.index, None),
        Assessment::NoMatch,
        "missing policy kind cannot produce a NAT finding for non-NAT inventory",
    )?;
    let next_result = assess_networking(non_nat_observation, &fixture.index, Some(non_nat_input));
    ensure_eq(
        next_result,
        Assessment::NoMatch,
        "non-NAT resource cannot produce a NAT finding",
    )?;
    ensure_eq(
        next_result.priced_amount(),
        None,
        "non-NAT resource has no savings",
    )?;
    let after_mismatch = assess_networking(
        NetworkingObservation {
            evidence: observation(15, Some(ABOVE_THRESHOLD)),
            resource: &fixture.resource,
            at: fixture.fixtures.instant(),
        },
        &fixture.index,
        Some(fixture.input(Some(ABOVE_THRESHOLD))?),
    );
    ensure(
        matches!(after_mismatch, Assessment::Unpriced { .. }),
        "later valid NAT result is independent",
    )?;

    let mismatched_batch = assess(
        &[non_nat_observation],
        &fixture.index,
        &BTreeMap::from([(
            non_nat_resource.clone(),
            fixture.input_for(&non_nat_resource, Some(ABOVE_THRESHOLD))?,
        )]),
    );
    ensure_eq(
        mismatched_batch.get(&14),
        Some(&Assessment::NoMatch),
        "batch respects resource kind",
    )?;
    let mismatched_report = assess_report(
        &[non_nat_observation],
        &fixture.index,
        &BTreeMap::from([(
            non_nat_resource.clone(),
            fixture.input_for(&non_nat_resource, Some(ABOVE_THRESHOLD))?,
        )]),
    );
    ensure_eq(
        mismatched_report.published_amounts(),
        BTreeMap::new(),
        "non-NAT batch has no savings",
    )?;

    let report = assess_report(
        &[non_nat_observation],
        &fixture.index,
        &BTreeMap::from([(
            non_nat_resource.clone(),
            fixture.input_for(&non_nat_resource, Some(ABOVE_THRESHOLD))?,
        )]),
    );
    ensure_eq(
        report.items().first().map(|item| item.assessment()),
        Some(Assessment::NoMatch),
        "public report rejects non-NAT inventory identity",
    )?;
    ensure_eq(
        report.published_amounts(),
        BTreeMap::new(),
        "report cannot publish a non-NAT result",
    )?;
    Ok(())
}

#[test]
fn evidence_removal_counterexample_and_recovery_leave_no_stale_publication() -> FixtureResult<()> {
    let fixture = RealFixture::new()?;
    let input = fixture.input(Some(ABOVE_THRESHOLD))?;
    let missing_input = fixture.input(None)?;

    let valid = assess_networking(
        fixture.bound(observation(21, Some(ABOVE_THRESHOLD))),
        &fixture.index,
        Some(input),
    );
    ensure(
        matches!(
            valid,
            Assessment::Unpriced {
                reason: UnpricedReason::PriceUnavailable,
                ..
            }
        ),
        "initial evidence remains explicitly unpriced",
    )?;

    let removed = observation(21, None);
    let unknown = assess_networking(fixture.bound(removed), &fixture.index, Some(missing_input));
    ensure(
        matches!(
            unknown,
            Assessment::NotAssessed {
                reason: NotAssessedReason::MissingBytes,
                ..
            }
        ),
        "removed evidence",
    )?;

    let mut partial_active = removed;
    partial_active.active_counterexample = true;
    let partial = assess_networking(
        fixture.bound(partial_active),
        &fixture.index,
        Some(missing_input),
    );
    ensure(
        matches!(
            partial,
            Assessment::NotAssessed {
                reason: NotAssessedReason::MissingBytes,
                ..
            }
        ),
        "required evidence precedes counterexample",
    )?;

    let mut missing_source = observation(21, Some(ABOVE_THRESHOLD));
    missing_source.source = None;
    missing_source.active_counterexample = true;
    let missing_source_result =
        assess_networking(fixture.bound(missing_source), &fixture.index, Some(input));
    ensure_eq(
        missing_source_result,
        Assessment::NotAssessed {
            subject: 21,
            reason: NotAssessedReason::MissingSource,
        },
        "missing source precedes active at the real caller",
    )?;

    let mut active = observation(21, Some(ABOVE_THRESHOLD));
    active.active_counterexample = true;
    let rejected = assess_networking(fixture.bound(active), &fixture.index, Some(input));
    ensure(
        matches!(rejected, Assessment::NoMatch),
        "active counterexample",
    )?;

    let mut active_source = observation(21, Some(ABOVE_THRESHOLD));
    active_source.source = Some(EvidenceSource::Other);
    active_source.active_counterexample = true;
    ensure_eq(
        assess_networking(fixture.bound(active_source), &fixture.index, Some(input)),
        Assessment::NoMatch,
        "active precedes source mismatch at the real caller",
    )?;
    let mut active_scope = observation(21, Some(ABOVE_THRESHOLD));
    active_scope.scope = Some(DependencyScope::Other);
    active_scope.active_counterexample = true;
    ensure_eq(
        assess_networking(fixture.bound(active_scope), &fixture.index, Some(input)),
        Assessment::NoMatch,
        "active precedes scope mismatch at the real caller",
    )?;

    let recovered = assess_networking(
        fixture.bound(observation(21, Some(ABOVE_THRESHOLD))),
        &fixture.index,
        Some(input),
    );
    ensure(
        matches!(
            recovered,
            Assessment::Unpriced {
                reason: UnpricedReason::PriceUnavailable,
                ..
            }
        ),
        "recovery restores evidence, not an unsupported quote",
    )?;
    Ok(())
}

#[test]
fn exact_lookback_boundary_is_valid_at_the_real_consumer() -> FixtureResult<()> {
    let fixture = RealFixture::new()?;
    let assessment_at = observation(50, Some(ABOVE_THRESHOLD)).assessment_at_unix_ms;
    let lookback_start = assessment_at - POLICY.lookback_ms;
    let valid = SubjectEvidence {
        interval: Some(ObservationInterval {
            start_unix_ms: lookback_start,
            end_unix_ms: assessment_at,
        }),
        ..observation(50, Some(ABOVE_THRESHOLD))
    };
    ensure_eq(
        assess_networking(fixture.bound(valid), &fixture.index, None),
        Assessment::Unpriced {
            finding: Finding {
                id: PolicyId::UnnecessaryCrossZoneNatBytes,
                subject: 50,
                interval: ObservationInterval {
                    start_unix_ms: lookback_start,
                    end_unix_ms: assessment_at,
                },
                source: EvidenceSource::AwsVpcFlowLogs,
                scope: DependencyScope::CrossZoneNat,
                unit: Unit::Bytes,
                bytes: ABOVE_THRESHOLD,
                remediation: Some(Remediation::ReviewCrossZoneRouting),
            },
            reason: UnpricedReason::PriceUnavailable,
        },
        "exact lookback boundary remains a valid observed unpriced finding",
    )?;

    let outside_start = lookback_start - 1;
    let outside = SubjectEvidence {
        interval: Some(ObservationInterval {
            start_unix_ms: outside_start,
            end_unix_ms: assessment_at,
        }),
        ..observation(51, Some(ABOVE_THRESHOLD))
    };
    let rejected = assess_networking(fixture.bound(outside), &fixture.index, None);
    ensure_eq(
        rejected,
        Assessment::NotAssessed {
            subject: 51,
            reason: NotAssessedReason::InvalidInterval,
        },
        "one millisecond beyond lookback is unknown",
    )?;
    ensure_eq(
        rejected.priced_amount(),
        None,
        "outside interval has no savings",
    )?;
    Ok(())
}

#[test]
fn stale_and_future_intervals_are_unknown_at_the_real_consumer() -> FixtureResult<()> {
    let fixture = RealFixture::new()?;
    let current_input = fixture.input(Some(ABOVE_THRESHOLD))?;
    let stale = {
        let mut evidence = observation(8, Some(ABOVE_THRESHOLD));
        evidence.interval = Some(ObservationInterval {
            start_unix_ms: 1_000,
            end_unix_ms: 61_000,
        });
        evidence
    };
    let stale_report = assess_report(
        &[fixture.bound(stale)],
        &fixture.index,
        &BTreeMap::from([(fixture.resource.clone(), current_input)]),
    );
    ensure_eq(
        stale_report.assessment_for(8),
        Some(Assessment::NotAssessed {
            subject: 8,
            reason: NotAssessedReason::InvalidInterval,
        }),
        "report consumer rejects stale short interval",
    )?;
    ensure(
        stale_report.published_amounts().is_empty(),
        "stale report has no published amount",
    )?;
    for evidence in [
        stale,
        {
            let mut future = observation(9, Some(ABOVE_THRESHOLD));
            future.interval = Some(ObservationInterval {
                start_unix_ms: 1_748_736_000_001,
                end_unix_ms: 1_748_736_060_001,
            });
            future
        },
        {
            let mut mismatched_as_of = observation(12, Some(ABOVE_THRESHOLD));
            mismatched_as_of.assessment_at_unix_ms = 1_748_822_400_000;
            mismatched_as_of
        },
    ] {
        ensure_eq(
            assess_networking(fixture.bound(evidence), &fixture.index, Some(current_input)),
            Assessment::NotAssessed {
                subject: evidence.subject,
                reason: NotAssessedReason::InvalidInterval,
            },
            "stale or future window cannot produce a finding",
        )?;
    }
    let next_day = PriceInstant::parse("2025-06-02T00:00:00Z")?;
    let mismatched_time =
        fixture
            .resolver
            .evidence(&fixture.resource, &fixture.fixtures, Some(ABOVE_THRESHOLD))?;
    let mut next_day_evidence = observation(10, Some(ABOVE_THRESHOLD));
    next_day_evidence.assessment_at_unix_ms = 1_748_822_400_000;
    next_day_evidence.interval = Some(ObservationInterval {
        start_unix_ms: 1_748_822_340_000,
        end_unix_ms: 1_748_822_400_000,
    });
    let different_instant = NetworkingObservation {
        evidence: next_day_evidence,
        resource: &fixture.resource,
        at: next_day,
    };
    ensure_eq(
        assess_networking(different_instant, &fixture.index, Some(mismatched_time)),
        Assessment::Unpriced {
            finding: Finding {
                id: PolicyId::UnnecessaryCrossZoneNatBytes,
                subject: 10,
                interval: ObservationInterval {
                    start_unix_ms: 1_748_822_340_000,
                    end_unix_ms: 1_748_822_400_000,
                },
                source: EvidenceSource::AwsVpcFlowLogs,
                scope: DependencyScope::CrossZoneNat,
                unit: Unit::Bytes,
                bytes: ABOVE_THRESHOLD,
                remediation: Some(Remediation::ReviewCrossZoneRouting),
            },
            reason: UnpricedReason::PriceUnavailable,
        },
        "a resolver input at another instant cannot provide pricing",
    )?;
    Ok(())
}

#[test]
fn required_field_and_interval_failures_are_unknown() -> FixtureResult<()> {
    let fixture = RealFixture::new()?;
    let cases = [
        (NotAssessedReason::MissingInterval, {
            let mut e = observation(2, Some(ABOVE_THRESHOLD));
            e.interval = None;
            e
        }),
        (NotAssessedReason::MissingSource, {
            let mut e = observation(3, Some(ABOVE_THRESHOLD));
            e.source = None;
            e
        }),
        (NotAssessedReason::MissingDependencyScope, {
            let mut e = observation(4, Some(ABOVE_THRESHOLD));
            e.scope = None;
            e
        }),
        (NotAssessedReason::MissingBytes, observation(5, None)),
        (NotAssessedReason::MissingBytes, {
            let mut e = observation(9, None);
            e.source = Some(EvidenceSource::Other);
            e
        }),
        (NotAssessedReason::InvalidBytes, observation(6, Some(-1))),
        (NotAssessedReason::InvalidInterval, {
            let mut e = observation(7, Some(ABOVE_THRESHOLD));
            e.interval = Some(ObservationInterval {
                start_unix_ms: 2,
                end_unix_ms: 2,
            });
            e
        }),
        (NotAssessedReason::InvalidInterval, {
            let mut e = observation(8, Some(ABOVE_THRESHOLD));
            e.interval = Some(ObservationInterval {
                start_unix_ms: 0,
                end_unix_ms: POLICY.lookback_ms + 1,
            });
            e
        }),
    ];
    let missing_kind = observation(1, Some(ABOVE_THRESHOLD));
    let inner_missing_kind = SubjectEvidence {
        kind: None,
        ..missing_kind
    };
    let missing_kind_resource = NetworkingObservation {
        evidence: inner_missing_kind,
        resource: &fixture.resource,
        at: fixture.fixtures.instant(),
    };
    let missing_kind_result = assess_networking(missing_kind_resource, &fixture.index, None);
    ensure_eq(
        missing_kind_result,
        Assessment::NotAssessed {
            subject: inner_missing_kind.subject,
            reason: NotAssessedReason::MissingEligibleKind,
        },
        "NAT resource with missing evidence kind is unknown",
    )?;
    ensure_eq(
        missing_kind_result.priced_amount(),
        None,
        "missing kind has no savings",
    )?;

    for (reason, evidence) in cases {
        let subject = evidence.subject;
        for active in [false, true] {
            let mut inner_evidence = evidence;
            inner_evidence.active_counterexample = active;
            let result = assess_networking(fixture.bound(inner_evidence), &fixture.index, None);
            ensure_eq(
                result,
                Assessment::NotAssessed { subject, reason },
                "required evidence precedes counterexample",
            )?;
            ensure_eq(result.priced_amount(), None, "unknown has no savings")?;
        }
    }
    Ok(())
}

#[test]
fn active_and_near_miss_counterexamples_never_match() -> FixtureResult<()> {
    let fixture = RealFixture::new()?;
    let mut active = observation(31, Some(ABOVE_THRESHOLD));
    active.active_counterexample = true;
    ensure_eq(
        assess_policy(&fixture, active),
        Assessment::NoMatch,
        "active",
    )?;
    let mut other_kind = observation(32, Some(ABOVE_THRESHOLD));
    other_kind.kind = Some(ResourceKind::Other);
    ensure_eq(
        assess_policy(&fixture, other_kind),
        Assessment::NoMatch,
        "kind",
    )?;
    let wrong_policy_evidence = {
        let mut e = observation(32, Some(ABOVE_THRESHOLD));
        e.kind = Some(ResourceKind::Other);
        e
    };
    ensure_eq(
        assess_policy(&fixture, wrong_policy_evidence),
        Assessment::NoMatch,
        "wrong eligible kind",
    )?;

    let mut wrong_source = observation(33, Some(ABOVE_THRESHOLD));
    wrong_source.source = Some(EvidenceSource::Other);
    ensure(
        matches!(
            assess_policy(&fixture, wrong_source),
            Assessment::NotAssessed {
                reason: NotAssessedReason::SourceMismatch,
                ..
            }
        ),
        "source",
    )?;
    let mut wrong_scope = observation(34, Some(ABOVE_THRESHOLD));
    wrong_scope.scope = Some(DependencyScope::Other);
    ensure(
        matches!(
            assess_policy(&fixture, wrong_scope),
            Assessment::NotAssessed {
                reason: NotAssessedReason::ScopeMismatch,
                ..
            }
        ),
        "scope",
    )?;
    let mut active_source = wrong_source;
    active_source.active_counterexample = true;
    ensure_eq(
        assess_policy(&fixture, active_source),
        Assessment::NoMatch,
        "active precedes source mismatch",
    )?;
    let mut active_scope = wrong_scope;
    active_scope.active_counterexample = true;
    ensure_eq(
        assess_policy(&fixture, active_scope),
        Assessment::NoMatch,
        "active precedes scope mismatch",
    )?;
    Ok(())
}

#[test]
fn threshold_edges_and_unknown_traffic_are_distinct() -> FixtureResult<()> {
    let fixture = RealFixture::new()?;
    let below = assess_policy(&fixture, observation(41, Some(POLICY.threshold_bytes - 1)));
    ensure(
        matches!(below, Assessment::BelowThreshold { .. }),
        "below threshold",
    )?;
    let exact = assess_policy(&fixture, observation(42, Some(POLICY.threshold_bytes)));
    let exact_finding = exact
        .finding()
        .ok_or("exact threshold should produce a finding")?;
    ensure_eq(
        exact_finding.id,
        PolicyId::UnnecessaryCrossZoneNatBytes,
        "exact threshold policy ID",
    )?;
    ensure_eq(
        exact_finding.bytes,
        POLICY.threshold_bytes,
        "exact threshold bytes",
    )?;
    ensure(
        matches!(
            exact,
            Assessment::Unpriced {
                reason: UnpricedReason::PriceUnavailable,
                ..
            }
        ),
        "exact threshold qualifies without an unsupported price",
    )?;
    let above = assess_policy(&fixture, observation(43, Some(POLICY.threshold_bytes + 1)));
    ensure(
        matches!(
            above,
            Assessment::Unpriced {
                reason: UnpricedReason::PriceUnavailable,
                ..
            }
        ),
        "above threshold is not priced without an authentic quote",
    )?;
    let zero = assess_policy(&fixture, observation(44, Some(0)));
    ensure_eq(
        zero,
        Assessment::BelowThreshold {
            subject: 44,
            observed_bytes: 0,
        },
        "credible zero",
    )?;
    let unknown = assess_policy(&fixture, observation(45, None));
    ensure(
        matches!(unknown, Assessment::NotAssessed { .. }),
        "unknown is not zero",
    )?;

    Ok(())
}

#[test]
fn protection_blocks_cleanup_guidance_and_all_pricing_without_a_billing_claim() -> FixtureResult<()>
{
    let fixture = RealFixture::new()?;
    let mut protected = observation(51, Some(ABOVE_THRESHOLD));
    protected.cleanup_protected = true;
    let result = assess_policy(&fixture, protected);
    ensure(
        matches!(
            result,
            Assessment::Unpriced {
                reason: UnpricedReason::ProtectionBlocksCleanup,
                ..
            }
        ),
        "protection",
    )?;
    ensure_eq(result.remediation(), None, "no cleanup guidance")?;
    ensure_eq(result.priced_amount(), None, "hygiene flag is not billing")?;

    let next_result = assess_policy(&fixture, observation(52, Some(ABOVE_THRESHOLD)));
    ensure(
        matches!(
            next_result,
            Assessment::Unpriced {
                reason: UnpricedReason::PriceUnavailable,
                ..
            }
        ),
        "no authenticated variable-byte quote is supplied",
    )?;
    ensure_eq(
        next_result.priced_amount(),
        None,
        "unproven price is not published",
    )?;
    Ok(())
}

#[test]
fn duplicates_conflicts_and_reordering_are_deterministic() -> FixtureResult<()> {
    let fixture = RealFixture::new()?;
    let second_resource = ResourceKey {
        id: ResourceId::parse("net-second")?,
        ..fixture.resource.clone()
    };
    let first = fixture.bound(observation(61, Some(ABOVE_THRESHOLD)));
    let second = NetworkingObservation {
        evidence: observation(62, Some(ABOVE_THRESHOLD * 2)),
        resource: &second_resource,
        at: fixture.fixtures.instant(),
    };
    let first_input = fixture.input(Some(ABOVE_THRESHOLD))?;
    let second_input = fixture.input_for(&second_resource, Some(ABOVE_THRESHOLD * 2))?;
    let inputs = BTreeMap::from([
        (fixture.resource.clone(), first_input),
        (second_resource.clone(), second_input),
    ]);
    let duplicate = assess(&[first, first, second], &fixture.index, &inputs);
    ensure_eq(duplicate.len(), 2, "one item per subject and ID")?;
    for (subject, bytes) in [(61, ABOVE_THRESHOLD), (62, ABOVE_THRESHOLD * 2)] {
        let result = duplicate
            .get(&subject)
            .ok_or("batch result missing subject")?;
        ensure(
            matches!(
                result,
                Assessment::Unpriced {
                    reason: UnpricedReason::PriceUnavailable,
                    ..
                }
            ),
            "batch preserves explicit unpriced status",
        )?;
        ensure_eq(
            result.finding().map(|finding| finding.id),
            Some(PolicyId::UnnecessaryCrossZoneNatBytes),
            "batch stable ID",
        )?;
        ensure_eq(
            result.finding().map(|finding| finding.bytes),
            Some(bytes),
            "batch evidence quantity",
        )?;
    }

    let reordered = assess(&[second, first, first], &fixture.index, &inputs);
    ensure_eq(reordered, duplicate, "reordering")?;

    let mut conflict = first;
    conflict.evidence.cross_zone_nat_bytes = Some(ABOVE_THRESHOLD + 1);
    let conflict_inputs = BTreeMap::from([(fixture.resource.clone(), first_input)]);
    for input in [[first, conflict], [conflict, first]] {
        let result = assess(&input, &fixture.index, &conflict_inputs);
        ensure_eq(
            result.get(&61),
            Some(&Assessment::NotAssessed {
                subject: 61,
                reason: NotAssessedReason::ConflictingEvidence,
            }),
            "conflict fails closed",
        )?;
    }
    Ok(())
}

#[test]
fn batch_duplicate_and_conflict_order_property() -> FixtureResult<()> {
    let fixture = RealFixture::new()?;
    let mut runner = TestRunner::new(ProptestConfig {
        cases: 24,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1A0_0008),
        ..ProptestConfig::default()
    });
    let strategy = (0_i128..=3_000_000, 0_u8..=1);
    let check_case = |(bytes, differs)| {
        let first = fixture.bound(observation(88, Some(bytes)));
        let second_bytes = bytes
            .checked_add(i128::from(differs))
            .ok_or_else(|| TestCaseError::fail("generated byte count overflowed"))?;
        let mut second_evidence = observation(88, Some(second_bytes));
        if differs == 1 {
            second_evidence.interval = Some(ObservationInterval {
                start_unix_ms: 1_748_735_880_000,
                end_unix_ms: 1_748_735_940_000,
            });
        }
        let second = fixture.bound(second_evidence);
        let forward = assess_report(&[first, second], &fixture.index, &BTreeMap::new());
        let reverse = assess_report(&[second, first], &fixture.index, &BTreeMap::new());
        let actual = forward
            .assessment_for(88)
            .ok_or_else(|| TestCaseError::fail("public batch report omitted subject"))?;
        let reversed = reverse
            .assessment_for(88)
            .ok_or_else(|| TestCaseError::fail("reversed report omitted subject"))?;
        if differs == 1 {
            prop_assert_eq!(
                actual,
                Assessment::NotAssessed {
                    subject: 88,
                    reason: NotAssessedReason::ConflictingEvidence,
                }
            );
        } else if bytes < POLICY.threshold_bytes {
            prop_assert_eq!(
                actual,
                Assessment::BelowThreshold {
                    subject: 88,
                    observed_bytes: bytes,
                }
            );
        } else {
            let expected = Assessment::Unpriced {
                finding: Finding {
                    id: PolicyId::UnnecessaryCrossZoneNatBytes,
                    subject: 88,
                    interval: ObservationInterval {
                        start_unix_ms: 1_748_735_940_000,
                        end_unix_ms: 1_748_736_000_000,
                    },
                    source: EvidenceSource::AwsVpcFlowLogs,
                    scope: DependencyScope::CrossZoneNat,
                    unit: Unit::Bytes,
                    bytes,
                    remediation: Some(Remediation::ReviewCrossZoneRouting),
                },
                reason: UnpricedReason::PriceUnavailable,
            };
            prop_assert_eq!(actual, expected);
            prop_assert_eq!(
                actual.finding().map(|finding| finding.id),
                Some(PolicyId::UnnecessaryCrossZoneNatBytes)
            );
        }
        prop_assert_eq!(reversed, actual);
        prop_assert!(forward.published_amounts().is_empty());
        Ok(())
    };
    for bytes in [
        POLICY.threshold_bytes - 1,
        POLICY.threshold_bytes,
        POLICY.threshold_bytes + 1,
    ] {
        check_case((bytes, 0)).map_err(|error| std::io::Error::other(error.to_string()))?;
    }
    runner
        .run(&strategy, check_case)
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    Ok(())
}

#[test]
fn report_boundary_retains_identity_and_clears_stale_results() -> FixtureResult<()> {
    let fixture = RealFixture::new()?;
    let mut valid_evidence = observation(101, Some(ABOVE_THRESHOLD));
    valid_evidence.interval = Some(ObservationInterval {
        start_unix_ms: 1_748_735_940_000,
        end_unix_ms: 1_748_736_000_000,
    });
    let valid = fixture.bound(valid_evidence);
    let valid_input = fixture.input(Some(ABOVE_THRESHOLD))?;
    let inputs = BTreeMap::from([(fixture.resource.clone(), valid_input)]);
    let valid_report = assess_report(&[valid, valid], &fixture.index, &inputs);
    ensure_eq(
        valid_report.items().len(),
        1,
        "report collapses exact duplicate",
    )?;
    let valid_item = valid_report.items().first().ok_or("report item missing")?;
    ensure_eq(
        valid_item.resource(),
        Some(&fixture.resource),
        "report resource binding",
    )?;
    ensure_eq(
        valid_item.assessment().subject(),
        Some(101),
        "report subject",
    )?;
    ensure_eq(
        valid_item.assessment().finding().map(|finding| finding.id),
        Some(PolicyId::UnnecessaryCrossZoneNatBytes),
        "report stable ID",
    )?;
    ensure_eq(
        valid_item
            .assessment()
            .finding()
            .map(|finding| finding.subject),
        Some(101),
        "report finding subject binding",
    )?;
    ensure_eq(
        valid_item
            .assessment()
            .finding()
            .map(|finding| finding.bytes),
        Some(ABOVE_THRESHOLD),
        "report finding quantity binding",
    )?;
    ensure_eq(
        valid_item
            .assessment()
            .finding()
            .map(|finding| finding.unit),
        Some(Unit::Bytes),
        "report finding unit binding",
    )?;
    ensure_eq(
        valid_item
            .assessment()
            .finding()
            .map(|finding| finding.source),
        Some(EvidenceSource::AwsVpcFlowLogs),
        "report finding source binding",
    )?;
    ensure_eq(
        valid_item
            .assessment()
            .finding()
            .map(|finding| finding.scope),
        Some(DependencyScope::CrossZoneNat),
        "report finding dependency scope binding",
    )?;
    ensure_eq(
        valid_item.assessment().priced_amount(),
        None,
        "report has no invented price",
    )?;
    ensure_eq(
        valid_item
            .assessment()
            .finding()
            .map(|finding| finding.remediation),
        Some(Some(Remediation::ReviewCrossZoneRouting)),
        "report retains remediation",
    )?;
    ensure_eq(
        valid_item.assessment(),
        Assessment::Unpriced {
            finding: Finding {
                id: PolicyId::UnnecessaryCrossZoneNatBytes,
                subject: 101,
                interval: valid_evidence.interval.ok_or("interval missing")?,
                source: EvidenceSource::AwsVpcFlowLogs,
                scope: DependencyScope::CrossZoneNat,
                unit: Unit::Bytes,
                bytes: ABOVE_THRESHOLD,
                remediation: Some(Remediation::ReviewCrossZoneRouting),
            },
            reason: UnpricedReason::PriceUnavailable,
        },
        "accepted report must retain its exact finding and unpriced reason",
    )?;
    ensure_eq(
        valid_report.published_amounts(),
        BTreeMap::new(),
        "unpriced report does not publish savings",
    )?;

    let mut protected_evidence = valid_evidence;
    protected_evidence.subject = 102;
    protected_evidence.cleanup_protected = true;
    let protected_report = assess_report(
        &[fixture.bound(protected_evidence)],
        &fixture.index,
        &inputs,
    );
    let protected_item = protected_report
        .items()
        .first()
        .ok_or("protected report item missing")?;
    ensure_eq(
        protected_item
            .assessment()
            .finding()
            .map(|finding| finding.id),
        Some(PolicyId::UnnecessaryCrossZoneNatBytes),
        "protected report retains policy finding",
    )?;
    ensure_eq(
        protected_item
            .assessment()
            .finding()
            .map(|finding| finding.remediation),
        Some(None),
        "protected report suppresses cleanup guidance",
    )?;
    ensure_eq(
        protected_item.assessment().priced_amount(),
        None,
        "protected report has no priced amount",
    )?;
    ensure_eq(
        protected_item.assessment(),
        Assessment::Unpriced {
            finding: Finding {
                id: PolicyId::UnnecessaryCrossZoneNatBytes,
                subject: 102,
                interval: protected_evidence
                    .interval
                    .ok_or("protected interval missing")?,
                source: EvidenceSource::AwsVpcFlowLogs,
                scope: DependencyScope::CrossZoneNat,
                unit: Unit::Bytes,
                bytes: ABOVE_THRESHOLD,
                remediation: None,
            },
            reason: UnpricedReason::ProtectionBlocksCleanup,
        },
        "protected report result",
    )?;
    ensure_eq(
        protected_report.published_amounts(),
        BTreeMap::new(),
        "protected report publishes no savings",
    )?;

    let required_fields: [RequiredFieldRemoval; 5] = [
        (
            NotAssessedReason::MissingEligibleKind,
            |e: &mut SubjectEvidence| e.kind = None,
        ),
        (
            NotAssessedReason::MissingInterval,
            |e: &mut SubjectEvidence| e.interval = None,
        ),
        (
            NotAssessedReason::MissingSource,
            |e: &mut SubjectEvidence| e.source = None,
        ),
        (
            NotAssessedReason::MissingDependencyScope,
            |e: &mut SubjectEvidence| e.scope = None,
        ),
        (
            NotAssessedReason::MissingBytes,
            |e: &mut SubjectEvidence| e.cross_zone_nat_bytes = None,
        ),
    ];
    for (reason, remove) in required_fields {
        let mut incomplete = valid_evidence;
        remove(&mut incomplete);
        let unknown = assess_report(&[fixture.bound(incomplete)], &fixture.index, &inputs);
        ensure_eq(unknown.items().len(), 1, "unknown report item")?;
        let unknown_item = unknown
            .items()
            .first()
            .ok_or("unknown report item missing")?;
        ensure_eq(
            unknown.published_amounts(),
            BTreeMap::new(),
            "no stale report savings",
        )?;
        ensure(
            matches!(unknown_item.assessment(), Assessment::NotAssessed { reason: actual, .. } if actual == reason),
            "removed required field is unknown",
        )?;
    }

    for (bytes, expected_match) in [
        (POLICY.threshold_bytes - 1, false),
        (POLICY.threshold_bytes, true),
        (POLICY.threshold_bytes + 1, true),
    ] {
        let mut boundary = valid_evidence;
        boundary.cross_zone_nat_bytes = Some(bytes);
        let report = assess_report(&[fixture.bound(boundary)], &fixture.index, &inputs);
        let assessment = report
            .items()
            .first()
            .ok_or("threshold report item missing")?
            .assessment();
        ensure_eq(
            assessment.finding().map(|finding| finding.id),
            expected_match.then_some(PolicyId::UnnecessaryCrossZoneNatBytes),
            "public report threshold boundary",
        )?;
        ensure_eq(
            assessment.priced_amount(),
            None,
            "report threshold never fabricates a quote",
        )?;
    }

    let mut active = valid_evidence;
    active.active_counterexample = true;
    let rejected = assess_report(&[fixture.bound(active)], &fixture.index, &inputs);
    ensure_eq(rejected.items().len(), 1, "no-match report item")?;
    let rejected_item = rejected
        .items()
        .first()
        .ok_or("rejected report item missing")?;
    ensure_eq(
        rejected_item.resource(),
        Some(&fixture.resource),
        "rejected identity",
    )?;
    ensure_eq(
        rejected.published_amounts(),
        BTreeMap::new(),
        "counterexample no savings",
    )?;
    ensure_eq(
        rejected_item.assessment().finding(),
        None,
        "counterexample emits no finding",
    )?;
    ensure_eq(
        rejected_item.assessment(),
        Assessment::NoMatch,
        "active rejects",
    )?;
    Ok(())
}

#[test]
fn same_resource_two_subjects_are_rejected_in_both_orders() -> FixtureResult<()> {
    let fixture = RealFixture::new()?;
    let first = fixture.bound(observation(90, Some(ABOVE_THRESHOLD)));
    let second = fixture.bound(observation(91, Some(ABOVE_THRESHOLD)));
    let inputs = BTreeMap::from([(
        fixture.resource.clone(),
        fixture.input(Some(ABOVE_THRESHOLD))?,
    )]);

    for evidence in [[first, second], [second, first]] {
        let result = assess(&evidence, &fixture.index, &inputs);
        for subject in [90, 91] {
            ensure_eq(
                result.get(&subject),
                Some(&Assessment::NotAssessed {
                    subject,
                    reason: NotAssessedReason::ConflictingEvidence,
                }),
                "same-resource alias",
            )?;
        }
    }
    Ok(())
}

#[test]
fn real_zero_is_credible_but_unknown_is_not() -> FixtureResult<()> {
    let fixture = RealFixture::new()?;
    let zero_input = fixture.input(Some(0))?;
    let zero = assess_networking(
        fixture.bound(observation(71, Some(0))),
        &fixture.index,
        Some(zero_input),
    );
    ensure_eq(
        zero,
        Assessment::BelowThreshold {
            subject: 71,
            observed_bytes: 0,
        },
        "real zero",
    )?;
    let unknown_input = fixture.input(None)?;
    let unknown = assess_networking(
        fixture.bound(observation(72, None)),
        &fixture.index,
        Some(unknown_input),
    );
    ensure(
        matches!(
            unknown,
            Assessment::NotAssessed {
                reason: NotAssessedReason::MissingBytes,
                ..
            }
        ),
        "real missing traffic evidence is unknown",
    )?;
    Ok(())
}
