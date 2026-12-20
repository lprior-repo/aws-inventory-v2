#[path = "../networking_cost/support.rs"]
mod existing;
#[path = "support.rs"]
mod fixture;

use std::collections::BTreeMap;

use existing::{Fixtures, FixtureResult, Kind, PriceIndex, ResourceId, ResourceKey, ensure, ensure_eq};
use fixture::{ABOVE_THRESHOLD, NatInput, nat_index};
use inventory_assessment::ops::networking_cost::NetworkingEvidence;
use inventory_assessment::waste::wnetwork08 as waste;
use waste::{
    Assessment, Currency, DependencyScope, EvidenceSource, NetworkPricing, NotAssessedReason,
    ObservationInterval, POLICY, POLICY_SPECIFICATION, PolicyId, PriceSource, Remediation,
    NetworkingObservation, ResourceKind, SubjectEvidence, Unit, UnpricedReason, assess,
    assess_networking, core, published_amounts,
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
        let index = nat_index(&fixtures)?;
        let resource = fixtures.resource("AWS::EC2::NatGateway")?;
        let resolver = NatInput::new()?;
        Ok(Self { fixtures, index, resource, resolver })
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
        NetworkingObservation { evidence, resource: &self.resource }
    }
}

fn observation(subject: u64, bytes: Option<i128>) -> SubjectEvidence {
    SubjectEvidence {
        subject,
        kind: Some(ResourceKind::NatGateway),
        interval: Some(ObservationInterval { start_unix_ms: 1_000, end_unix_ms: 61_000 }),
        source: Some(EvidenceSource::AwsVpcFlowLogs),
        scope: Some(DependencyScope::CrossZoneNat),
        cross_zone_nat_bytes: bytes,
        active_counterexample: false,
        cleanup_protected: false,
    }
}

fn test_price() -> NetworkPricing {
    NetworkPricing {
        amount_minor: 75,
        currency: Currency::Usd,
        unit: Unit::Bytes,
        source: PriceSource::AwsPriceList,
    }
}

#[test]
fn policy_specification_is_stable_and_complete() -> FixtureResult<()> {
    ensure_eq(POLICY_SPECIFICATION.id, "unnecessary_cross_zone_nat_bytes", "stable ID")?;
    ensure_eq(POLICY_SPECIFICATION.eligible_kind, "AWS::EC2::NatGateway", "eligible kind")?;
    ensure_eq(POLICY_SPECIFICATION.aws_source, "AWS::VPC::FlowLogs", "AWS source")?;
    ensure_eq(POLICY_SPECIFICATION.units, "bytes", "units")?;
    ensure_eq(POLICY_SPECIFICATION.threshold_bytes, POLICY.threshold_bytes, "threshold")?;
    ensure_eq(POLICY_SPECIFICATION.lookback_ms, POLICY.lookback_ms, "lookback")?;
    ensure(!POLICY_SPECIFICATION.evidenced_signal.is_empty(), "signal")?;
    ensure(!POLICY_SPECIFICATION.exclusions.is_empty(), "exclusions")?;
    ensure(!POLICY_SPECIFICATION.remediation.is_empty(), "remediation")?;
    Ok(())
}

#[test]
fn deployed_example_isolates_id_evidence_and_price() -> FixtureResult<()> {
    let evidence = observation(7, Some(ABOVE_THRESHOLD));
    let result = core::assess(POLICY, evidence, Some(test_price()));
    let Assessment::Priced { finding, price } = result else {
        return Err("deployed example must be priced".into());
    };
    ensure_eq(finding.id, PolicyId::UnnecessaryCrossZoneNatBytes, "only this ID")?;
    ensure_eq(finding.id.as_str(), "unnecessary_cross_zone_nat_bytes", "public ID")?;
    ensure_eq(finding.subject, 7, "subject")?;
    ensure_eq(finding.interval, evidence.interval.ok_or("interval required")?, "interval")?;
    ensure_eq(finding.source, EvidenceSource::AwsVpcFlowLogs, "source")?;
    ensure_eq(finding.scope, DependencyScope::CrossZoneNat, "scope")?;
    ensure_eq(finding.unit, Unit::Bytes, "unit")?;
    ensure_eq(finding.bytes, ABOVE_THRESHOLD, "quantity")?;
    ensure_eq(finding.remediation, Some(Remediation::ReviewCrossZoneRouting), "remediation")?;
    ensure_eq(price, test_price(), "priced component")?;
    Ok(())
}

