#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/waste/wnetwork04.rs"]
mod wnetwork04;

#[cfg(inventory_verus)]
use vstd::prelude::*;
use wnetwork04::*;

verus! {

exec fn synthetic_related_for(policy: Policy) -> (result: RelatedResources<'static>)
    ensures
        result.firewall_id == if policy.id == CheckId::FirewallEndpoint {
            Some("firewall-1")
        } else {
            None
        },
        result.vpc_endpoint_id == if policy.id == CheckId::FirewallEndpoint {
            Some("vpce-1")
        } else {
            None
        },
        result.listener_id == if policy.id == CheckId::Accelerator {
            Some("listener-1")
        } else {
            None
        },
        result.endpoint_group_id == None,
{
    match policy.id {
        CheckId::FirewallEndpoint => RelatedResources {
            firewall_id: Some("firewall-1"),
            vpc_endpoint_id: Some("vpce-1"),
            listener_id: None,
            endpoint_group_id: None,
        },
        CheckId::Accelerator => RelatedResources {
            firewall_id: None,
            vpc_endpoint_id: None,
            listener_id: Some("listener-1"),
            endpoint_group_id: None,
        },
    }
}

exec fn synthetic_subject_for(policy: Policy) -> (result: Subject<'static>)
    ensures
        result.account@ == "123456789012"@,
        result.region@ == "us-east-1"@,
        result.resource_id@ == if policy.id == CheckId::FirewallEndpoint {
            "fw-endpoint-1"@
        } else {
            "accelerator-1"@
        },
        result.kind == policy.kind,
{
    let related = synthetic_related_for(policy);
    let result = Subject {
        account: "123456789012",
        region: "us-east-1",
        resource_id: match policy.id {
            CheckId::FirewallEndpoint => "fw-endpoint-1",
            CheckId::Accelerator => "accelerator-1",
        },
        kind: policy.kind,
        related,
    };
    result
}

exec fn synthetic_interval_for(policy: Policy) -> (result: Interval)
    ensures
        result.start_ms == 0,
        result.end_ms == policy.lookback_ms,
{
    let result = Interval { start_ms: 0, end_ms: policy.lookback_ms };
    result
}

exec fn synthetic_signal_for(policy: Policy) -> (result: Signal)
    ensures
        (policy.id == CheckId::FirewallEndpoint && result == Signal::Firewall(
            AttachmentState::Unattached,
        )) || (policy.id == CheckId::Accelerator && result == Signal::Accelerator(
            AcceleratorState::Unused,
        )),
{
    let result = match policy.id {
        CheckId::FirewallEndpoint => Signal::Firewall(AttachmentState::Unattached),
        CheckId::Accelerator => Signal::Accelerator(AcceleratorState::Unused),
    };
    result
}

exec fn synthetic_observation_for(
    policy: Policy,
    subject: Subject<'static>,
    interval: Interval,
    provenance_valid: bool,
) -> (result: ObservationEvidence<'static>)
    ensures
        result matches ObservationEvidence::Bound(observation) && observation.identity_spec(
            policy.id,
            subject,
        ) && observation.interval_spec() == interval && observation.source_mask_spec() == if policy.id == CheckId::FirewallEndpoint {
            15u8
        } else {
            7u8
        } && observation.scope_spec() == ScopeState::Complete
            && observation.provenance_valid_spec() == provenance_valid
            && (policy.id matches CheckId::FirewallEndpoint ==> observation.observed_attachment_spec() matches Some(AttachmentState::Unattached))
            && (policy.id matches CheckId::Accelerator ==> observation.observed_attachment_spec() matches None)
            && (policy.id matches CheckId::Accelerator ==> observation.accelerator_state_spec() matches AcceleratorState::Unused)
            && (policy.id matches CheckId::FirewallEndpoint ==> observation.accelerator_state_spec() matches AcceleratorState::Unknown),
{
    let source_mask = required_source_mask_for_subject(policy.id, subject);
    let observed_attachment = match policy.id {
        CheckId::FirewallEndpoint => Some(AttachmentState::Unattached),
        CheckId::Accelerator => None,
    };
    let accelerator_traffic = match policy.id {
        CheckId::Accelerator => {
            let traffic = AcceleratorTrafficEvidence::from_validated(false, Some(false));
            proof {
                assert(traffic.state_spec() == AcceleratorState::Unused);
            }
            Some(traffic)
        }
        CheckId::FirewallEndpoint => None,
    };
    let result = ObservationEvidence::Bound(
        BoundObservation::witness(
            policy.id,
            subject,
            interval,
            source_mask,
            ScopeState::Complete,
            provenance_valid,
            observed_attachment,
            accelerator_traffic,
        ),
    );
    result
}

exec fn synthetic_price_for(
    policy: Policy,
    subject: Subject<'static>,
    interval: Interval,
    amount: i128,
    effective_start_ms: i64,
    effective_end_ms: Option<i64>,
) -> (result: PriceEvidence<'static>)
    ensures
        result matches PriceEvidence::Bound(price) && price.identity_spec(policy.id, subject)
            && price.interval_spec() == interval && price.amount_spec() == amount
            && price.quantity_scaled_spec() == 10_000_000_000 && price.rate_scaled_spec() == amount
            && price.unit_valid_spec() && price.amount_valid_spec(),
{
    let price = BoundPrice::witness(
        policy.id,
        subject,
        interval,
        amount,
        10_000_000_000,
        amount,
        true,
        true,
        effective_start_ms,
        effective_end_ms,
    );
    let result = PriceEvidence::Bound(price);
    result
}

exec fn synthetic_evidence(policy: Policy, amount: i128) -> (result: NetworkEvidence<'static>)
    ensures
        result.check_id == policy.id,
        result.subject matches Some(subject) && subject.resource_id@ == if policy.id
            == CheckId::FirewallEndpoint {
            "fw-endpoint-1"@
        } else {
            "accelerator-1"@
        } && subject.kind == policy.kind,
        result.signal matches Some(signal) && ((policy.id == CheckId::FirewallEndpoint && signal
            == Signal::Firewall(AttachmentState::Unattached)) || (policy.id == CheckId::Accelerator
            && signal == Signal::Accelerator(AcceleratorState::Unused))),
        result.interval matches Some(interval) && interval.start_ms == 0 && interval.end_ms
            == policy.lookback_ms,
        result.protection == Some(Protection::Unprotected),
        result.subject matches Some(subject) && result.observation matches Some(
            ObservationEvidence::Bound(observation),
        ) && observation.identity_spec(policy.id, subject)
            && (policy.id matches CheckId::FirewallEndpoint ==> observation.source_mask_spec() == 15)
            && (policy.id matches CheckId::Accelerator ==> observation.source_mask_spec() == 7)
            && observation.scope_spec() == ScopeState::Complete
            && observation.provenance_valid_spec(),
        result.interval matches Some(interval) && result.observation matches Some(
            ObservationEvidence::Bound(observation),
        ) && observation.interval_spec() == interval
            && (policy.id matches CheckId::FirewallEndpoint ==> observation.observed_attachment_spec() matches Some(AttachmentState::Unattached))
            && (policy.id matches CheckId::Accelerator ==> observation.accelerator_state_spec() matches AcceleratorState::Unused),
        result.subject matches Some(subject) && result.price matches Some(
            PriceEvidence::Bound(price),
        ) && price.identity_spec(policy.id, subject) && price.amount_spec() == amount
            && price.quantity_scaled_spec() == 10_000_000_000 && price.rate_scaled_spec() == amount,
        result.interval matches Some(interval) && result.price matches Some(
            PriceEvidence::Bound(price),
        ) && price.interval_spec() == interval,
{
    let subject = synthetic_subject_for(policy);
    let interval = synthetic_interval_for(policy);
    let signal = synthetic_signal_for(policy);
    let observation = synthetic_observation_for(policy, subject, interval, true);
    let price = synthetic_price_for(policy, subject, interval, amount, 0, None);
    let result = NetworkEvidence {
        check_id: policy.id,
        subject: Some(subject),
        signal: Some(signal),
        observation: Some(observation),
        interval: Some(interval),
        protection: Some(Protection::Unprotected),
        price: Some(price),
    };
    result
}

exec fn synthetic_accelerator_input(amount: i128) -> (result: NetworkEvidence<'static>)
    ensures
        result.check_id == CheckId::Accelerator,
        result.subject matches Some(subject) && subject.resource_id@ == "accelerator-1"@,
        result.signal == Some(Signal::Accelerator(AcceleratorState::Unused)),
        result.interval matches Some(interval) && interval.start_ms == 0 && interval.end_ms
            == ACCELERATOR_POLICY.lookback_ms,
        result.protection == Some(Protection::Unprotected),
        result.observation matches Some(ObservationEvidence::Bound(observation)) && observation.interval_spec().start_ms == 0
            && observation.interval_spec().end_ms == ACCELERATOR_POLICY.lookback_ms
            && (observation.accelerator_state_spec() matches AcceleratorState::Unused)
            && observation.source_mask_spec() == 7
            && observation.scope_spec() == ScopeState::Complete
            && observation.provenance_valid_spec(),
        result.subject matches Some(subject) && result.observation matches Some(
            ObservationEvidence::Bound(observation),
        ) && observation.identity_spec(CheckId::Accelerator, subject),
        result.interval matches Some(interval) && result.price matches Some(
            PriceEvidence::Bound(price),
        ) && price.interval_spec() == interval,
        result.subject matches Some(subject) && result.price matches Some(
            PriceEvidence::Bound(price),
        ) && price.identity_spec(CheckId::Accelerator, subject) && price.amount_spec() == amount
            && price.quantity_scaled_spec() == 10_000_000_000 && price.rate_scaled_spec() == amount,
{
    synthetic_evidence(ACCELERATOR_POLICY, amount)
}

exec fn detached_subject(policy: Policy) -> Subject<'static> {
    Subject {
        account: "123456789012",
        region: "us-east-1",
        resource_id: "detached-resource",
        kind: policy.kind,
        related: synthetic_related_for(policy),
    }
}

exec fn synthetic_witness_id_isolation() {
    let firewall_input = synthetic_evidence(FIREWALL_POLICY, 100);
    let accelerator_input = synthetic_accelerator_input(100);
    let firewall_result = assess(&firewall_input);
    let accelerator_result = assess(&accelerator_input);
    let firewall_decision = firewall_result.decision();
    let accelerator_decision = accelerator_result.decision();
    let firewall_core_view = firewall_result.core_view();
    let accelerator_core_view = accelerator_result.core_view();
    proof! {
        reveal(assessment_decision_spec);
        assert(firewall_core_view.0 == FIREWALL_POLICY.id);
        assert(accelerator_core_view.0 == ACCELERATOR_POLICY.id);
        assert(firewall_core_view.1.source == EvidenceState::Valid);
        assert(firewall_core_view.1.provenance == EvidenceState::Valid);
        assert(firewall_core_view.1.scope == Some(ScopeState::Complete));
        reveal(core_input_spec);
        reveal(effective_signal_spec);
        reveal(core_signal_spec);
        assert(firewall_core_view.1 == core_input_spec(firewall_input));
        assert(accelerator_core_view.1 == core_input_spec(accelerator_input));
        assert(firewall_input.interval matches Some(interval) && interval.start_ms == 0 && interval.end_ms == FIREWALL_POLICY.lookback_ms);
        assert(accelerator_input.interval matches Some(interval) && interval.start_ms == 0 && interval.end_ms == ACCELERATOR_POLICY.lookback_ms);
        assert(firewall_input.observation matches Some(ObservationEvidence::Bound(observation)) && observation.interval_spec() == Interval { start_ms: 0, end_ms: FIREWALL_POLICY.lookback_ms } && observation.observed_attachment_spec() == Some(AttachmentState::Unattached));
        assert(accelerator_input.observation matches Some(ObservationEvidence::Bound(observation)) && observation.interval_spec() == Interval { start_ms: 0, end_ms: ACCELERATOR_POLICY.lookback_ms } && observation.accelerator_state_spec() matches AcceleratorState::Unused);
        reveal(core_interval_spec);
        reveal(valid_absolute_interval_spec);
        assert(core_interval_spec(FIREWALL_POLICY, firewall_input.interval, firewall_input.observation, firewall_input.price) matches Some(core_interval) && core_interval.start_ms == 0 && core_interval.end_ms == FIREWALL_POLICY.lookback_ms);
        assert(core_interval_spec(ACCELERATOR_POLICY, accelerator_input.interval, accelerator_input.observation, accelerator_input.price) matches Some(core_interval) && core_interval.start_ms == 0 && core_interval.end_ms == ACCELERATOR_POLICY.lookback_ms);
        assert(firewall_core_view.1.interval matches Some(interval) && interval.start_ms == 0 && interval.end_ms == FIREWALL_POLICY.lookback_ms);
        assert(firewall_core_view.1.signal matches Some(signal) && signal.state == SignalState::Unattached);
        assert(accelerator_core_view.1.source == EvidenceState::Valid);
        assert(accelerator_core_view.1.provenance == EvidenceState::Valid);
        assert(accelerator_core_view.1.scope == Some(ScopeState::Complete));
        assert(accelerator_core_view.1.interval matches Some(interval) && interval.start_ms == 0 && interval.end_ms == ACCELERATOR_POLICY.lookback_ms);
        assert(accelerator_core_view.1.signal matches Some(signal) && signal.state == SignalState::Unused);
        assert(firewall_core_view.2 == assessment_decision_spec(firewall_core_view.0, firewall_core_view.1));
        assert(accelerator_core_view.2 == assessment_decision_spec(accelerator_core_view.0, accelerator_core_view.1));
        assert(firewall_decision == firewall_core_view.2);
        assert(accelerator_decision == accelerator_core_view.2);
    }
    assert(matches!(firewall_decision, CoreDecision::Priced { amount: 100 }));
    assert(matches!(accelerator_decision, CoreDecision::Priced { amount: 100 }));
    let firewall_savings = firewall_result.savings();
    let accelerator_savings = accelerator_result.savings();
    let firewall_check_id = firewall_result.check_id();
    let accelerator_check_id = accelerator_result.check_id();
    assert(firewall_check_id matches CheckId::FirewallEndpoint);
    assert(accelerator_check_id matches CheckId::Accelerator);
    match firewall_result.subject() {
        Some(subject) => {
            proof! { assert(subject.account@ == "123456789012"@); }
            proof! { assert(subject.region@ == "us-east-1"@); }
            proof! { assert(subject.resource_id@ == "fw-endpoint-1"@); }
            assert(matches!(subject.kind, NetworkKind::FirewallEndpoint));
            match subject.related.firewall_id {
                Some(value) => proof! { assert(value@ == "firewall-1"@) },
                None => assert(false),
            }
            match subject.related.vpc_endpoint_id {
                Some(value) => proof! { assert(value@ == "vpce-1"@) },
                None => assert(false),
            }
            assert(matches!(subject.related.listener_id, None));
            assert(matches!(subject.related.endpoint_group_id, None));
        },
        None => assert(false),
    }
    match accelerator_result.subject() {
        Some(subject) => {
            proof! { assert(subject.account@ == "123456789012"@); }
            proof! { assert(subject.region@ == "us-east-1"@); }
            proof! { assert(subject.resource_id@ == "accelerator-1"@); }
            assert(matches!(subject.kind, NetworkKind::Accelerator));
            assert(matches!(subject.related.firewall_id, None));
            assert(matches!(subject.related.vpc_endpoint_id, None));
            assert(matches!(subject.related.listener_id, None));
            assert(matches!(subject.related.endpoint_group_id, None));
        },
        None => assert(false),
    }
    assert(match firewall_decision {
        CoreDecision::Priced { amount } if amount == 100 => true,
        _ => false,
    });
    assert(match accelerator_decision {
        CoreDecision::Priced { amount } if amount == 100 => true,
        _ => false,
    });
    match firewall_result.component() {
        Some(component) => {
            let component_check_id = component.check_id();
            assert(matches!(component_check_id, CheckId::FirewallEndpoint));
            let component_amount = component.amount();
            assert(component_amount == 100);
            let subject = component.subject();
            proof! { assert(subject.account@ == "123456789012"@); }
            proof! { assert(subject.region@ == "us-east-1"@); }
            proof! { assert(subject.resource_id@ == "fw-endpoint-1"@); }
            assert(matches!(subject.kind, NetworkKind::FirewallEndpoint));
        },
        None => assert(false),
    }
    match accelerator_result.component() {
        Some(component) => {
            let component_check_id = component.check_id();
            assert(matches!(component_check_id, CheckId::Accelerator));
            let component_amount = component.amount();
            assert(component_amount == 100);
            let subject = component.subject();
            proof! { assert(subject.account@ == "123456789012"@); }
            proof! { assert(subject.region@ == "us-east-1"@); }
            proof! { assert(subject.resource_id@ == "accelerator-1"@); }
            assert(matches!(subject.kind, NetworkKind::Accelerator));
        },
        None => assert(false),
    }
    assert(match firewall_savings {
        Some(100) => true,
        _ => false,
    });
    assert(match accelerator_savings {
        Some(100) => true,
        _ => false,
    });

    let mut wrong_firewall = synthetic_evidence(FIREWALL_POLICY, 100);
    wrong_firewall.check_id = CheckId::Accelerator;
    let mut wrong_accelerator = synthetic_evidence(ACCELERATOR_POLICY, 100);
    wrong_accelerator.check_id = CheckId::FirewallEndpoint;
    let wrong_firewall_assessment = assess(&wrong_firewall);
    let wrong_accelerator_assessment = assess(&wrong_accelerator);
    let wrong_firewall_decision = wrong_firewall_assessment.decision();
    let wrong_accelerator_decision = wrong_accelerator_assessment.decision();
    let wrong_firewall_savings = wrong_firewall_assessment.savings();
    let wrong_accelerator_savings = wrong_accelerator_assessment.savings();
    assert(match wrong_firewall_decision {
        CoreDecision::NoMatch(NoMatchReason::IneligibleKind) => true,
        _ => false,
    });
    assert(match wrong_accelerator_decision {
        CoreDecision::NoMatch(NoMatchReason::IneligibleKind) => true,
        _ => false,
    });
    assert(match wrong_firewall_savings {
        None => true,
        _ => false,
    });
    assert(match wrong_accelerator_savings {
        None => true,
        _ => false,
    });
}

exec fn synthetic_witness_threshold_either_side_symbolic(amount: i128)
    requires
        amount >= 0,
{
    let firewall_input = synthetic_evidence(FIREWALL_POLICY, amount);
    let accelerator_input = synthetic_accelerator_input(amount);
    let firewall = assess(&firewall_input);
    let accelerator = assess(&accelerator_input);
    let firewall_decision = firewall.decision();
    let accelerator_decision = accelerator.decision();
    let firewall_savings = firewall.savings();
    let accelerator_savings = accelerator.savings();
    assert(match firewall_decision {
        CoreDecision::Priced { amount: value } => value == amount,
        _ => false,
    } == (amount >= 100));
    assert(match firewall_decision {
        CoreDecision::BelowThreshold { amount: value } => value == amount,
        _ => false,
    } == (amount > 0 && amount < 100));
    assert(match firewall_decision {
        CoreDecision::CredibleZero => true,
        _ => false,
    } == (amount == 0));
    assert(match accelerator_decision {
        CoreDecision::Priced { amount: value } => value == amount,
        _ => false,
    } == (amount >= 100));
    assert(match accelerator_decision {
        CoreDecision::BelowThreshold { amount: value } => value == amount,
        _ => false,
    } == (amount > 0 && amount < 100));
    assert(match accelerator_decision {
        CoreDecision::CredibleZero => true,
        _ => false,
    } == (amount == 0));
    assert(match firewall_savings {
        Some(value) => value == amount,
        None => false,
    } == (amount >= 100));
    assert(match accelerator_savings {
        Some(value) => value == amount,
        None => false,
    } == (amount >= 100));
}

exec fn synthetic_witness_missing_required_fields() {
    let mut missing_subject = synthetic_evidence(FIREWALL_POLICY, 100);
    missing_subject.subject = None;
    let missing_subject_result = assess(&missing_subject);
    let missing_subject_decision = missing_subject_result.decision();
    assert(matches!(
        missing_subject_decision,
        CoreDecision::NotAssessed(NotAssessedReason::MissingSubject),
    ));
    let missing_subject_savings = missing_subject_result.savings();
    assert(matches!(missing_subject_savings, None));

    let mut missing_interval = synthetic_evidence(FIREWALL_POLICY, 100);
    missing_interval.interval = None;
    let missing_interval_result = assess(&missing_interval);
    let missing_interval_decision = missing_interval_result.decision();
    assert(matches!(
        missing_interval_decision,
        CoreDecision::NotAssessed(NotAssessedReason::MissingInterval),
    ));
    let missing_interval_savings = missing_interval_result.savings();
    assert(matches!(missing_interval_savings, None));

    let mut missing_scope = synthetic_evidence(ACCELERATOR_POLICY, 100);
    missing_scope.observation = Some(
        ObservationEvidence::Rejected(ObservationRejection::MissingScope),
    );
    let missing_scope_result = assess(&missing_scope);
    let missing_scope_decision = missing_scope_result.decision();
    assert(matches!(
        missing_scope_decision,
        CoreDecision::NotAssessed(NotAssessedReason::MissingDependencyScope),
    ));
    let missing_scope_savings = missing_scope_result.savings();
    assert(matches!(missing_scope_savings, None));

    let mut missing_quantity = synthetic_evidence(ACCELERATOR_POLICY, 100);
    missing_quantity.price = Some(PriceEvidence::MissingQuantity);
    let missing_quantity_result = assess(&missing_quantity);
    let missing_quantity_decision = missing_quantity_result.decision();
    assert(matches!(
        missing_quantity_decision,
        CoreDecision::NotAssessed(NotAssessedReason::MissingQuantity),
    ));
    let missing_quantity_savings = missing_quantity_result.savings();
    assert(matches!(missing_quantity_savings, None));

    let mut missing_price = synthetic_evidence(ACCELERATOR_POLICY, 100);
    missing_price.price = Some(PriceEvidence::MissingPrice);
    let missing_price_result = assess(&missing_price);
    let missing_price_decision = missing_price_result.decision();
    assert(matches!(
        missing_price_decision,
        CoreDecision::NotAssessed(NotAssessedReason::MissingPrice),
    ));
    let missing_price_savings = missing_price_result.savings();
    assert(matches!(missing_price_savings, None));

    let mut missing_protection = synthetic_evidence(FIREWALL_POLICY, 100);
    missing_protection.protection = None;
    let missing_protection_result = assess(&missing_protection);
    let missing_protection_decision = missing_protection_result.decision();
    assert(matches!(
        missing_protection_decision,
        CoreDecision::NotAssessed(NotAssessedReason::MissingProtection),
    ));
    let missing_protection_savings = missing_protection_result.savings();
    assert(matches!(missing_protection_savings, None));
}

exec fn synthetic_witness_detached_records_reject() {
    let policy = FIREWALL_POLICY;
    let original = synthetic_evidence(policy, 100);
    let detached = detached_subject(policy);
    let interval = synthetic_interval_for(policy);

    let mut detached_observation = original;
    detached_observation.subject = Some(detached);
    let detached_observation_result = assess(&detached_observation);
    let detached_observation_decision = detached_observation_result.decision();
    assert(matches!(
        detached_observation_decision,
        CoreDecision::NotAssessed(NotAssessedReason::InvalidProvenance),
    ));
    let detached_observation_savings = detached_observation_result.savings();
    assert(matches!(detached_observation_savings, None));

    let mut detached_price = original;
    detached_price.subject = Some(detached);
    detached_price.observation = Some(synthetic_observation_for(policy, detached, interval, true));
    let detached_price_result = assess(&detached_price);
    let detached_price_decision = detached_price_result.decision();
    assert(matches!(
        detached_price_decision,
        CoreDecision::NotAssessed(NotAssessedReason::InvalidPrice),
    ));
    let detached_price_savings = detached_price_result.savings();
    assert(matches!(detached_price_savings, None));
}

exec fn synthetic_witness_provenance_rejects_invalid() {
    let policy = FIREWALL_POLICY;
    let subject = synthetic_subject_for(policy);
    let interval = synthetic_interval_for(policy);
    let mut wrong_source = synthetic_evidence(policy, 100);
    wrong_source.observation = Some(
        ObservationEvidence::Bound(
            BoundObservation::witness(
                policy.id,
                subject,
                interval,
                required_source_mask(policy.id) ^ 1,
                ScopeState::Complete,
                true,
                Some(AttachmentState::Unattached),
                None,
            ),
        ),
    );
    let wrong_source_result = assess(&wrong_source);
    let wrong_source_decision = wrong_source_result.decision();
    assert(matches!(
        wrong_source_decision,
        CoreDecision::NotAssessed(NotAssessedReason::InvalidSource),
    ));
    let wrong_source_savings = wrong_source_result.savings();
    assert(matches!(wrong_source_savings, None));

    let mut missing = synthetic_evidence(policy, 100);
    missing.observation = Some(ObservationEvidence::MissingProvenance);
    let missing_result = assess(&missing);
    let missing_decision = missing_result.decision();
    assert(matches!(
        missing_decision,
        CoreDecision::NotAssessed(NotAssessedReason::MissingProvenance),
    ));
    let missing_savings = missing_result.savings();
    assert(matches!(missing_savings, None));

    let mut forged = synthetic_evidence(policy, 100);
    forged.observation = Some(synthetic_observation_for(policy, subject, interval, false));
    let forged_result = assess(&forged);
    let forged_decision = forged_result.decision();
    assert(matches!(
        forged_decision,
        CoreDecision::NotAssessed(NotAssessedReason::InvalidProvenance),
    ));
    let forged_savings = forged_result.savings();
    assert(matches!(forged_savings, None));
}

exec fn synthetic_witness_stale_rate_dates_reject() {
    let policy = FIREWALL_POLICY;
    let subject = synthetic_subject_for(policy);
    let interval = synthetic_interval_for(policy);
    let mut starts_late = synthetic_evidence(policy, 100);
    starts_late.price = Some(synthetic_price_for(policy, subject, interval, 100, 1, None));
    let starts_late_result = assess(&starts_late);
    let starts_late_decision = starts_late_result.decision();
    assert(matches!(
        starts_late_decision,
        CoreDecision::NotAssessed(NotAssessedReason::InvalidPrice),
    ));
    let starts_late_component = starts_late_result.component();
    assert(matches!(starts_late_component, None));
    let starts_late_savings = starts_late_result.savings();
    assert(matches!(starts_late_savings, None));

    let mut ends_early = synthetic_evidence(policy, 100);
    ends_early.price = Some(
        synthetic_price_for(policy, subject, interval, 100, 0, Some(interval.end_ms - 1)),
    );
    let ends_early_result = assess(&ends_early);
    let ends_early_decision = ends_early_result.decision();
    assert(matches!(
        ends_early_decision,
        CoreDecision::NotAssessed(NotAssessedReason::InvalidPrice),
    ));
    let ends_early_component = ends_early_result.component();
    let ends_early_savings = ends_early_result.savings();
    assert(matches!(ends_early_component, None));
    assert(matches!(ends_early_savings, None));
}

exec fn synthetic_witness_absolute_interval_rejects() {
    let mut changed = synthetic_evidence(FIREWALL_POLICY, 100);
    changed.interval = Some(Interval { start_ms: 0, end_ms: FIREWALL_POLICY.lookback_ms + 1 });
    let changed_result = assess(&changed);
    let changed_decision = changed_result.decision();
    assert(matches!(
        changed_decision,
        CoreDecision::NotAssessed(NotAssessedReason::InvalidInterval),
    ));
    let changed_savings = changed_result.savings();
    assert(matches!(changed_savings, None));
}

exec fn synthetic_witness_accelerator_inventory_input() {
    let mut empty = synthetic_evidence(ACCELERATOR_POLICY, 100);
    empty.observation = Some(ObservationEvidence::Rejected(ObservationRejection::MissingScope));
    let empty_result = assess(&empty);
    let empty_decision = empty_result.decision();
    assert(matches!(
        empty_decision,
        CoreDecision::NotAssessed(NotAssessedReason::MissingDependencyScope),
    ));
    let empty_savings = empty_result.savings();
    assert(matches!(empty_savings, None));

    let present = synthetic_accelerator_input(100);
    let present_result = assess(&present);
    let present_decision = present_result.decision();
    assert(matches!(
        present_decision,
        CoreDecision::Priced { amount: 100 },
    ));
    let present_savings = present_result.savings();
    assert(matches!(present_savings, Some(100)));
    let present_check_id = present_result.check_id();
    assert(matches!(present_check_id, CheckId::Accelerator));
    match present_result.subject() {
        Some(subject) => {
            proof! { assert(subject.resource_id@ == "accelerator-1"@); }
            assert(matches!(subject.kind, NetworkKind::Accelerator));
        },
        None => assert(false),
    }
    match present_result.component() {
        Some(component) => {
            let component_check_id = component.check_id();
            assert(matches!(component_check_id, CheckId::Accelerator));
            let component_amount = component.amount();
            assert(component_amount == 100);
            let subject = component.subject();
            proof! { assert(subject.resource_id@ == "accelerator-1"@); }
            assert(matches!(subject.kind, NetworkKind::Accelerator));
        },
        None => assert(false),
    }

    let listener_only = synthetic_evidence(ACCELERATOR_POLICY, 100);
    let listener_only_result = assess(&listener_only);
    let listener_only_decision = listener_only_result.decision();
    assert(matches!(
        listener_only_decision,
        CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal),
    ));
    let listener_only_savings = listener_only_result.savings();
    assert(matches!(listener_only_savings, None));
}

exec fn synthetic_witness_counterexample_guidance_and_recovery() {
    let valid = synthetic_accelerator_input(100);
    let valid_result = assess(&valid);
    let valid_decision = valid_result.decision();
    assert(matches!(valid_decision, CoreDecision::Priced { amount: 100 }));
    let valid_savings = valid_result.savings();
    assert(matches!(valid_savings, Some(100)));
    let mut rejected = valid;
    rejected.observation = Some(ObservationEvidence::Rejected(ObservationRejection::MissingScope));
    let rejected_result = assess(&rejected);
    let rejected_decision = rejected_result.decision();
    assert(matches!(
        rejected_decision,
        CoreDecision::NotAssessed(NotAssessedReason::MissingDependencyScope),
    ));
    let rejected_component = rejected_result.component();
    assert(matches!(rejected_component, None));
    let rejected_savings = rejected_result.savings();
    assert(matches!(rejected_savings, None));
    let recovered_result = assess(&valid);
    let recovered_decision = recovered_result.decision();
    assert(matches!(recovered_decision, CoreDecision::Priced { amount: 100 }));
    let recovered_savings = recovered_result.savings();
    assert(matches!(recovered_savings, Some(100)));
    let mut caller_claimed_unattached = valid;
    caller_claimed_unattached.signal = Some(Signal::Firewall(AttachmentState::Unattached));
    let caller_claimed_unattached_result = assess(&caller_claimed_unattached);
    let caller_claimed_unattached_decision = caller_claimed_unattached_result.decision();
    assert(matches!(
        caller_claimed_unattached_decision,
        CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal),
    ));
    let mut caller_claimed_attached = valid;
    caller_claimed_attached.signal = Some(Signal::Firewall(AttachmentState::Attached));
    let caller_claimed_attached_result = assess(&caller_claimed_attached);
    let caller_claimed_attached_decision = caller_claimed_attached_result.decision();
    assert(matches!(
        caller_claimed_attached_decision,
        CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal),
    ));
    let caller_claimed_attached_component = caller_claimed_attached_result.component();
    let caller_claimed_attached_savings = caller_claimed_attached_result.savings();
    assert(matches!(caller_claimed_attached_component, None));
    assert(matches!(caller_claimed_attached_savings, None));

    let mut protected = valid;
    protected.protection = Some(Protection::Protected);
    let protected_result = assess(&protected);
    let protected_decision = protected_result.decision();
    assert(matches!(protected_decision, CoreDecision::Priced { amount: 100 }));
    let protected_guidance = protected_result.cleanup_guidance();
    assert(matches!(protected_guidance, CleanupGuidance::Blocked(ProtectionBlock::Protected)));
    let mut retained = valid;
    retained.protection = Some(Protection::Retained);
    let retained_result = assess(&retained);
    let retained_decision = retained_result.decision();
    assert(matches!(retained_decision, CoreDecision::Priced { amount: 100 }));
    let retained_guidance = retained_result.cleanup_guidance();
    assert(matches!(retained_guidance, CleanupGuidance::Blocked(ProtectionBlock::Retained)));
    let mut unknown = valid;
    unknown.protection = Some(Protection::Unknown);
    let unknown_result = assess(&unknown);
    let unknown_decision = unknown_result.decision();
    assert(matches!(
        unknown_decision,
        CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal),
    ));
    let unknown_savings = unknown_result.savings();
    assert(matches!(unknown_savings, None));
}

exec fn main() {
}

}
