use std::time::{SystemTime, UNIX_EPOCH};

use inventory_assessment::evidence::fact::EvidenceReference;
use inventory_assessment::waste::wbalancing03::{
    AwsSource, CheckId, Decision, DependencyScope, Evidence, InstancePlatform, InstanceTenancy,
    InstanceType, Interval, LOOKBACK_MS, LOOKBACK_SCALED_HOURS, Protection, Provenance,
    PublicationContext, PublicationError, Request, ResourceKind, Signal, Subject, Unit,
    UnknownReason, account_identity, consume, consume_and_publish, consume_batch_and_publish,
    region_id, resource_identity,
};

const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const RESOURCE: &str = "tg-0abc123";
const EVIDENCE_BYTES: [u8; 32] = [73; 32];

fn context() -> PublicationContext<'static> {
    PublicationContext {
        account: ACCOUNT,
        region: REGION,
        resource_id: RESOURCE,
        evidence_reference: EvidenceReference::from_bytes(EVIDENCE_BYTES),
    }
}

fn interval() -> Interval {
    let end_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| u64::try_from(elapsed.as_millis()).unwrap_or(LOOKBACK_MS))
        .unwrap_or(LOOKBACK_MS);
    Interval {
        start_ms: end_ms.saturating_sub(LOOKBACK_MS),
        end_ms,
        complete: true,
    }
}

fn request(check: CheckId, kind: ResourceKind, id: u64) -> Request {
    let signal = match check {
        CheckId::UnattachedTargetGroup => Signal::TargetGroup {
            max_attachments: Some(0),
            unattached_hours: Some(LOOKBACK_SCALED_HOURS),
            reference_count: Some(0),
        },
        CheckId::UnusedCapacityReservation => Signal::CapacityReservation {
            total_instances: Some(4),
            max_available_instances: Some(1),
            unused_instance_hours: Some(LOOKBACK_SCALED_HOURS),
            instance_type: InstanceType::parse("m5.large"),
            platform: Some(InstancePlatform::Linux),
            tenancy: Some(InstanceTenancy::Shared),
            attached_targets: Some(0),
        },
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
            source: Some(match check {
                CheckId::UnattachedTargetGroup => AwsSource::Elbv2DescribeTargetGroups,
                CheckId::UnusedCapacityReservation => AwsSource::Ec2DescribeCapacityReservations,
            }),
            unit: Some(match check {
                CheckId::UnattachedTargetGroup => Unit::TargetGroupHours,
                CheckId::UnusedCapacityReservation => Unit::InstanceHours,
            }),
            provenance: Some(Provenance::AwsApi(match check {
                CheckId::UnattachedTargetGroup => 41,
                CheckId::UnusedCapacityReservation => 42,
            })),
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
fn checks_without_production_reference_and_billing_sources_never_publish() {
    let target = request(
        CheckId::UnattachedTargetGroup,
        ResourceKind::TargetGroup,
        101,
    );
    let capacity = request(
        CheckId::UnusedCapacityReservation,
        ResourceKind::CapacityReservation,
        201,
    );
    let target_assessment = consume(target, None);
    assert_eq!(
        target_assessment.decision,
        Decision::Unknown(UnknownReason::MissingReferenceClosure)
    );
    let capacity_assessment = consume(capacity, None);
    assert_eq!(
        capacity_assessment.decision,
        Decision::Unknown(UnknownReason::MissingReservationBillingEvidence)
    );
    assert!(
        consume_and_publish(
            target,
            None,
            ACCOUNT,
            REGION,
            RESOURCE,
            EvidenceReference::from_bytes(EVIDENCE_BYTES),
        )
        .is_err_and(|error| matches!(error, PublicationError::NotPriced))
    );
    assert!(
        consume_and_publish(
            capacity,
            None,
            ACCOUNT,
            REGION,
            RESOURCE,
            EvidenceReference::from_bytes(EVIDENCE_BYTES),
        )
        .is_err_and(|error| matches!(error, PublicationError::NotPriced))
    );

    let requests = [target, capacity, target, capacity];
    let prices = [None; 4];
    let contexts = [context(); 4];
    let batch = consume_batch_and_publish(&requests, &prices, &contexts).unwrap();
    assert_eq!(
        batch.assessments,
        vec![target_assessment, capacity_assessment]
    );
    assert!(batch.publications.is_empty());
}

#[test]
fn incomplete_signals_remain_unassessed_before_source_availability_gate() {
    let mut target = request(
        CheckId::UnattachedTargetGroup,
        ResourceKind::TargetGroup,
        101,
    );
    target.evidence.signal = None;
    let mut capacity = request(
        CheckId::UnusedCapacityReservation,
        ResourceKind::CapacityReservation,
        201,
    );
    capacity.evidence.signal = None;
    assert_eq!(
        consume(target, None).decision,
        Decision::Unknown(UnknownReason::MissingSignal)
    );
    assert_eq!(
        consume(capacity, None).decision,
        Decision::Unknown(UnknownReason::MissingSignal)
    );
}