#[test]
fn real_p06_consumer_preserves_accepted_result() -> FixtureResult<()> {
    let fixture = RealFixture::new()?;
    let input = fixture.input(Some(ABOVE_THRESHOLD))?;
    let evidence = observation(11, Some(ABOVE_THRESHOLD));
    let result = assess_networking(fixture.bound(evidence), &fixture.index, Some(input));
    ensure(matches!(result, Assessment::Priced { .. }), "real consumer must price")?;
    ensure_eq(result.priced_amount(), Some(180_000_000_000_000_000), "p06 amount")?;
    let finding = result.finding().ok_or("priced finding required")?;
    ensure_eq(finding.subject, 11, "consumer subject")?;
    ensure_eq(finding.bytes, ABOVE_THRESHOLD, "consumer bytes")?;
    let published = published_amounts(&BTreeMap::from([(11, result)]));
    ensure_eq(published, BTreeMap::from([(11, 180_000_000_000_000_000)]), "publication")?;
    Ok(())
}

#[test]
fn real_consumer_rejects_relabelled_resource_quantity_and_unknown_price() -> FixtureResult<()> {
    let fixture = RealFixture::new()?;
    let other_resource = ResourceKey {
        id: ResourceId::parse("net-other")?,
        ..fixture.resource.clone()
    };
    // Equal-byte NAT A input must not become a price for resource B.
    let relabelled = assess_networking(
        NetworkingObservation {
            evidence: observation(12, Some(ABOVE_THRESHOLD)),
            resource: &other_resource,
        },
        &fixture.index,
        Some(fixture.input(Some(ABOVE_THRESHOLD))?),
    );
    ensure(matches!(relabelled, Assessment::Unpriced { reason: UnpricedReason::PriceUnavailable, .. }), "resource binding")?;

    let other_quantity = fixture.input(Some(ABOVE_THRESHOLD - 1))?;
    let wrong_quantity = assess_networking(
        fixture.bound(observation(12, Some(ABOVE_THRESHOLD))),
        &fixture.index,
        Some(other_quantity),
    );
    ensure(matches!(wrong_quantity, Assessment::Unpriced { reason: UnpricedReason::PriceUnavailable, .. }), "quantity binding")?;

    let unknown = fixture.input(None)?;
    let unpriced = assess_networking(
        fixture.bound(observation(12, Some(ABOVE_THRESHOLD))),
        &fixture.index,
        Some(unknown),
    );
    ensure(matches!(unpriced, Assessment::Unpriced { reason: UnpricedReason::PriceUnavailable, .. }), "unknown p06 traffic")?;
    Ok(())
}

#[test]
fn resource_and_subject_kinds_must_match_before_pricing() -> FixtureResult<()> {
    let fixture = RealFixture::new()?;
    let nat_input = fixture.input(Some(ABOVE_THRESHOLD))?;

    let mut mismatched_evidence = observation(13, Some(ABOVE_THRESHOLD));
    mismatched_evidence.kind = Some(ResourceKind::Other);
    let result = assess_networking(
        fixture.bound(mismatched_evidence),
        &fixture.index,
        Some(nat_input),
    );
    ensure_eq(result, Assessment::NoMatch, "NAT key with non-NAT evidence")?;
    ensure_eq(result.priced_amount(), None, "kind mismatch cannot publish price")?;

    let non_nat_resource = ResourceKey {
        kind: Kind::parse("AWS::EC2::VPC")?,
        ..fixture.resource.clone()
    };
    let non_nat_input = fixture.input_for(&non_nat_resource, Some(ABOVE_THRESHOLD))?;
    let observation = NetworkingObservation {
        evidence: observation(14, Some(ABOVE_THRESHOLD)),
        resource: &non_nat_resource,
    };
    let result = assess_networking(observation, &fixture.index, Some(non_nat_input));
    ensure(
        matches!(result, Assessment::Unpriced { reason: UnpricedReason::PriceUnavailable, .. }),
        "non-NAT identity and matching quantity must not accept NAT price",
    )?;
    ensure_eq(result.priced_amount(), None, "non-NAT resource has no savings")?;
    Ok(())
}

