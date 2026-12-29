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
use std::time::{SystemTime, UNIX_EPOCH};

use inventory_assessment::evidence::fact::EvidenceReference;
use inventory_assessment::waste::wbalancing03::{
    AwsSource, CheckId, Decision, DependencyScope, Evidence, Interval, LOOKBACK_MS, Listing,
    NoMatchReason, Protection, Provenance, PublicationContext, PublicationError, Request,
    ResourceKind, Signal, Subject, Unit, UnknownReason, UnpricedReason, account_identity, consume,
    consume_and_publish, consume_batch_and_publish, region_id, resource_identity,
};

const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const RESOURCE: &str = "lb-0abc123";
const EVIDENCE_BYTES: [u8; 32] = [73; 32];

fn evidence_reference() -> EvidenceReference {
    EvidenceReference::from_bytes(EVIDENCE_BYTES)
}

fn context() -> PublicationContext<'static> {
    PublicationContext {
        account: ACCOUNT,
        region: REGION,
        resource_id: RESOURCE,
        evidence_reference: evidence_reference(),
    }
}

fn interval() -> Interval {
    let end_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| u64::try_from(elapsed.as_millis()).ok())
        .unwrap_or(LOOKBACK_MS);
    Interval {
        start_ms: end_ms.saturating_sub(LOOKBACK_MS),
        end_ms,
        complete: true,
    }
}

fn clean_listing() -> Option<Listing> {
    Some(Listing {
        count: 0,
        complete: true,
    })
}

fn request(check: CheckId) -> Request {
    let (kind, id, source, unit, signal) = match check {
        CheckId::UnattachedTargetGroup => (
            ResourceKind::TargetGroup,
            101,
            AwsSource::Elbv2DescribeTargetGroups,
            Unit::TargetGroupHours,
            Signal::TargetGroup {
                listeners: clean_listing(),
                rules: clean_listing(),
                asgs: clean_listing(),
            },
        ),
        CheckId::UnusedCapacityReservation => (
            ResourceKind::LoadBalancer,
            201,
            AwsSource::Elbv2DescribeLoadBalancers,
            Unit::LoadBalancerHours,
            Signal::LoadBalancer {
                reserved_units: Some(1),
                billed_reserved_hours: Some(10_000_000_000),
                attached_targets: Some(0),
                availability_reserve_units: Some(0),
            },
        ),
    };
    Request {
        check,
        evidence: Evidence {
            subject: Some(Subject {
                kind,
                id,
                scope: 77,
                account: account_identity(ACCOUNT),
                resource: resource_identity(RESOURCE),
                region: region_id(REGION),
            }),
            interval: Some(interval()),
            source: Some(source),
            unit: Some(unit),
            provenance: Some(Provenance::AwsApi(41)),
            evidence_reference: EVIDENCE_BYTES,
            dependency_scope: Some(DependencyScope {
                scope: 77,
                complete: true,
            }),
            signal: Some(signal),
            protection: Protection::None,
        },
    }
}

#[test]
fn unpriced_checks_are_never_published() {
    let target = consume(
        request(CheckId::UnattachedTargetGroup),
        Err(UnpricedReason::MissingRate),
    )
    .decision;
    assert_eq!(target, Decision::Unpriced(UnpricedReason::FreeResource));
    let balancer = consume(
        request(CheckId::UnusedCapacityReservation),
        Err(UnpricedReason::MissingRate),
    )
    .decision;
    assert_eq!(balancer, Decision::Unpriced(UnpricedReason::MissingRate));

    let refused = consume_and_publish(
        request(CheckId::UnusedCapacityReservation),
        Err(UnpricedReason::MissingRate),
        ACCOUNT,
        REGION,
        RESOURCE,
        evidence_reference(),
    );
    assert!(matches!(refused, Err(PublicationError::NotPriced)));
}

#[test]
fn identical_batch_rows_collapse_without_publishing() -> Result<(), Box<dyn Error>> {
    let requests = [
        request(CheckId::UnattachedTargetGroup),
        request(CheckId::UnusedCapacityReservation),
        request(CheckId::UnattachedTargetGroup),
        request(CheckId::UnusedCapacityReservation),
    ];
    let prices = [Err(UnpricedReason::MissingRate); 4];
    let contexts = [context(), context(), context(), context()];
    let batch = consume_batch_and_publish(&requests, &prices, &contexts)?;
    assert_eq!(batch.assessments.len(), 2);
    assert!(batch.publications.is_empty());
    Ok(())
}

#[test]
fn active_target_group_reference_is_a_counterexample_not_a_saving() {
    let mut target = request(CheckId::UnattachedTargetGroup);
    target.evidence.signal = Some(Signal::TargetGroup {
        listeners: Some(Listing {
            count: 1,
            complete: true,
        }),
        rules: clean_listing(),
        asgs: clean_listing(),
    });
    assert_eq!(
        consume(target, Err(UnpricedReason::MissingRate)).decision,
        Decision::NoMatch(NoMatchReason::ActiveCounterexample)
    );
}

#[test]
fn missing_signals_remain_unknown_for_both_checks() {
    let mut target = request(CheckId::UnattachedTargetGroup);
    target.evidence.signal = None;
    let mut balancer = request(CheckId::UnusedCapacityReservation);
    balancer.evidence.signal = None;
    assert_eq!(
        consume(target, Err(UnpricedReason::MissingRate)).decision,
        Decision::Unknown(UnknownReason::MissingSignal)
    );
    assert_eq!(
        consume(balancer, Err(UnpricedReason::MissingRate)).decision,
        Decision::Unknown(UnknownReason::MissingSignal)
    );
}
