use super::*;

fn known<T>(value: T) -> Observed<T> {
    Observed::Known(value)
}

fn missing<T>() -> Observed<T> {
    Observed::Missing
}

fn partial<T>() -> Observed<T> {
    Observed::Partial
}

fn provider(
    instances: Option<i128>,
    services: Option<i128>,
    days: Option<i128>,
    scheduled: Option<bool>,
    standby: Option<bool>,
    scope: Option<bool>,
) -> SubjectEvidence {
    SubjectEvidence {
        kind: SubjectKind::EcsCapacityProvider,
        scope_observed: scope.map_or_else(missing, known),
        active_instances: instances.map_or_else(missing, known),
        service_references: services.map_or_else(missing, known),
        referenced: missing(),
        unreferenced_bytes: missing(),
        observation_window_days: days.map_or_else(missing, known),
        scheduled_scaling: scheduled.map_or_else(missing, known),
        standby: standby.map_or_else(missing, known),
    }
}

fn ecr(bytes: Option<i128>, referenced: Option<bool>, scope: Option<bool>) -> SubjectEvidence {
    SubjectEvidence {
        kind: SubjectKind::EcrRepository,
        scope_observed: scope.map_or_else(missing, known),
        active_instances: missing(),
        service_references: missing(),
        referenced: referenced.map_or_else(missing, known),
        unreferenced_bytes: bytes.map_or_else(missing, known),
        observation_window_days: missing(),
        scheduled_scaling: missing(),
        standby: missing(),
    }
}

fn classify_subject(check: CheckId, subject: SubjectEvidence) -> Classification {
    classify(check, subject)
}

#[test]
fn stable_ids_follow_waste_contract() {
    assert_eq!(
        CheckId::EmptyEcsCapacityProvider.as_str(),
        "containers.empty_ecs_capacity_provider"
    );
    assert_eq!(
        CheckId::UnreferencedEcrLayerBytes.as_str(),
        "containers.unreferenced_ecr_layer_bytes"
    );
}

#[test]
fn provider_requires_zero_associated_instances_and_service_references_for_thirty_days() {
    assert_eq!(
        classify_subject(
            CheckId::EmptyEcsCapacityProvider,
            provider(
                Some(0),
                Some(0),
                Some(30),
                Some(false),
                Some(false),
                Some(true)
            ),
        ),
        Classification::Finding
    );
    for near_miss in [
        provider(
            Some(1),
            Some(0),
            Some(30),
            Some(false),
            Some(false),
            Some(true),
        ),
        provider(
            Some(0),
            Some(1),
            Some(30),
            Some(false),
            Some(false),
            Some(true),
        ),
        provider(
            Some(0),
            Some(0),
            Some(29),
            Some(false),
            Some(false),
            Some(true),
        ),
    ] {
        assert_eq!(
            classify_subject(CheckId::EmptyEcsCapacityProvider, near_miss),
            Classification::NotEligible
        );
    }
}

#[test]
fn provider_exact_threshold_and_partial_observation_are_distinct() {
    let exact_boundary = provider(
        Some(0),
        Some(0),
        Some(30),
        Some(false),
        Some(false),
        Some(true),
    );
    assert_eq!(
        classify_subject(CheckId::EmptyEcsCapacityProvider, exact_boundary),
        Classification::Finding
    );

    let mut partial_count = exact_boundary;
    partial_count.active_instances = partial();
    assert_eq!(
        classify_subject(CheckId::EmptyEcsCapacityProvider, partial_count),
        Classification::NotAssessed(NotAssessedReason::PartialCoverage)
    );

    let mut partial_services = exact_boundary;
    partial_services.service_references = partial();
    assert_eq!(
        classify_subject(CheckId::EmptyEcsCapacityProvider, partial_services),
        Classification::NotAssessed(NotAssessedReason::PartialCoverage)
    );

    let mut partial_window = exact_boundary;
    partial_window.observation_window_days = partial();
    assert_eq!(
        classify_subject(CheckId::EmptyEcsCapacityProvider, partial_window),
        Classification::NotAssessed(NotAssessedReason::PartialCoverage)
    );
}

#[test]
fn ecr_zero_and_positive_layer_byte_boundary_is_exact() {
    assert_eq!(
        classify_subject(
            CheckId::UnreferencedEcrLayerBytes,
            ecr(Some(0), Some(false), Some(true)),
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify_subject(
            CheckId::UnreferencedEcrLayerBytes,
            ecr(Some(1), Some(false), Some(true)),
        ),
        Classification::Finding
    );
    let mut partial_registry = ecr(Some(1), Some(false), Some(true));
    partial_registry.unreferenced_bytes = partial();
    assert_eq!(
        classify_subject(CheckId::UnreferencedEcrLayerBytes, partial_registry),
        Classification::NotAssessed(NotAssessedReason::PartialCoverage)
    );
}

#[test]
fn provider_missing_evidence_is_unknown_and_safety_roles_are_excluded() {
    for incomplete in [
        provider(
            None,
            Some(0),
            Some(30),
            Some(false),
            Some(false),
            Some(true),
        ),
        provider(
            Some(0),
            None,
            Some(30),
            Some(false),
            Some(false),
            Some(true),
        ),
        provider(Some(0), Some(0), None, Some(false), Some(false), Some(true)),
        provider(Some(0), Some(0), Some(30), None, Some(false), Some(true)),
        provider(Some(0), Some(0), Some(30), Some(false), None, Some(true)),
        provider(Some(0), Some(0), Some(30), Some(false), Some(false), None),
    ] {
        assert!(matches!(
            classify_subject(CheckId::EmptyEcsCapacityProvider, incomplete),
            Classification::NotAssessed(_)
        ));
    }
    for excluded in [
        provider(
            Some(0),
            Some(0),
            Some(30),
            Some(true),
            Some(false),
            Some(true),
        ),
        provider(
            Some(0),
            Some(0),
            Some(30),
            Some(false),
            Some(true),
            Some(true),
        ),
    ] {
        assert_eq!(
            classify_subject(CheckId::EmptyEcsCapacityProvider, excluded),
            Classification::NotEligible
        );
    }
}

#[test]
fn ecr_requires_positive_bytes_complete_registry_and_no_manifest_references() {
    let positive = ecr(Some(1), Some(false), Some(true));
    assert_eq!(
        classify_subject(CheckId::UnreferencedEcrLayerBytes, positive),
        Classification::Finding
    );
    assert_eq!(
        classify_subject(
            CheckId::UnreferencedEcrLayerBytes,
            ecr(Some(0), Some(false), Some(true)),
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify_subject(
            CheckId::UnreferencedEcrLayerBytes,
            ecr(Some(1), Some(true), Some(true)),
        ),
        Classification::NotEligible
    );
    for incomplete in [
        ecr(Some(1), Some(false), None),
        ecr(Some(1), Some(false), Some(false)),
        ecr(Some(1), None, Some(true)),
        ecr(None, Some(false), Some(true)),
    ] {
        assert!(matches!(
            classify_subject(CheckId::UnreferencedEcrLayerBytes, incomplete),
            Classification::NotAssessed(_)
        ));
    }
    assert_eq!(
        classify_subject(
            CheckId::UnreferencedEcrLayerBytes,
            ecr(Some(-1), Some(false), Some(true)),
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}