#[test]
fn evidence_removal_counterexample_and_recovery_leave_no_stale_success() -> FixtureResult<()> {
    let fixture = RealFixture::new()?;
    let input = fixture.input(Some(ABOVE_THRESHOLD))?;
    let missing_input = fixture.input(None)?;

    let valid = assess_networking(
        fixture.bound(observation(21, Some(ABOVE_THRESHOLD))),
        &fixture.index,
        Some(input),
    );
    ensure(matches!(valid, Assessment::Priced { .. }), "initial success")?;

    let removed = observation(21, None);
    let unknown = assess_networking(fixture.bound(removed), &fixture.index, Some(missing_input));
    ensure(matches!(unknown, Assessment::NotAssessed { reason: NotAssessedReason::MissingBytes, .. }), "removed evidence")?;
    ensure_eq(published_amounts(&BTreeMap::from([(21, unknown)])).len(), 0, "no stale publication")?;

    let mut partial_active = removed;
    partial_active.active_counterexample = true;
    let partial = assess_networking(fixture.bound(partial_active), &fixture.index, Some(missing_input));
    ensure(matches!(partial, Assessment::NotAssessed { reason: NotAssessedReason::MissingBytes, .. }), "required evidence precedes counterexample")?;
    ensure_eq(published_amounts(&BTreeMap::from([(21, partial)])).len(), 0, "partial active has no publication")?;

    let mut missing_source = observation(21, Some(ABOVE_THRESHOLD));
    missing_source.source = None;
    missing_source.active_counterexample = true;
    let missing_source_result = assess_networking(
        fixture.bound(missing_source),
        &fixture.index,
        Some(input),
    );
    ensure_eq(
        missing_source_result,
        Assessment::NotAssessed { subject: 21, reason: NotAssessedReason::MissingSource },
        "missing source precedes active at the real caller",
    )?;

    let mut active = observation(21, Some(ABOVE_THRESHOLD));
    active.active_counterexample = true;
    let rejected = assess_networking(fixture.bound(active), &fixture.index, Some(input));
    ensure(matches!(rejected, Assessment::NoMatch), "active counterexample")?;
    ensure_eq(published_amounts(&BTreeMap::from([(21, rejected)])).len(), 0, "no counterexample publication")?;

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
    ensure(matches!(recovered, Assessment::Priced { .. }), "recovery")?;
    Ok(())
}

