#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/waste/wnetwork04.rs"]
mod wnetwork04;

#[cfg(inventory_verus)]
use vstd::prelude::*;
use wnetwork04::*;

verus! {

/// Proof-only constructors model records that the production constructors
/// have already bound.  No raw rate, quantity, or provenance string is
/// accepted by the public consumer.
fn related_for(policy: Policy) -> RelatedResources<'static> {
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
            listener_id: None,
            endpoint_group_id: None,
        },
    }
}

fn subject_for(policy: Policy) -> Subject<'static> {
    Subject {
        account: "123456789012",
        region: "us-east-1",
        resource_id: match policy.id {
            CheckId::FirewallEndpoint => "fw-endpoint-1",
            CheckId::Accelerator => "accelerator-1",
        },
        kind: policy.kind,
        related: related_for(policy),
    }
}

fn interval_for(policy: Policy) -> Interval {
    Interval { start_ms: 0, end_ms: policy.lookback_ms }
}

fn signal_for(policy: Policy) -> Signal {
    match policy.id {
        CheckId::FirewallEndpoint => Signal::Firewall(AttachmentState::Unattached),
        CheckId::Accelerator => Signal::Accelerator(AcceleratorState::Unused),
    }
}

fn observation_for(
    policy: Policy,
    subject: Subject<'static>,
    interval: Interval,
    provenance_valid: bool,
) -> ObservationEvidence<'static> {
    ObservationEvidence::Bound(
        BoundObservation::witness(
            policy.id,
            subject,
            interval,
            required_source_mask_for_subject(policy.id, subject),
            ScopeState::Complete,
            provenance_valid,
            if policy.id == CheckId::FirewallEndpoint {
                Some(AttachmentState::Unattached)
            } else {
                None
            },
        ),
    )
}

fn price_for(
    policy: Policy,
    subject: Subject<'static>,
    interval: Interval,
    amount: i128,
    effective_start_ms: i64,
    effective_end_ms: Option<i64>,
) -> PriceEvidence<'static> {
    PriceEvidence::Bound(
        BoundPrice::witness(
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
        ),
    )
}

fn evidence(policy: Policy, amount: i128) -> NetworkEvidence<'static> {
    let subject = subject_for(policy);
    let interval = interval_for(policy);
    NetworkEvidence {
        check_id: policy.id,
        subject: Some(subject),
        signal: Some(signal_for(policy)),
        observation: Some(observation_for(policy, subject, interval, true)),
        interval: Some(interval),
        protection: Some(Protection::Unprotected),
        price: Some(price_for(policy, subject, interval, amount, 0, None)),
    }
}

fn detached_subject(policy: Policy) -> Subject<'static> {
    Subject {
        account: "123456789012",
        region: "us-east-1",
        resource_id: "detached-resource",
        kind: policy.kind,
        related: related_for(policy),
    }
}

/// Both deployed examples publish only through assess and only for their
/// own check ID.  Changing the ID cannot reuse the bound observation/price.
fn witness_public_id_isolation() {
    let firewall = assess(&evidence(FIREWALL_POLICY, 100));
    let accelerator = assess(&evidence(ACCELERATOR_POLICY, 100));
    assert(firewall.decision() == (CoreDecision::Priced { amount: 100 }));
    assert(accelerator.decision() == (CoreDecision::Priced { amount: 100 }));
    assert(firewall.savings() == Some(100));
    assert(accelerator.savings() == Some(100));

    let mut wrong_firewall = evidence(FIREWALL_POLICY, 100);
    wrong_firewall.check_id = CheckId::Accelerator;
    let mut wrong_accelerator = evidence(ACCELERATOR_POLICY, 100);
    wrong_accelerator.check_id = CheckId::FirewallEndpoint;
    assert(assess(&wrong_firewall).decision() == CoreDecision::NoMatch(
        NoMatchReason::IneligibleKind,
    ));
    assert(assess(&wrong_accelerator).decision() == CoreDecision::NoMatch(
        NoMatchReason::IneligibleKind,
    ));
    assert(assess(&wrong_firewall).savings() == None);
    assert(assess(&wrong_accelerator).savings() == None);
}

/// The public threshold and zero decisions retain their exact meanings;
/// below-threshold and zero components never become positive savings.
fn witness_public_threshold_either_side_symbolic(amount: i128)
    requires
        amount >= 0,
{
    let firewall = assess(&evidence(FIREWALL_POLICY, amount));
    let accelerator = assess(&evidence(ACCELERATOR_POLICY, amount));
    assert((firewall.decision() == (CoreDecision::Priced { amount })) == (amount >= 100));
    assert((accelerator.decision() == (CoreDecision::Priced { amount })) == (amount >= 100));
    assert((firewall.decision() == (CoreDecision::BelowThreshold { amount })) == (amount > 0
        && amount < 100));
    assert((accelerator.decision() == (CoreDecision::BelowThreshold { amount })) == (amount > 0
        && amount < 100));
    assert((firewall.decision() == CoreDecision::CredibleZero) == (amount == 0));
    assert((accelerator.decision() == CoreDecision::CredibleZero) == (amount == 0));
    assert((firewall.savings() == Some(amount)) == (amount >= 100));
    assert((accelerator.savings() == Some(amount)) == (amount >= 100));
}