#[test]
fn required_field_and_interval_failures_are_unknown() -> FixtureResult<()> {
    let cases = [
        (NotAssessedReason::MissingEligibleKind, { let mut e = observation(1, Some(ABOVE_THRESHOLD)); e.kind = None; e }),
        (NotAssessedReason::MissingInterval, { let mut e = observation(2, Some(ABOVE_THRESHOLD)); e.interval = None; e }),
        (NotAssessedReason::MissingSource, { let mut e = observation(3, Some(ABOVE_THRESHOLD)); e.source = None; e }),
        (NotAssessedReason::MissingDependencyScope, { let mut e = observation(4, Some(ABOVE_THRESHOLD)); e.scope = None; e }),
        (NotAssessedReason::MissingBytes, observation(5, None)),
        (NotAssessedReason::MissingBytes, { let mut e = observation(9, None); e.source = Some(EvidenceSource::Other); e }),
        (NotAssessedReason::InvalidBytes, observation(6, Some(-1))),
        (NotAssessedReason::InvalidInterval, { let mut e = observation(7, Some(ABOVE_THRESHOLD)); e.interval = Some(ObservationInterval { start_unix_ms: 2, end_unix_ms: 2 }); e }),
        (NotAssessedReason::InvalidInterval, { let mut e = observation(8, Some(ABOVE_THRESHOLD)); e.interval = Some(ObservationInterval { start_unix_ms: 0, end_unix_ms: POLICY.lookback_ms + 1 }); e }),
    ];
    for (reason, evidence) in cases {
        let subject = evidence.subject;
        for active in [false, true] {
            let mut evidence = evidence;
            evidence.active_counterexample = active;
            let result = core::assess(POLICY, evidence, Some(test_price()));
            ensure_eq(result, Assessment::NotAssessed { subject, reason }, "required evidence precedes counterexample")?;
            ensure_eq(result.priced_amount(), None, "unknown has no savings")?;
        }
    }
    Ok(())
}

#[test]
fn active_and_near_miss_counterexamples_never_match() -> FixtureResult<()> {
    let mut active = observation(31, Some(ABOVE_THRESHOLD));
    active.active_counterexample = true;
    ensure_eq(core::assess(POLICY, active, Some(test_price())), Assessment::NoMatch, "active")?;
    let mut other_kind = observation(32, Some(ABOVE_THRESHOLD));
    other_kind.kind = Some(ResourceKind::Other);
    ensure_eq(core::assess(POLICY, other_kind, Some(test_price())), Assessment::NoMatch, "kind")?;
    let mut wrong_policy = POLICY;
    wrong_policy.eligible_kind = ResourceKind::Other;
    ensure_eq(core::assess(wrong_policy, observation(32, Some(ABOVE_THRESHOLD)), Some(test_price())), Assessment::NoMatch, "policy kind");

    let mut wrong_source = observation(33, Some(ABOVE_THRESHOLD));
    wrong_source.source = Some(EvidenceSource::Other);
    ensure(matches!(core::assess(POLICY, wrong_source, Some(test_price())), Assessment::NotAssessed { reason: NotAssessedReason::SourceMismatch, .. }), "source");
    let mut wrong_scope = observation(34, Some(ABOVE_THRESHOLD));
    wrong_scope.scope = Some(DependencyScope::Other);
    ensure(matches!(core::assess(POLICY, wrong_scope, Some(test_price())), Assessment::NotAssessed { reason: NotAssessedReason::ScopeMismatch, .. }), "scope");
    let mut active_source = wrong_source;
    active_source.active_counterexample = true;
    ensure_eq(core::assess(POLICY, active_source, Some(test_price())), Assessment::NoMatch, "active precedes source mismatch")?;
    let mut active_scope = wrong_scope;
    active_scope.active_counterexample = true;
    ensure_eq(core::assess(POLICY, active_scope, Some(test_price())), Assessment::NoMatch, "active precedes scope mismatch")?;
    Ok(())
}

#[test]
fn exact_threshold_zero_and_invalid_policy_are_distinct() -> FixtureResult<()> {
    let below = core::assess(POLICY, observation(41, Some(POLICY.threshold_bytes - 1)), Some(test_price()));
    ensure(matches!(below, Assessment::BelowThreshold { .. }), "below threshold")?;
    let exact = core::assess(POLICY, observation(42, Some(POLICY.threshold_bytes)), Some(test_price()));
    ensure(matches!(exact, Assessment::Priced { .. }), "exact threshold qualifies")?;
    let above = core::assess(POLICY, observation(43, Some(POLICY.threshold_bytes + 1)), Some(test_price()));
    ensure(matches!(above, Assessment::Priced { .. }), "above threshold")?;
    let zero = core::assess(POLICY, observation(44, Some(0)), Some(test_price()));
    ensure_eq(zero, Assessment::BelowThreshold { subject: 44, observed_bytes: 0 }, "credible zero")?;
    let unknown = core::assess(POLICY, observation(45, None), Some(test_price()));
    ensure(matches!(unknown, Assessment::NotAssessed { .. }), "unknown is not zero")?;

    let mut invalid_threshold = POLICY;
    invalid_threshold.threshold_bytes = 0;
    ensure(matches!(core::assess(invalid_threshold, observation(46, Some(1)), None), Assessment::NotAssessed { reason: NotAssessedReason::InvalidThreshold, .. }), "threshold policy");
    let mut invalid_lookback = POLICY;
    invalid_lookback.lookback_ms = 0;
    ensure(matches!(core::assess(invalid_lookback, observation(47, Some(1)), None), Assessment::NotAssessed { reason: NotAssessedReason::InvalidLookback, .. }), "lookback policy");
    Ok(())
}

#[test]
fn protection_and_invalid_prices_block_publication() -> FixtureResult<()> {
    let mut protected = observation(51, Some(ABOVE_THRESHOLD));
    protected.cleanup_protected = true;
    let result = core::assess(POLICY, protected, Some(test_price()));
    ensure(matches!(result, Assessment::Unpriced { reason: UnpricedReason::ProtectionBlocksCleanup, .. }), "protection");
    ensure_eq(result.remediation(), None, "no cleanup guidance")?;
    ensure_eq(result.priced_amount(), None, "hygiene flag is not billing")?;

    for invalid in [
        NetworkPricing { amount_minor: -1, ..test_price() },
        NetworkPricing { currency: Currency::Other, ..test_price() },
        NetworkPricing { unit: Unit::Other, ..test_price() },
        NetworkPricing { source: PriceSource::Other, ..test_price() },
    ] {
        let result = core::assess(POLICY, observation(52, Some(ABOVE_THRESHOLD)), Some(invalid));
        ensure(matches!(result, Assessment::Unpriced { reason: UnpricedReason::InvalidPrice, .. }), "invalid price");
        ensure_eq(result.priced_amount(), None, "invalid price is not published");
    }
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
    };
    let first_input = fixture.input(Some(ABOVE_THRESHOLD))?;
    let second_input = fixture.input_for(&second_resource, Some(ABOVE_THRESHOLD * 2))?;
    let inputs = BTreeMap::from([
        (fixture.resource.clone(), first_input),
        (second_resource.clone(), second_input),
    ]);
    let duplicate = assess(&[first, first, second], &fixture.index, &inputs);
    ensure_eq(duplicate.len(), 2, "one item per subject and ID")?;
    ensure_eq(published_amounts(&duplicate).len(), 2, "no double counting")?;

    let reordered = assess(&[second, first, first], &fixture.index, &inputs);
    ensure_eq(reordered, duplicate, "reordering")?;

    let mut conflict = first;
    conflict.evidence.cross_zone_nat_bytes = Some(ABOVE_THRESHOLD + 1);
    let conflict_inputs = BTreeMap::from([(fixture.resource.clone(), first_input)]);
    for input in [&[first, conflict][..], &[conflict, first][..]] {
        let result = assess(input, &fixture.index, &conflict_inputs);
        ensure_eq(result.get(&61), Some(&Assessment::NotAssessed { subject: 61, reason: NotAssessedReason::ConflictingEvidence }), "conflict fails closed")?;
        ensure_eq(published_amounts(&result).len(), 0, "conflict has no amount")?;
    }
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

    for evidence in [&[first, second][..], &[second, first][..]] {
        let result = assess(evidence, &fixture.index, &inputs);
        for subject in [90, 91] {
            ensure_eq(
                result.get(&subject),
                Some(&Assessment::NotAssessed {
                    subject,
                    reason: NotAssessedReason::ConflictingEvidence,
                }),
                "same-resource alias"
            )?;
        }
        ensure_eq(published_amounts(&result).len(), 0, "alias has no charge")?;
    }
    Ok(())
}