/// Missing identity, interval, scope, quantity, price, and protection are
/// unknowns, never credible zero or publishable savings.
fn witness_public_missing_required_fields() {
    let mut missing_subject = evidence(FIREWALL_POLICY, 100);
    missing_subject.subject = None;
    assert(assess(&missing_subject).decision() == CoreDecision::NotAssessed(
        NotAssessedReason::MissingSubject,
    ));
    assert(assess(&missing_subject).savings() == None);

    let mut missing_interval = evidence(FIREWALL_POLICY, 100);
    missing_interval.interval = None;
    assert(assess(&missing_interval).decision() == CoreDecision::NotAssessed(
        NotAssessedReason::MissingInterval,
    ));
    assert(assess(&missing_interval).savings() == None);

    let mut missing_scope = evidence(ACCELERATOR_POLICY, 100);
    missing_scope.observation = Some(
        ObservationEvidence::Rejected(ObservationRejection::MissingScope),
    );
    assert(assess(&missing_scope).decision() == CoreDecision::NotAssessed(
        NotAssessedReason::MissingDependencyScope,
    ));
    assert(assess(&missing_scope).savings() == None);

    let mut missing_quantity = evidence(ACCELERATOR_POLICY, 100);
    missing_quantity.price = Some(PriceEvidence::MissingQuantity);
    assert(assess(&missing_quantity).decision() == CoreDecision::NotAssessed(
        NotAssessedReason::MissingQuantity,
    ));
    assert(assess(&missing_quantity).savings() == None);

    let mut missing_price = evidence(ACCELERATOR_POLICY, 100);
    missing_price.price = Some(PriceEvidence::MissingPrice);
    assert(assess(&missing_price).decision() == CoreDecision::NotAssessed(
        NotAssessedReason::MissingPrice,
    ));
    assert(assess(&missing_price).savings() == None);

    let mut missing_protection = evidence(FIREWALL_POLICY, 100);
    missing_protection.protection = None;
    assert(assess(&missing_protection).decision() == CoreDecision::NotAssessed(
        NotAssessedReason::MissingProtection,
    ));
    assert(assess(&missing_protection).savings() == None);
}

/// A detached subject cannot inherit another resource's observation or
/// price.  Even with a fresh observation for the detached subject, the old
/// price remains invalid because its identity is bound to the old resource.
fn witness_public_detached_records_reject() {
    let policy = FIREWALL_POLICY;
    let original = evidence(policy, 100);
    let detached = detached_subject(policy);
    let interval = interval_for(policy);

    let mut detached_observation = original;
    detached_observation.subject = Some(detached);
    assert(assess(&detached_observation).decision() == CoreDecision::NotAssessed(
        NotAssessedReason::InvalidProvenance,
    ));
    assert(assess(&detached_observation).savings() == None);

    let mut detached_price = original;
    detached_price.subject = Some(detached);
    detached_price.observation = Some(observation_for(policy, detached, interval, true));
    assert(assess(&detached_price).decision() == CoreDecision::NotAssessed(
        NotAssessedReason::InvalidPrice,
    ));
    assert(assess(&detached_price).savings() == None);
}

/// Missing and forged provenance are distinct unknowns.  A bound record
/// with invalid provenance cannot publish even when all other fields pass.
fn witness_public_provenance_is_genuine() {
    let policy = FIREWALL_POLICY;
    let subject = subject_for(policy);
    let interval = interval_for(policy);
    let mut wrong_source = evidence(policy, 100);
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
            ),
        ),
    );
    assert(assess(&wrong_source).decision() == CoreDecision::NotAssessed(
        NotAssessedReason::InvalidSource,
    ));
    assert(assess(&wrong_source).savings() == None);

    let mut missing = evidence(policy, 100);
    missing.observation = Some(ObservationEvidence::MissingProvenance);
    assert(assess(&missing).decision() == CoreDecision::NotAssessed(
        NotAssessedReason::MissingProvenance,
    ));
    assert(assess(&missing).savings() == None);

    let mut forged = evidence(policy, 100);
    forged.observation = Some(observation_for(policy, subject, interval, false));
    assert(assess(&forged).decision() == CoreDecision::NotAssessed(
        NotAssessedReason::InvalidProvenance,
    ));
    assert(assess(&forged).savings() == None);
}

/// Effective dates are absolute evidence, not a caller-selectable label.
/// Both a rate beginning after usage and one ending before usage ends are
/// rejected by assess, with no component or savings.
fn witness_public_stale_rate_dates_reject() {
    let policy = FIREWALL_POLICY;
    let subject = subject_for(policy);
    let interval = interval_for(policy);
    let mut starts_late = evidence(policy, 100);
    starts_late.price = Some(price_for(policy, subject, interval, 100, 1, None));
    assert(assess(&starts_late).decision() == CoreDecision::NotAssessed(
        NotAssessedReason::InvalidPrice,
    ));
    assert(assess(&starts_late).component().is_none());
    assert(assess(&starts_late).savings() == None);

    let mut ends_early = evidence(policy, 100);
    ends_early.price = Some(
        price_for(policy, subject, interval, 100, 0, Some(interval.end_ms - 1)),
    );
    assert(assess(&ends_early).decision() == CoreDecision::NotAssessed(
        NotAssessedReason::InvalidPrice,
    ));
    assert(assess(&ends_early).component().is_none());
    assert(assess(&ends_early).savings() == None);
}