#[test]
fn batch_consumer_rejects_unproven_price_bindings() -> FixtureResult<()> {
    let fixture = RealFixture::new()?;
    let other_resource = ResourceKey {
        id: ResourceId::parse("net-other")?,
        ..fixture.resource.clone()
    };
    let evidence = fixture.bound(observation(81, Some(ABOVE_THRESHOLD)));

    let wrong_resource = BTreeMap::from([(
        fixture.resource.clone(),
        fixture.input_for(&other_resource, Some(ABOVE_THRESHOLD))?,
    )]);
    let result = assess(&[evidence], &fixture.index, &wrong_resource);
    ensure(matches!(result.get(&81), Some(Assessment::Unpriced { reason: UnpricedReason::PriceUnavailable, .. })), "batch resource binding")?;

    let wrong_quantity = BTreeMap::from([(
        fixture.resource.clone(),
        fixture.input(Some(ABOVE_THRESHOLD - 1))?,
    )]);
    let result = assess(&[evidence], &fixture.index, &wrong_quantity);
    ensure(matches!(result.get(&81), Some(Assessment::Unpriced { reason: UnpricedReason::PriceUnavailable, .. })), "batch quantity binding")?;
    Ok(())
}

#[test]
fn real_zero_is_credible_but_unknown_is_not() -> FixtureResult<()> {
    let fixture = RealFixture::new()?;
    let zero_input = fixture.input(Some(0))?;
    let zero = assess_networking(fixture.bound(observation(71, Some(0))), &fixture.index, Some(zero_input));
    ensure_eq(zero, Assessment::BelowThreshold { subject: 71, observed_bytes: 0 }, "real zero")?;
    let unknown_input = fixture.input(None)?;
    let unknown = assess_networking(fixture.bound(observation(72, None)), &fixture.index, Some(unknown_input));
    ensure(matches!(unknown, Assessment::NotAssessed { reason: NotAssessedReason::MissingBytes, .. }), "real unknown")?;
    Ok(())
}

fn control_matches(case: u64, result: &Assessment) -> bool {
    match case {
        0 => matches!(result, Assessment::Priced { .. }),
        1 => matches!(result, Assessment::BelowThreshold { .. }),
        2 => matches!(result, Assessment::NotAssessed { reason: NotAssessedReason::MissingBytes, .. }),
        3 => matches!(result, Assessment::NoMatch),
        4 => matches!(result, Assessment::NotAssessed { reason: NotAssessedReason::MissingEligibleKind, .. }),
        5 => matches!(result, Assessment::NotAssessed { reason: NotAssessedReason::MissingInterval, .. }),
        6 => matches!(result, Assessment::NotAssessed { reason: NotAssessedReason::MissingDependencyScope, .. }),
        7 => matches!(result, Assessment::Unpriced { reason: UnpricedReason::ProtectionBlocksCleanup, .. }),
        _ => false,
    }
}

#[test]
fn one_hundred_sixty_independent_controls() -> FixtureResult<()> {
    for subject in 0..160_u64 {
        let case = subject % 8;
        let mut evidence = observation(subject, Some(ABOVE_THRESHOLD));
        match case {
            1 => evidence.cross_zone_nat_bytes = Some(POLICY.threshold_bytes - 1),
            2 => evidence.cross_zone_nat_bytes = None,
            3 => evidence.active_counterexample = true,
            4 => evidence.kind = None,
            5 => evidence.interval = None,
            6 => evidence.scope = None,
            7 => evidence.cleanup_protected = true,
            _ => {}
        }
        let result = core::assess(POLICY, evidence, Some(test_price()));
        ensure(control_matches(case, &result), "independent control decision")?;
        if case == 3 {
            ensure_eq(result.subject(), None, "counterexample has no subject finding")?;
        } else {
            ensure_eq(result.subject(), Some(subject), "control subject isolation")?;
        }
        if case != 0 {
            ensure_eq(result.priced_amount(), None, "non-positive control has no savings")?;
        }
    }
    Ok(())
}