/// Changing the absolute interval invalidates the bound observation/price
/// join rather than merely relabeling the same evidence.
fn witness_public_absolute_interval_rejects() {
    let mut changed = evidence(FIREWALL_POLICY, 100);
    changed.interval = Some(Interval { start_ms: 0, end_ms: FIREWALL_POLICY.lookback_ms + 1 });
    assert(assess(&changed).decision() == CoreDecision::NotAssessed(
        NotAssessedReason::InvalidInterval,
    ));
    assert(assess(&changed).savings() == None);
}

/// Complete empty child inventories need no child IDs, while a complete
/// present path is an active counterexample even if the caller says Unused.
fn witness_public_accelerator_inventory_path() {
    let empty = evidence(ACCELERATOR_POLICY, 100);
    assert(assess(&empty).decision() == (CoreDecision::Priced { amount: 100 }));

    let mut present = empty;
    let mut subject = subject_for(ACCELERATOR_POLICY);
    subject.related.listener_id = Some("listener-1");
    subject.related.endpoint_group_id = Some("endpoint-group-1");
    present.subject = Some(subject);
    present.observation = Some(
        observation_for(ACCELERATOR_POLICY, subject, interval_for(ACCELERATOR_POLICY), true),
    );
    present.price = Some(
        price_for(ACCELERATOR_POLICY, subject, interval_for(ACCELERATOR_POLICY), 100, 0, None),
    );
    assert(assess(&present).decision() == CoreDecision::NoMatch(
        NoMatchReason::ActiveCounterexample,
    ));
    assert(assess(&present).savings() == None);
}

/// Active counterexamples and protection states retain their distinct
/// public outcomes; a later valid call is a fresh recovery.
fn witness_public_counterexample_guidance_and_recovery() {
    let valid = evidence(FIREWALL_POLICY, 100);
    assert(assess(&valid).savings() == Some(100));
    let mut inventory_attached = valid;
    inventory_attached.observation = Some(
        ObservationEvidence::Bound(
            BoundObservation::witness(
                FIREWALL_POLICY.id,
                subject_for(FIREWALL_POLICY),
                interval_for(FIREWALL_POLICY),
                required_source_mask(FIREWALL_POLICY.id),
                ScopeState::Complete,
                true,
                Some(AttachmentState::Attached),
            ),
        ),
    );
    assert(inventory_attached.signal == Some(Signal::Firewall(AttachmentState::Unattached)));
    assert(assess(&inventory_attached).decision() == CoreDecision::NoMatch(
        NoMatchReason::ActiveCounterexample,
    ));
    assert(assess(&inventory_attached).component().is_none());
    assert(assess(&inventory_attached).savings() == None);
    assert(assess(&inventory_attached).cleanup_guidance() == CleanupGuidance::Withheld);

    let mut missing_associations = valid;
    missing_associations.observation = Some(
        ObservationEvidence::Bound(
            BoundObservation::witness(
                FIREWALL_POLICY.id,
                subject_for(FIREWALL_POLICY),
                interval_for(FIREWALL_POLICY),
                required_source_mask(FIREWALL_POLICY.id),
                ScopeState::Complete,
                true,
                None,
            ),
        ),
    );
    assert(assess(&missing_associations).decision() == CoreDecision::NotAssessed(
        NotAssessedReason::UnknownSignal,
    ));
    assert(assess(&missing_associations).component().is_none());
    assert(assess(&missing_associations).savings() == None);

    let mut active = valid;
    active.signal = Some(Signal::Firewall(AttachmentState::Attached));
    assert(assess(&active).decision() == CoreDecision::NoMatch(
        NoMatchReason::ActiveCounterexample,
    ));
    assert(assess(&active).savings() == None);
    assert(assess(&valid).savings() == Some(100));

    let mut protected = valid;
    protected.protection = Some(Protection::Protected);
    assert(assess(&protected).decision() == (CoreDecision::Priced { amount: 100 }));
    assert(assess(&protected).cleanup_guidance() == CleanupGuidance::Blocked(
        ProtectionBlock::Protected,
    ));
    let mut retained = valid;
    retained.protection = Some(Protection::Retained);
    assert(assess(&retained).cleanup_guidance() == CleanupGuidance::Blocked(
        ProtectionBlock::Retained,
    ));
    let mut unknown = valid;
    unknown.protection = Some(Protection::Unknown);
    assert(assess(&unknown).decision() == CoreDecision::NotAssessed(
        NotAssessedReason::UnknownProtection,
    ));
    assert(assess(&unknown).savings() == None);
}

fn main() {
}

} // verus!
