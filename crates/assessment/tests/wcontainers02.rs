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

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::prices::p01::{Currency, DecimalScaled, Unit, UsageQuantity};
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::quote::{
    ItemRateQuery, PricedItemRate, RateCandidate, price_item_quantity,
};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SavingsRecommendationInput, encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wcontainers02::{
    CheckId, Classification, CleanupSafety, ContainerEvidence, ExclusionReason, NotAssessedReason,
    Observed, ResourceKind, classify,
    savings::{
        AdmittedContainerObservation, BatchRecommendation, ConsumerEligibility,
        ContainerAssessment, ContainerObservation, ContainerObservationInput, ProjectionContext,
        RecommendationError, Withheld, assess_and_project_admitted,
        assess_and_project_recommendation, deduplicate_batch, eligibility_for_classification,
        project_admitted_observation, project_observation, project_recommendation,
    },
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use proptest::test_runner::{Config as ProptestConfig, TestRunner};
use serde_json::json;

fn mem(requested: i128, p95: Observed, rate: Option<i128>) -> ContainerEvidence {
    let family = inventory_assessment::waste::wcontainers02::TaskDefinitionFamily::new("family-a")
        .unwrap_or_else(|| unreachable!());
    ContainerEvidence {
        kind: ResourceKind::EcsTaskDefinition,
        requested_mib: Observed::Known(requested),
        p95_used_mib: p95,
        task_definition_revision: Observed::Known(7),
        task_definition_family: inventory_assessment::waste::wcontainers02::ObservedFamily::known(
            family,
        ),
        active_task_definition_revision: Observed::Known(7),
        active_task_definition_family:
            inventory_assessment::waste::wcontainers02::ObservedFamily::known(family),
        metric_task_definition_revision: Observed::Known(7),
        metric_task_definition_family:
            inventory_assessment::waste::wcontainers02::ObservedFamily::known(family),
        memory_window_task_definition_revision: Observed::Known(7),
        memory_window_task_definition_family:
            inventory_assessment::waste::wcontainers02::ObservedFamily::known(family),
        memory_window_start_day: Observed::Known(0),
        memory_window_end_day: Observed::Known(30),
        memory_window_sample_count: Observed::Known(30),
        memory_window_required_sample_count: Observed::Known(30),
        memory_window_covered_day_count: Observed::Known(30),
        p95_sample_count: Observed::Known(30),
        p95_required_sample_count: Observed::Known(30),
        p95_covered_day_count: Observed::Known(30),
        p95_window_start_day: Observed::Known(0),
        p95_window_end_day: Observed::Known(30),
        memory_window_complete: true,
        reserved_units: Observed::Missing,
        assigned_tasks: Observed::Missing,
        schedule_window_start_day: Observed::Missing,
        schedule_window_end_day: Observed::Missing,
        schedule_window_covered_day_count: Observed::Missing,
        task_history_start_day: Observed::Missing,
        task_history_end_day: Observed::Missing,
        task_history_covered_day_count: Observed::Missing,
        standby: false,
        cleanup_safety: CleanupSafety::Clear,
        memory_rate_per_mib_month: rate,
        reserved_unit_rate_per_month: None,
    }
}

fn svc(units: i128, assigned: Observed, rate: Option<i128>) -> ContainerEvidence {
    ContainerEvidence {
        kind: ResourceKind::EcsService,
        requested_mib: Observed::Missing,
        p95_used_mib: Observed::Missing,
        task_definition_revision: Observed::Missing,
        task_definition_family: inventory_assessment::waste::wcontainers02::ObservedFamily::missing(
        ),
        active_task_definition_revision: Observed::Missing,
        active_task_definition_family:
            inventory_assessment::waste::wcontainers02::ObservedFamily::missing(),
        metric_task_definition_revision: Observed::Missing,
        metric_task_definition_family:
            inventory_assessment::waste::wcontainers02::ObservedFamily::missing(),
        memory_window_task_definition_revision: Observed::Missing,
        memory_window_task_definition_family:
            inventory_assessment::waste::wcontainers02::ObservedFamily::missing(),
        memory_window_start_day: Observed::Missing,
        memory_window_end_day: Observed::Missing,
        memory_window_sample_count: Observed::Missing,
        memory_window_required_sample_count: Observed::Missing,
        memory_window_covered_day_count: Observed::Missing,
        p95_sample_count: Observed::Missing,
        p95_required_sample_count: Observed::Missing,
        p95_covered_day_count: Observed::Missing,
        p95_window_start_day: Observed::Missing,
        p95_window_end_day: Observed::Missing,
        memory_window_complete: false,
        reserved_units: Observed::Known(units),
        assigned_tasks: assigned,
        schedule_window_start_day: Observed::Known(0),
        schedule_window_end_day: Observed::Known(30),
        schedule_window_covered_day_count: Observed::Known(30),
        task_history_start_day: Observed::Known(0),
        task_history_end_day: Observed::Known(30),
        task_history_covered_day_count: Observed::Known(30),
        standby: false,
        cleanup_safety: CleanupSafety::Clear,
        memory_rate_per_mib_month: None,
        reserved_unit_rate_per_month: rate,
    }
}

#[test]
fn active_and_metric_revisions_must_match_requested_revision() {
    for (active, metric) in [
        (Observed::Known(8), Observed::Known(7)),
        (Observed::Known(7), Observed::Known(8)),
    ] {
        let mut evidence = mem(1024, Observed::Known(256), Some(1));
        evidence.active_task_definition_revision = active;
        evidence.metric_task_definition_revision = metric;
        assert_eq!(
            classify(CheckId::LowRequestedMemory, evidence),
            Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
        );
    }
}

#[test]
fn memory_window_revision_and_interval_must_match_active_definition() {
    for evidence in [
        ContainerEvidence {
            memory_window_task_definition_revision: Observed::Known(8),
            ..mem(1024, Observed::Known(256), Some(1))
        },
        ContainerEvidence {
            memory_window_start_day: Observed::Known(1),
            memory_window_end_day: Observed::Known(30),
            ..mem(1024, Observed::Known(256), Some(1))
        },
        ContainerEvidence {
            memory_window_end_day: Observed::Known(29),
            ..mem(1024, Observed::Known(256), Some(1))
        },
    ] {
        assert_eq!(
            classify(CheckId::LowRequestedMemory, evidence),
            Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
        );
    }

    let exact_window = ContainerEvidence {
        memory_window_end_day: Observed::Known(30),
        ..mem(1024, Observed::Known(256), Some(1))
    };
    assert_eq!(
        classify(CheckId::LowRequestedMemory, exact_window),
        Classification::Priced {
            monthly_savings: 768
        },
    );
}

#[test]
fn reservation_windows_require_at_least_thirty_complete_days() {
    for days in [1, 29] {
        let evidence = ContainerEvidence {
            schedule_window_end_day: Observed::Known(days),
            schedule_window_covered_day_count: Observed::Known(days),
            task_history_end_day: Observed::Known(days),
            task_history_covered_day_count: Observed::Known(days),
            ..svc(3, Observed::Known(0), Some(10))
        };
        assert_eq!(
            classify(CheckId::UnscheduledReservedCapacity, evidence),
            Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
        );
    }
    assert_eq!(
        classify(
            CheckId::UnscheduledReservedCapacity,
            svc(3, Observed::Known(0), Some(10)),
        ),
        Classification::Priced {
            monthly_savings: 30
        },
    );

    let mismatched = ContainerEvidence {
        task_history_start_day: Observed::Known(1),
        task_history_end_day: Observed::Known(31),
        ..svc(3, Observed::Known(0), Some(10))
    };
    assert_eq!(
        classify(CheckId::UnscheduledReservedCapacity, mismatched),
        Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
    );
}

#[test]
fn task_definition_families_must_match_even_when_revision_numbers_match() {
    let requested = mem(1024, Observed::Known(0), Some(1));
    let family_b =
        inventory_assessment::waste::wcontainers02::TaskDefinitionFamily::new("family-b")
            .unwrap_or_else(|| unreachable!());
    let evidence = ContainerEvidence {
        metric_task_definition_family:
            inventory_assessment::waste::wcontainers02::ObservedFamily::known(family_b),
        ..requested
    };
    assert_eq!(
        classify(CheckId::LowRequestedMemory, evidence),
        Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
    );
}

#[test]
fn memory_pricing_requires_verified_sample_coverage_and_matching_period() {
    for evidence in [
        || ContainerEvidence {
            memory_window_sample_count: Observed::Known(1),
            ..mem(1024, Observed::Known(0), Some(1))
        },
        || ContainerEvidence {
            p95_sample_count: Observed::Known(1),
            ..mem(1024, Observed::Known(0), Some(1))
        },
        || ContainerEvidence {
            memory_window_covered_day_count: Observed::Known(1),
            ..mem(1024, Observed::Known(0), Some(1))
        },
        || ContainerEvidence {
            p95_covered_day_count: Observed::Known(1),
            ..mem(1024, Observed::Known(0), Some(1))
        },
        || ContainerEvidence {
            memory_window_sample_count: Observed::Missing,
            ..mem(1024, Observed::Known(0), Some(1))
        },
        || ContainerEvidence {
            memory_window_sample_count: Observed::Partial,
            ..mem(1024, Observed::Known(0), Some(1))
        },
        || ContainerEvidence {
            memory_window_required_sample_count: Observed::Missing,
            ..mem(1024, Observed::Known(0), Some(1))
        },
        || ContainerEvidence {
            memory_window_required_sample_count: Observed::Partial,
            ..mem(1024, Observed::Known(0), Some(1))
        },
        || ContainerEvidence {
            p95_sample_count: Observed::Missing,
            ..mem(1024, Observed::Known(0), Some(1))
        },
        || ContainerEvidence {
            p95_sample_count: Observed::Partial,
            ..mem(1024, Observed::Known(0), Some(1))
        },
        || ContainerEvidence {
            p95_required_sample_count: Observed::Missing,
            ..mem(1024, Observed::Known(0), Some(1))
        },
        || ContainerEvidence {
            p95_required_sample_count: Observed::Partial,
            ..mem(1024, Observed::Known(0), Some(1))
        },
        || ContainerEvidence {
            memory_window_covered_day_count: Observed::Missing,
            ..mem(1024, Observed::Known(0), Some(1))
        },
        || ContainerEvidence {
            memory_window_covered_day_count: Observed::Partial,
            ..mem(1024, Observed::Known(0), Some(1))
        },
        || ContainerEvidence {
            p95_covered_day_count: Observed::Missing,
            ..mem(1024, Observed::Known(0), Some(1))
        },
        || ContainerEvidence {
            p95_covered_day_count: Observed::Partial,
            ..mem(1024, Observed::Known(0), Some(1))
        },
        || ContainerEvidence {
            p95_window_start_day: Observed::Known(1),
            ..mem(1024, Observed::Known(0), Some(1))
        },
        || ContainerEvidence {
            p95_window_end_day: Observed::Known(29),
            ..mem(1024, Observed::Known(0), Some(1))
        },
        || ContainerEvidence {
            p95_required_sample_count: Observed::Known(31),
            ..mem(1024, Observed::Known(0), Some(1))
        },
        || ContainerEvidence {
            memory_window_end_day: Observed::Known(31),
            ..mem(1024, Observed::Known(0), Some(1))
        },
        || ContainerEvidence {
            p95_window_end_day: Observed::Known(31),
            ..mem(1024, Observed::Known(0), Some(1))
        },
    ]
    .into_iter()
    .map(|make| make())
    {
        assert_eq!(
            classify(CheckId::LowRequestedMemory, evidence),
            Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
        );
    }
}

#[test]
fn active_and_metric_revisions_matching_requested_revision_are_priced() {
    let evidence = mem(1024, Observed::Known(256), Some(1));
    assert_eq!(
        classify(CheckId::LowRequestedMemory, evidence),
        Classification::Priced {
            monthly_savings: 768
        },
    );
}
#[test]
fn consumer_sees_fresh_result_per_call_no_stale_savings() {
    let good = mem(1024, Observed::Known(256), Some(1));
    assert_eq!(
        classify(CheckId::LowRequestedMemory, good),
        Classification::Priced {
            monthly_savings: 768
        }
    );

    let degraded = mem(1024, Observed::Missing, Some(1));
    assert_eq!(
        classify(CheckId::LowRequestedMemory, degraded),
        Classification::NotAssessed(NotAssessedReason::MissingP95Usage)
    );

    assert_eq!(
        classify(CheckId::LowRequestedMemory, good),
        Classification::Priced {
            monthly_savings: 768
        }
    );
}

#[test]
fn reservation_pricing_tracks_window_completeness_and_standby() -> Result<(), Box<dyn Error>> {
    let complete = svc(3, Observed::Known(0), Some(10));
    ensure(
        classify(CheckId::UnscheduledReservedCapacity, complete)
            == Classification::Priced {
                monthly_savings: 30,
            },
        "complete reservation evidence was not priced",
    )?;
    let mut protected = complete;
    protected.cleanup_safety = CleanupSafety::ProtectionEnabled;
    let mut unknown_safety = svc(3, Observed::Known(0), Some(10));
    unknown_safety.cleanup_safety = CleanupSafety::Unknown;
    ensure(
        classify(CheckId::UnscheduledReservedCapacity, unknown_safety)
            == Classification::NotAssessed(NotAssessedReason::MissingCleanupSafety),
        "unknown safety evidence was not withheld",
    )?;
    let source = b"cur://wcontainers02-safety-recovery";
    let (finding, key) = container_finding_for_observation(
        CheckId::UnscheduledReservedCapacity,
        complete,
        source,
        "AWS::ECS::Service",
        "safety-recovery",
    )?;
    let view = container_view(&finding, &key, source)?;
    let finding_view = view.findings().next().ok_or("finding missing")?;
    let price_index = container_price_index(
        "us-east-1",
        "10",
        "2024-12-31T00:00:00Z",
        "2024-01-01T00:00:00Z",
    )?;
    let price = priced_container(&price_index, "3")?;
    let mut output = String::new();
    let initially_valid = assess_and_project_recommendation(
        finding_view,
        CheckId::UnscheduledReservedCapacity,
        complete,
        &ProjectionContext {
            price,
            period: BillingPeriod::Monthly,
        },
        &mut output,
    );
    ensure(
        initially_valid.classification
            == Classification::Priced {
                monthly_savings: 30,
            }
            && initially_valid.eligibility
                == ConsumerEligibility::Withheld(Withheld::UnsupportedPriceUnit)
            && matches!(
                initially_valid.projection,
                Err(RecommendationError::UnsupportedPriceUnit)
            )
            && output.is_empty(),
        "valid reservation was not classified and withheld for unsupported price units",
    )?;

    let mut active_output = String::from("prior-output");
    let active_evidence = svc(3, Observed::Known(1), Some(10));
    let active_service_result = assess_and_project_recommendation(
        finding_view,
        CheckId::UnscheduledReservedCapacity,
        active_evidence,
        &ProjectionContext {
            price,
            period: BillingPeriod::Monthly,
        },
        &mut active_output,
    );
    ensure(
        active_service_result.classification == Classification::BelowThreshold { delta: 1 }
            && active_service_result.eligibility
                == ConsumerEligibility::Withheld(Withheld::BelowThreshold { delta: 1 })
            && matches!(
                active_service_result.projection,
                Err(RecommendationError::EvidenceMismatch)
            )
            && active_output == "prior-output",
        "active service evidence changed the finding or published savings",
    )?;

    let protected_result = assess_and_project_recommendation(
        finding_view,
        CheckId::UnscheduledReservedCapacity,
        protected,
        &ProjectionContext {
            price,
            period: BillingPeriod::Monthly,
        },
        &mut output,
    );
    ensure(
        protected_result.classification
            == Classification::Excluded {
                reason: ExclusionReason::ProtectionEnabled,
            }
            && protected_result.eligibility
                == ConsumerEligibility::Withheld(Withheld::Excluded(
                    ExclusionReason::ProtectionEnabled,
                ))
            && matches!(
                protected_result.projection,
                Err(RecommendationError::EvidenceMismatch)
            )
            && output.is_empty(),
        "protected reservation evidence changed the finding or published savings",
    )?;
    ensure(
        eligibility_for_classification(
            CheckId::UnscheduledReservedCapacity,
            classify(CheckId::UnscheduledReservedCapacity, protected),
        ) == ConsumerEligibility::Withheld(Withheld::Excluded(ExclusionReason::ProtectionEnabled)),
        "protected reservation eligibility mapping changed",
    )?;

    let mut retained = complete;
    retained.cleanup_safety = CleanupSafety::RetentionActive;
    ensure(
        classify(CheckId::UnscheduledReservedCapacity, retained)
            == Classification::Excluded {
                reason: ExclusionReason::RetentionPolicyActive,
            }
            && eligibility_for_classification(
                CheckId::UnscheduledReservedCapacity,
                classify(CheckId::UnscheduledReservedCapacity, retained),
            ) == ConsumerEligibility::Withheld(Withheld::Excluded(
                ExclusionReason::RetentionPolicyActive,
            )),
        "retained reservation was not excluded",
    )?;
    let retained_result = assess_and_project_recommendation(
        finding_view,
        CheckId::UnscheduledReservedCapacity,
        retained,
        &ProjectionContext {
            price,
            period: BillingPeriod::Monthly,
        },
        &mut output,
    );
    ensure(
        retained_result.classification
            == Classification::Excluded {
                reason: ExclusionReason::RetentionPolicyActive,
            }
            && retained_result.eligibility
                == ConsumerEligibility::Withheld(Withheld::Excluded(
                    ExclusionReason::RetentionPolicyActive,
                ))
            && matches!(
                retained_result.projection,
                Err(RecommendationError::EvidenceMismatch)
            )
            && output.is_empty(),
        "retained reservation evidence changed the finding or published savings",
    )?;

    let unknown_result = assess_and_project_recommendation(
        finding_view,
        CheckId::UnscheduledReservedCapacity,
        unknown_safety,
        &ProjectionContext {
            price,
            period: BillingPeriod::Monthly,
        },
        &mut output,
    );
    ensure(
        unknown_result.classification
            == Classification::NotAssessed(NotAssessedReason::MissingCleanupSafety)
            && unknown_result.eligibility
                == ConsumerEligibility::Withheld(Withheld::NotAssessed(
                    NotAssessedReason::MissingCleanupSafety,
                ))
            && matches!(unknown_result.projection, Ok(None))
            && output.is_empty(),
        "unknown safety evidence changed the finding or published savings",
    )?;

    let recovered_result = assess_and_project_recommendation(
        finding_view,
        CheckId::UnscheduledReservedCapacity,
        complete,
        &ProjectionContext {
            price,
            period: BillingPeriod::Monthly,
        },
        &mut output,
    );
    ensure(
        recovered_result.classification
            == Classification::Priced {
                monthly_savings: 30,
            }
            && recovered_result.eligibility
                == ConsumerEligibility::Withheld(Withheld::UnsupportedPriceUnit)
            && matches!(
                recovered_result.projection,
                Err(RecommendationError::UnsupportedPriceUnit)
            )
            && output.is_empty(),
        "valid reservation did not recover after rejected observations",
    )?;

    let overflow_evidence = svc(i128::MAX, Observed::Known(0), Some(2));
    let overflow_result = assess_and_project_recommendation(
        finding_view,
        CheckId::UnscheduledReservedCapacity,
        overflow_evidence,
        &ProjectionContext {
            price,
            period: BillingPeriod::Monthly,
        },
        &mut output,
    );
    ensure(
        overflow_result.classification
            == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
            && overflow_result.eligibility
                == ConsumerEligibility::Withheld(Withheld::NotAssessed(
                    NotAssessedReason::ArithmeticOverflow,
                ))
            && matches!(overflow_result.projection, Ok(None))
            && output.is_empty(),
        "overflow reservation evidence changed the finding or published savings",
    )?;

    let mut ev = complete;
    ev.schedule_window_end_day = Observed::Known(0);
    ev.schedule_window_covered_day_count = Observed::Known(0);
    ensure(
        classify(CheckId::UnscheduledReservedCapacity, ev)
            == Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
        "incomplete schedule remained priced",
    )?;
    ev.schedule_window_end_day = Observed::Known(30);
    ev.schedule_window_covered_day_count = Observed::Known(30);
    ev.standby = true;
    ensure(
        classify(CheckId::UnscheduledReservedCapacity, ev)
            == Classification::Excluded {
                reason: ExclusionReason::Standby,
            },
        "standby reservation was not excluded",
    )?;
    Ok(())
}

type ContainerKey = inventory_core::inventory::ResourceKey;

struct ContainerScope<'a> {
    account: &'a str,
    region: &'a str,
    amount_micros: u64,
}

fn ensure(condition: bool, message: &'static str) -> Result<(), Box<dyn Error>> {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

fn container_finding_for_rule(
    rule_id: &[u8],
    subject: &[u8],
    source: &[u8],
    evidence_byte: u8,
    kind: &str,
    resource_id: &str,
) -> Result<(Finding, ContainerKey), Box<dyn Error>> {
    container_finding_in_scope(
        rule_id,
        subject,
        source,
        evidence_byte,
        kind,
        resource_id,
        ContainerScope {
            account: "123456789012",
            region: "us-east-1",
            amount_micros: 12_500_000,
        },
    )
}

fn container_finding_for_observation(
    check: CheckId,
    evidence: ContainerEvidence,
    source: &[u8],
    kind: &str,
    resource_id: &str,
) -> Result<(Finding, ContainerKey), Box<dyn Error>> {
    container_finding_for_observation_in_scope(
        check,
        evidence,
        source,
        kind,
        resource_id,
        ContainerScope {
            account: "123456789012",
            region: "us-east-1",
            amount_micros: 12_500_000,
        },
    )
}

fn container_finding_for_observation_in_scope(
    check: CheckId,
    evidence: ContainerEvidence,
    source: &[u8],
    kind: &str,
    resource_id: &str,
    scope: ContainerScope<'_>,
) -> Result<(Finding, ContainerKey), Box<dyn Error>> {
    container_finding_for_observation_with_subject(
        check,
        evidence,
        source,
        kind,
        resource_id,
        resource_id,
        scope,
    )
}

fn container_finding_for_observation_with_subject(
    check: CheckId,
    evidence: ContainerEvidence,
    source: &[u8],
    kind: &str,
    resource_id: &str,
    subject: &str,
    scope: ContainerScope<'_>,
) -> Result<(Finding, ContainerKey), Box<dyn Error>> {
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
    let ContainerScope {
        account, region, ..
    } = scope;
    let key = ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(resource_id)?,
    };
    let evidence_reference =
        inventory_assessment::waste::wcontainers02::savings::container_observation_reference(
            &key, check, evidence, source, 17,
        );
    container_finding_in_scope_with_reference(
        check.as_str().as_bytes(),
        subject.as_bytes(),
        source,
        kind,
        resource_id,
        scope,
        evidence_reference,
    )
}

fn container_finding_for_memory_observation(
    source: &[u8],
    evidence: ContainerEvidence,
) -> Result<(Finding, ContainerKey), Box<dyn Error>> {
    container_finding_for_observation(
        CheckId::LowRequestedMemory,
        evidence,
        source,
        "AWS::ECS::TaskDefinition",
        "ecs-task-wcontainers02",
    )
}

fn container_finding_in_scope(
    rule_id: &[u8],
    subject: &[u8],
    source: &[u8],
    evidence_byte: u8,
    kind: &str,
    resource_id: &str,
    scope: ContainerScope<'_>,
) -> Result<(Finding, ContainerKey), Box<dyn Error>> {
    container_finding_in_scope_with_reference(
        rule_id,
        subject,
        source,
        kind,
        resource_id,
        scope,
        EvidenceReference::from_bytes([evidence_byte; 32]),
    )
}

fn container_finding_in_scope_with_reference(
    rule_id: &[u8],
    subject: &[u8],
    source: &[u8],
    kind: &str,
    resource_id: &str,
    scope: ContainerScope<'_>,
    evidence_reference: EvidenceReference,
) -> Result<(Finding, ContainerKey), Box<dyn Error>> {
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
    let ContainerScope {
        account,
        region,
        amount_micros,
    } = scope;
    let key = ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(resource_id)?,
    };
    let next_scope = format!("aws/{account}");
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, next_scope.as_bytes())?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross {
            usd_micros: amount_micros,
        },
    })?;
    Ok((
        Finding::new(&inventory_assessment::evidence::fact::FindingInput {
            rule_id,
            rule_version: b"1",
            subject_key: subject,
            evidence_source: source,
            evidence_reference,
            period: 17,
            envelope,
        })?,
        key,
    ))
}

fn container_finding(source: &[u8]) -> Result<(Finding, ContainerKey), Box<dyn Error>> {
    container_finding_for_rule(
        CheckId::LowRequestedMemory.as_str().as_bytes(),
        b"ecs-task-wcontainers02",
        source,
        42,
        "AWS::ECS::TaskDefinition",
        "ecs-task-wcontainers02",
    )
}

fn container_view<'a>(
    finding: &'a Finding,
    key: &'a ContainerKey,
    source: &'a [u8],
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "wcontainers02",
        status: SectionStatus::Complete,
        findings: &[finding],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &[(key, source)],
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    Ok(builder.finish())
}

fn container_view_pair<'a>(
    first: &'a Finding,
    first_key: &'a ContainerKey,
    first_source: &'a [u8],
    second: &'a Finding,
    second_key: &'a ContainerKey,
    second_source: &'a [u8],
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [
        ResourceCoverageEvidence::new(first_key, Eligibility::Eligible, true, first_source),
        ResourceCoverageEvidence::new(second_key, Eligibility::Eligible, true, second_source),
    ];
    let links = [(first_key, first_source), (second_key, second_source)];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "wcontainers02",
        status: SectionStatus::Complete,
        findings: &[first, second],
        eligible_resources: ResourceDenominator::Known {
            eligible: 2,
            observed: 2,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    Ok(builder.finish())
}

fn container_safe_report<'data>(
    view: &AssessmentView<'data>,
) -> Result<ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts: [inventory_core::inventory::AccountId; 0] = [];
    let resources: [inventory_core::inventory::ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    Ok(share_view(view, &policy)?)
}

fn container_price_index(
    region: &str,
    amount: &str,
    publication: &str,
    rate_date: &str,
) -> Result<PriceIndex, Box<dyn Error>> {
    let parsed_region = Region::parse(region)?;
    let dimension = "CONTAINER01.TERM01.rate";
    let source = serde_json::to_vec(&json!({
        "formatVersion":"v1.0",
        "publicationDate":publication,
        "products":{"CONTAINER01":{"sku":"CONTAINER01","attributes":{
            "servicecode":"AmazonECS",
            "regionCode":parsed_region.as_str(),
            "location":if parsed_region.as_str() == "us-west-2" {
                "US West (Oregon)"
            } else {
                "US East (N. Virginia)"
            }
        }}},
        "terms":{"OnDemand":{"CONTAINER01":{"CONTAINER01.TERM01":{
            "sku":"CONTAINER01","offerTermCode":"TERM01",
            "effectiveDate":rate_date,"termAttributes":{},
            "priceDimensions":{(dimension):{
                "rateCode":dimension,"description":"monthly container memory",
                "unit":"GB-Mo","beginRange":"0","endRange":"Inf",
                "appliesTo":[],"pricePerUnit":{"USD":amount}
            }}
        }}}}
    }))?;
    Ok(ingest_offer_file(Partition::Aws, parsed_region, &source)?)
}

fn priced_container<'index>(
    index: &'index PriceIndex,
    quantity: &str,
) -> Result<PricedItemRate<'index, 'index>, Box<dyn Error>> {
    static CANDIDATES: [RateCandidate<'static>; 1] = [RateCandidate {
        sku: "CONTAINER01",
        dimension_code: "CONTAINER01.TERM01.rate",
    }];
    static EAST_DIMENSIONS: [(&str, &str); 3] = [
        ("servicecode", "AmazonECS"),
        ("regionCode", "us-east-1"),
        ("location", "US East (N. Virginia)"),
    ];
    static WEST_DIMENSIONS: [(&str, &str); 3] = [
        ("servicecode", "AmazonECS"),
        ("regionCode", "us-west-2"),
        ("location", "US West (Oregon)"),
    ];
    let dimensions: &'static [(&str, &str)] = match index.region().as_str() {
        "us-east-1" => &EAST_DIMENSIONS,
        "us-west-2" => &WEST_DIMENSIONS,
        _ => return Err("test container price region not supported".into()),
    };
    let query = ItemRateQuery {
        partition: Partition::Aws,
        region: index.region(),
        service_code: "AmazonECS",
        dimensions,
        candidates: &CANDIDATES,
        term_attributes: &[],
        applicable_to: &[],
        term_type: "OnDemand",
        currency: Currency::USD,
        at: PriceInstant::parse("2025-01-01T00:00:00Z")?,
        tier: 0,
    };
    let parsed_quantity = UsageQuantity::new(Unit::GBMonth, DecimalScaled::parse(quantity)?)?;
    Ok(price_item_quantity(index, query, parsed_quantity)?)
}

fn assert_generated_memory_projection(
    requested_gib: u32,
    p95_quarters: u32,
    memory_rate: u32,
) -> Result<u32, Box<dyn Error>> {
    let requested = i128::from(requested_gib)
        .checked_mul(1024)
        .ok_or("requested overflow")?;
    let p95 = i128::from(
        p95_quarters
            .checked_rem(requested_gib)
            .ok_or("p95 remainder failed")?,
    )
    .checked_mul(256)
    .ok_or("p95 overflow")?;
    let delta = requested.checked_sub(p95).ok_or("delta overflow")?;
    let expected_savings = delta
        .checked_mul(i128::from(memory_rate))
        .ok_or("savings overflow")?;
    let evidence = mem(
        requested,
        Observed::Known(p95),
        Some(i128::from(memory_rate)),
    );
    let source = b"cur://wcontainers02-generated-memory";
    let (finding, key) = container_finding_for_memory_observation(source, evidence)?;
    let view = container_view(&finding, &key, source)?;
    let resolved_finding = view.findings().next().ok_or("generated finding missing")?;
    let expected = Classification::Priced {
        monthly_savings: expected_savings,
    };
    ensure(
        classify(CheckId::LowRequestedMemory, evidence) == expected,
        "generated memory classification differed from (request - p95) * rate",
    )?;
    ensure(
        resolved_finding.finding().rule_id() == CheckId::LowRequestedMemory.as_str().as_bytes(),
        "memory projection used the wrong policy ID",
    )?;

    let price_amount = i128::from(memory_rate)
        .checked_mul(1024)
        .ok_or("price overflow")?
        .to_string();
    let index = container_price_index(
        "us-east-1",
        &price_amount,
        "2024-12-31T00:00:00Z",
        "2024-01-01T00:00:00Z",
    )?;
    let fractional = delta
        .checked_rem(1024)
        .ok_or("quantity remainder failed")?
        .checked_mul(100)
        .ok_or("quantity fraction overflow")?
        .checked_div(1024)
        .ok_or("quantity division failed")?;
    let quantity = format!(
        "{}.{fractional:02}",
        delta.checked_div(1024).ok_or("quantity division failed")?
    );
    let price = priced_container(&index, &quantity)?;
    let mut buffer = String::from("prefix:");
    let result = assess_and_project_recommendation(
        resolved_finding,
        CheckId::LowRequestedMemory,
        evidence,
        &ProjectionContext {
            price: price,
            period: BillingPeriod::Monthly,
        },
        &mut buffer,
    );
    ensure(
        result.classification == expected,
        "consumer classification changed",
    )?;
    ensure(
        result.eligibility == ConsumerEligibility::EligibleForProjection,
        "priced low-memory evidence was withheld",
    )?;
    let recommendation = result
        .projection
        .map_err(|error| format!("generated memory projection failed: {error}"))?
        .ok_or("priced memory evidence produced no recommendation")?;
    let expected_amount = expected_savings.to_string();
    ensure(
        recommendation.amount().map(|amount| amount.as_str()) == Some(expected_amount.as_str()),
        "consumer amount differed from independently calculated savings",
    )?;
    ensure(
        recommendation.finding_id() == resolved_finding.stable_id(),
        "consumer recommendation changed its finding identity",
    )?;
    ensure(
        buffer == format!("prefix:{expected_savings}"),
        "consumer buffer changed incorrectly",
    )?;
    u32::try_from(
        i128::from(memory_rate)
            .checked_mul(1024)
            .ok_or("price overflow")?,
    )
    .map_err(Into::into)
}

fn assert_generated_reservation_withheld(
    reserved_units: u32,
    reserved_rate: u32,
    price: PricedItemRate<'_, '_>,
) -> Result<(), Box<dyn Error>> {
    let evidence = svc(
        i128::from(reserved_units),
        Observed::Known(0),
        Some(i128::from(reserved_rate)),
    );
    let source = b"cur://wcontainers02-generated-reservation";
    let (finding, key) = container_finding_for_observation(
        CheckId::UnscheduledReservedCapacity,
        evidence,
        source,
        "AWS::ECS::Service",
        "ecs-task-wcontainers02",
    )?;
    let view = container_view(&finding, &key, source)?;
    let next_finding = view
        .findings()
        .next()
        .ok_or("generated reservation finding missing")?;
    let expected = Classification::Priced {
        monthly_savings: i128::from(reserved_units)
            .checked_mul(i128::from(reserved_rate))
            .ok_or("reservation savings overflow")?,
    };
    ensure(
        classify(CheckId::UnscheduledReservedCapacity, evidence) == expected,
        "generated reservation classification differed from units * rate",
    )?;
    ensure(
        next_finding.finding().rule_id()
            == CheckId::UnscheduledReservedCapacity.as_str().as_bytes(),
        "reservation projection used the wrong policy ID",
    )?;
    let mut buffer = String::from("reservation-prefix");
    let result = assess_and_project_recommendation(
        next_finding,
        CheckId::UnscheduledReservedCapacity,
        evidence,
        &ProjectionContext {
            price: price,
            period: BillingPeriod::Monthly,
        },
        &mut buffer,
    );
    ensure(
        result.classification == expected,
        "reservation classification changed at consumer",
    )?;
    ensure(
        matches!(
            result.eligibility,
            ConsumerEligibility::Withheld(Withheld::UnsupportedPriceUnit)
        ),
        "reservation policy was not withheld",
    )?;
    ensure(
        matches!(
            result.projection,
            Err(RecommendationError::UnsupportedPriceUnit)
        ),
        "reservation consumer accepted unsupported units",
    )?;
    ensure(
        buffer == "reservation-prefix",
        "withheld projection changed caller buffer",
    )?;
    Ok(())
}

fn run_generated_policy_cases() -> Result<(), Box<dyn Error>> {
    let mut runner = TestRunner::new(ProptestConfig {
        cases: 24,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0x0C02_2026),
        ..ProptestConfig::default()
    });
    runner
        .run(
            &(1_u32..=8, 0_u32..=8, 1_u32..=8, 1_u32..=8, 1_u32..=8),
            |(requested_gib, p95_quarters, memory_rate, reserved_units, reserved_rate)| {
                let amount =
                    assert_generated_memory_projection(requested_gib, p95_quarters, memory_rate)
                        .map_err(|error| {
                            proptest::test_runner::TestCaseError::fail(error.to_string())
                        })?;
                let index = container_price_index(
                    "us-east-1",
                    &amount.to_string(),
                    "2024-12-31T00:00:00Z",
                    "2024-01-01T00:00:00Z",
                )
                .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
                let price = priced_container(&index, "1").map_err(|error| {
                    proptest::test_runner::TestCaseError::fail(error.to_string())
                })?;
                assert_generated_reservation_withheld(reserved_units, reserved_rate, price)
                    .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))
            },
        )
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    Ok(())
}

#[test]
fn generated_policy_ids_preserve_memory_savings_and_withhold_reservations()
-> Result<(), Box<dyn Error>> {
    run_generated_policy_cases()
}
#[test]
fn priced_monthly_before_usd_price_identity_and_amount_basis() -> Result<(), Box<dyn Error>> {
    let source = b"cur://wcontainers02-memory";
    let current_evidence = mem(1024, Observed::Known(256), Some(1));
    let (finding, key) = container_finding_for_memory_observation(source, current_evidence)?;
    let view = container_view(&finding, &key, source)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let price_index = container_price_index(
        "us-east-1",
        "1024",
        "2024-12-31T00:00:00Z",
        "2024-01-01T00:00:00Z",
    )?;
    let price = priced_container(&price_index, "0.75")?;
    let priced = mem(1024, Observed::Known(256), Some(1));
    let mut monthly_buffer = String::new();
    let monthly = assess_and_project_recommendation(
        finding_view,
        CheckId::LowRequestedMemory,
        priced,
        &ProjectionContext {
            price,
            period: BillingPeriod::Monthly,
        },
        &mut monthly_buffer,
    );
    ensure(
        matches!(monthly.projection, Ok(Some(_))),
        "priced Monthly must project",
    )?;
    let mut annual_buffer = String::new();
    let annual = assess_and_project_recommendation(
        finding_view,
        CheckId::LowRequestedMemory,
        priced,
        &ProjectionContext {
            price,
            period: BillingPeriod::Annual,
        },
        &mut annual_buffer,
    );
    ensure(
        matches!(
            annual.projection,
            Err(RecommendationError::UnsupportedBillingPeriod)
        ),
        "priced Annual must be UnsupportedBillingPeriod",
    )?;
    Ok(())
}

#[test]
fn production_savings_projection_valid_rejected_recovered() -> Result<(), Box<dyn Error>> {
    use inventory_assessment::report::csv::savings::SAVINGS_CSV_HEADER;

    let source = b"cur://wcontainers02-memory";
    let current_evidence = mem(1024, Observed::Known(256), Some(1));
    let (finding, key) = container_finding_for_memory_observation(source, current_evidence)?;
    let view = container_view(&finding, &key, source)?;
    let safe = container_safe_report(&view)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let price_index = container_price_index(
        "us-east-1",
        "1024",
        "2024-12-31T00:00:00Z",
        "2024-01-01T00:00:00Z",
    )?;
    let price = priced_container(&price_index, "0.75")?;
    let rate_mismatch_index = container_price_index(
        "us-east-1",
        "2",
        "2024-12-31T00:00:00Z",
        "2024-01-01T00:00:00Z",
    )?;
    let rate_mismatch_price = priced_container(&rate_mismatch_index, "0.75")?;
    let priced = mem(1024, Observed::Known(256), Some(1));
    let foreign_region_index = container_price_index(
        "us-west-2",
        "1024",
        "2024-12-31T00:00:00Z",
        "2024-01-01T00:00:00Z",
    )?;
    let foreign_region_price = priced_container(&foreign_region_index, "0.75")?;
    let classification = classify(CheckId::LowRequestedMemory, priced);
    ensure(
        classification
            == Classification::Priced {
                monthly_savings: 768,
            },
        "priced memory classification changed",
    )?;
    ensure(
        eligibility_for_classification(CheckId::LowRequestedMemory, classification)
            == ConsumerEligibility::EligibleForProjection,
        "priced memory classification was not a consumer candidate",
    )?;

    let selected = finding_view.finding().selected_provenance();
    let valid_observation = ContainerObservation::new(ContainerObservationInput {
        resource: &key,
        check: CheckId::LowRequestedMemory,
        evidence: priced,
        source: selected.source(),
        evidence_reference: selected.evidence_reference(),
        period: finding_view.finding().period(),
    });
    let changed_payload_observation = ContainerObservation::new(ContainerObservationInput {
        resource: &key,
        check: CheckId::LowRequestedMemory,
        evidence: mem(2048, Observed::Known(128), Some(1)),
        source: selected.source(),
        evidence_reference: selected.evidence_reference(),
        period: finding_view.finding().period(),
    });
    ensure(
        matches!(
            AdmittedContainerObservation::bind(finding_view, changed_payload_observation),
            Err(RecommendationError::EvidenceMismatch)
        ),
        "changed payload under old evidence provenance passed admission",
    )?;
    let missing_observation = ContainerObservation::new(ContainerObservationInput {
        resource: &key,
        check: CheckId::LowRequestedMemory,
        evidence: mem(1024, Observed::Missing, Some(1)),
        source: selected.source(),
        evidence_reference: selected.evidence_reference(),
        period: finding_view.finding().period(),
    });
    ensure(
        matches!(
            AdmittedContainerObservation::bind(finding_view, missing_observation),
            Err(RecommendationError::EvidenceMismatch)
        ),
        "stale priced provenance passed admission for missing current observation",
    )?;
    let admitted = AdmittedContainerObservation::bind(finding_view, valid_observation)?;
    ensure(
        admitted.classification() == classification,
        "admitted payload did not derive the expected classification",
    )?;
    let (other_finding, other_key) = container_finding_for_rule(
        CheckId::LowRequestedMemory.as_str().as_bytes(),
        b"other-container",
        b"cur://wcontainers02-memory",
        43,
        "AWS::ECS::TaskDefinition",
        "other-container",
    )?;
    let other_view = container_view(&other_finding, &other_key, b"cur://wcontainers02-memory")?;
    let other_finding_view = other_view
        .findings()
        .next()
        .ok_or("other finding missing")?;
    let mut admission_buffer = String::from("admission-prefix");
    let cross_resource = ContainerObservation::new(ContainerObservationInput {
        resource: &other_key,
        check: CheckId::LowRequestedMemory,
        evidence: priced,
        source: selected.source(),
        evidence_reference: selected.evidence_reference(),
        period: finding_view.finding().period(),
    });
    ensure(
        matches!(
            AdmittedContainerObservation::bind(finding_view, cross_resource),
            Err(RecommendationError::EvidenceMismatch)
        ),
        "cross-resource evidence passed admission",
    )?;
    let mismatched_reference = ContainerObservation::new(ContainerObservationInput {
        resource: &key,
        check: CheckId::LowRequestedMemory,
        evidence: priced,
        source: selected.source(),
        evidence_reference: EvidenceReference::from_bytes([99; 32]),
        period: finding_view.finding().period(),
    });
    ensure(
        matches!(
            AdmittedContainerObservation::bind(finding_view, mismatched_reference),
            Err(RecommendationError::EvidenceMismatch)
        ),
        "mismatched evidence reference passed admission",
    )?;
    let mismatched_source = ContainerObservation::new(ContainerObservationInput {
        resource: &key,
        check: CheckId::LowRequestedMemory,
        evidence: priced,
        source: b"cur://other-source",
        evidence_reference: selected.evidence_reference(),
        period: finding_view.finding().period(),
    });
    ensure(
        matches!(
            AdmittedContainerObservation::bind(finding_view, mismatched_source),
            Err(RecommendationError::EvidenceMismatch)
        ),
        "mismatched observation source passed admission",
    )?;
    let mismatched_period = ContainerObservation::new(ContainerObservationInput {
        resource: &key,
        check: CheckId::LowRequestedMemory,
        evidence: priced,
        source: selected.source(),
        evidence_reference: selected.evidence_reference(),
        period: finding_view.finding().period() + 1,
    });
    ensure(
        matches!(
            AdmittedContainerObservation::bind(finding_view, mismatched_period),
            Err(RecommendationError::EvidenceMismatch)
        ),
        "mismatched observation period passed admission",
    )?;
    let rejected_resource_projection = AdmittedContainerObservation::bind(
        other_finding_view,
        ContainerObservation::new(ContainerObservationInput {
            resource: &key,
            check: CheckId::LowRequestedMemory,
            evidence: priced,
            source: selected.source(),
            evidence_reference: selected.evidence_reference(),
            period: finding_view.finding().period(),
        }),
    );
    ensure(
        matches!(
            rejected_resource_projection,
            Err(RecommendationError::EvidenceMismatch)
        ),
        "foreign payload resource was accepted for another finding",
    )?;
    ensure(
        admission_buffer == "admission-prefix",
        "rejected admission mutated the publication buffer",
    )?;
    let recovered_admitted = AdmittedContainerObservation::bind(finding_view, valid_observation)?;
    let admitted_result = assess_and_project_admitted(
        recovered_admitted,
        price,
        BillingPeriod::Monthly,
        &mut admission_buffer,
    );
    ensure(
        admitted_result.classification == classification,
        "valid evidence did not recover after admission rejection",
    )?;
    let admitted_recommendation = admitted_result
        .projection
        .map_err(|error| format!("admitted projection failed: {error}"))?
        .ok_or("admitted priced evidence did not project")?;
    let admitted_csv = encode_savings_csv(&view, &safe, &[admitted_recommendation])?;
    ensure(
        admitted_csv == format!("{SAVINGS_CSV_HEADER}123456789012,768,USD,monthly,known\r\n"),
        "admitted observation did not reach the shared savings publication boundary",
    )?;
    ensure(
        admitted_recommendation
            .amount()
            .map(|amount| amount.as_str())
            == Some("768"),
        "admitted recovery projected an incorrect amount",
    )?;
    ensure(
        admission_buffer == "admission-prefix768",
        "admitted recovery did not publish exactly its own amount",
    )?;

    let mut buffer = String::new();
    let recommendation =
        project_admitted_observation(admitted, price, BillingPeriod::Monthly, &mut buffer)?
            .ok_or("priced classification must project")?;
    let csv = encode_savings_csv(&view, &safe, &[recommendation])?;
    ensure(
        csv == format!("{SAVINGS_CSV_HEADER}123456789012,768,USD,monthly,known\r\n"),
        "valid savings CSV changed",
    )?;
    ensure(
        finding_view.finding().rule_id() == CheckId::LowRequestedMemory.as_str().as_bytes(),
        "memory recommendation was not bound to the memory check ID",
    )?;
    ensure(
        finding_view.resource().id.as_str() == "ecs-task-wcontainers02",
        "memory example changed its resource ID",
    )?;
    ensure(
        recommendation.finding_id() == finding_view.stable_id(),
        "memory recommendation changed its finding ID",
    )?;

    let annual_recommendation =
        SavingsRecommendationInput::new(finding_view, Some("768"), "USD", BillingPeriod::Annual)?;
    ensure(
        matches!(
            BatchRecommendation::new(
                &ContainerAssessment {
                    finding: finding_view,
                    check: CheckId::LowRequestedMemory,
                    evidence: priced,
                    classification: classification,
                },
                annual_recommendation,
                price,
            ),
            Err(RecommendationError::UnsupportedBillingPeriod)
        ),
        "batch intake accepted a manually constructed annual recommendation",
    )?;
    let wrong_currency =
        SavingsRecommendationInput::new(finding_view, Some("768"), "EUR", BillingPeriod::Monthly)?;
    ensure(
        matches!(
            BatchRecommendation::new(
                &ContainerAssessment {
                    finding: finding_view,
                    check: CheckId::LowRequestedMemory,
                    evidence: priced,
                    classification: classification,
                },
                wrong_currency,
                price,
            ),
            Err(RecommendationError::PriceMismatch)
        ),
        "batch intake accepted a currency that differs from its USD price",
    )?;
    let wrong_amount =
        SavingsRecommendationInput::new(finding_view, Some("896"), "USD", BillingPeriod::Monthly)?;
    let wrong_amount_price = priced_container(&price_index, "0.875")?;
    ensure(
        matches!(
            BatchRecommendation::new(
                &ContainerAssessment {
                    finding: finding_view,
                    check: CheckId::LowRequestedMemory,
                    evidence: priced,
                    classification: classification,
                },
                wrong_amount,
                wrong_amount_price,
            ),
            Err(RecommendationError::PriceMismatch)
        ),
        "batch intake accepted a quoted amount that differs from its classification",
    )?;
    let mut annual_buffer = String::from("caller-prefix");
    ensure(
        matches!(
            project_recommendation(
                &ContainerAssessment {
                    finding: finding_view,
                    check: CheckId::LowRequestedMemory,
                    evidence: priced,
                    classification: classification,
                },
                &ProjectionContext {
                    price: price,
                    period: BillingPeriod::Annual,
                },
                &mut annual_buffer,
            ),
            Err(RecommendationError::UnsupportedBillingPeriod)
        ),
        "monthly savings were published with an annual period",
    )?;
    ensure(
        annual_buffer == "caller-prefix",
        "rejected non-monthly period mutated the amount buffer",
    )?;
    let mut repeat_buffer = String::new();
    let repeat = project_recommendation(
        &ContainerAssessment {
            finding: finding_view,
            check: CheckId::LowRequestedMemory,
            evidence: priced,
            classification: classification,
        },
        &ProjectionContext {
            price: price,
            period: BillingPeriod::Monthly,
        },
        &mut repeat_buffer,
    )?
    .ok_or("priced classification must project")?;
    let first = BatchRecommendation::new(
        &ContainerAssessment {
            finding: finding_view,
            check: CheckId::LowRequestedMemory,
            evidence: priced,
            classification: classification,
        },
        recommendation,
        price,
    )?;
    let second = BatchRecommendation::new(
        &ContainerAssessment {
            finding: finding_view,
            check: CheckId::LowRequestedMemory,
            evidence: priced,
            classification: classification,
        },
        repeat,
        price,
    )?;
    let deduplicated = deduplicate_batch(&[first, second])?;
    ensure(deduplicated.len() == 1, "exact duplicate was not collapsed")?;
    let deduplicated_recommendation = deduplicated.first().ok_or("deduplicated result missing")?;
    ensure(
        deduplicated_recommendation.finding_id() == finding_view.stable_id(),
        "deduplicated recommendation changed its finding ID",
    )?;
    ensure(
        deduplicated_recommendation.evidence_reference() == recommendation.evidence_reference(),
        "deduplicated recommendation changed its evidence identity",
    )?;
    let repeated_csv = encode_savings_csv(&view, &safe, &deduplicated)?;
    ensure(repeated_csv == csv, "deduplicated savings CSV changed")?;

    let conflicting_classification = classify(
        CheckId::LowRequestedMemory,
        mem(1024, Observed::Known(128), Some(1)),
    );
    let mut conflict_buffer = String::new();
    let conflict_price = priced_container(&price_index, "0.875")?;
    let conflicting = project_recommendation(
        &ContainerAssessment {
            finding: finding_view,
            check: CheckId::LowRequestedMemory,
            evidence: mem(1024, Observed::Known(128), Some(1)),
            classification: conflicting_classification,
        },
        &ProjectionContext {
            price: conflict_price,
            period: BillingPeriod::Monthly,
        },
        &mut conflict_buffer,
    )?
    .ok_or("conflicting classification must project")?;
    let conflict = BatchRecommendation::new(
        &ContainerAssessment {
            finding: finding_view,
            check: CheckId::LowRequestedMemory,
            evidence: mem(1024, Observed::Known(128), Some(1)),
            classification: conflicting_classification,
        },
        conflicting,
        conflict_price,
    )?;
    ensure(
        matches!(
            deduplicate_batch(&[first, conflict]),
            Err(RecommendationError::ConflictingAmount { .. })
        ),
        "conflicting amount was not rejected",
    )?;

    let mut rejected_buffer = String::from("caller-prefix");
    let rejected = project_recommendation(
        &ContainerAssessment {
            finding: finding_view,
            check: CheckId::LowRequestedMemory,
            evidence: priced,
            classification: classification,
        },
        &ProjectionContext {
            price: rate_mismatch_price,
            period: BillingPeriod::Monthly,
        },
        &mut rejected_buffer,
    );
    ensure(
        matches!(rejected, Err(RecommendationError::PriceMismatch)),
        "mismatched price was not rejected",
    )?;
    ensure(
        rejected_buffer == "caller-prefix",
        "rejected projection changed earlier buffer contents",
    )?;
    let foreign_region_rejected = project_recommendation(
        &ContainerAssessment {
            finding: finding_view,
            check: CheckId::LowRequestedMemory,
            evidence: priced,
            classification: classification,
        },
        &ProjectionContext {
            price: foreign_region_price,
            period: BillingPeriod::Monthly,
        },
        &mut rejected_buffer,
    );
    ensure(
        matches!(
            foreign_region_rejected,
            Err(RecommendationError::PriceMismatch)
        ),
        "foreign-region price was accepted",
    )?;

    let recovered_csv = {
        let recovered = project_recommendation(
            &ContainerAssessment {
                finding: finding_view,
                check: CheckId::LowRequestedMemory,
                evidence: priced,
                classification: classification,
            },
            &ProjectionContext {
                price: price,
                period: BillingPeriod::Monthly,
            },
            &mut rejected_buffer,
        )?
        .ok_or("priced classification must project")?;
        ensure(
            recovered.amount().map(|amount| amount.as_str()) == Some("768"),
            "reused buffer published a stale or duplicated amount",
        )?;
        encode_savings_csv(&view, &safe, &[recovered])?
    };
    ensure(
        rejected_buffer == "caller-prefix768",
        "successful projection did not preserve earlier buffer contents",
    )?;
    ensure(recovered_csv == csv, "recovered savings CSV changed")?;
    Ok(())
}

#[test]
fn incomplete_sample_evidence_cannot_publish_savings() -> Result<(), Box<dyn Error>> {
    let source = b"cur://wcontainers02-memory";
    let price_index = container_price_index(
        "us-east-1",
        "1024",
        "2024-12-31T00:00:00Z",
        "2024-01-01T00:00:00Z",
    )?;
    let price = priced_container(&price_index, "0.75")?;
    let priced = mem(1024, Observed::Known(256), Some(1));
    for evidence in [
        ContainerEvidence {
            memory_window_sample_count: Observed::Missing,
            ..priced
        },
        ContainerEvidence {
            memory_window_sample_count: Observed::Partial,
            ..priced
        },
        ContainerEvidence {
            p95_sample_count: Observed::Missing,
            ..priced
        },
        ContainerEvidence {
            p95_sample_count: Observed::Partial,
            ..priced
        },
        ContainerEvidence {
            memory_window_required_sample_count: Observed::Missing,
            ..priced
        },
        ContainerEvidence {
            memory_window_required_sample_count: Observed::Partial,
            ..priced
        },
        ContainerEvidence {
            p95_required_sample_count: Observed::Missing,
            ..priced
        },
        ContainerEvidence {
            p95_required_sample_count: Observed::Partial,
            ..priced
        },
    ] {
        let (rejected_finding, rejected_key) =
            container_finding_for_memory_observation(source, evidence)?;
        let rejected_view = container_view(&rejected_finding, &rejected_key, source)?;
        let rejected_finding_view = rejected_view
            .findings()
            .next()
            .ok_or("rejected evidence finding missing")?;
        let selected = rejected_finding_view.finding().selected_provenance();
        let observation = ContainerObservation::new(ContainerObservationInput {
            resource: &rejected_key,
            check: CheckId::LowRequestedMemory,
            evidence,
            source: selected.source(),
            evidence_reference: selected.evidence_reference(),
            period: rejected_finding_view.finding().period(),
        });
        let admitted = AdmittedContainerObservation::bind(rejected_finding_view, observation)?;
        let mut output = String::from("prior-output");
        let result =
            assess_and_project_admitted(admitted, price, BillingPeriod::Monthly, &mut output);
        ensure(
            result.classification
                == Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
            "missing sample evidence was assessed at the consuming boundary",
        )?;
        ensure(
            matches!(result.projection, Ok(None)),
            "missing sample evidence produced a consumer recommendation",
        )?;
        ensure(
            output == "prior-output",
            "missing sample evidence published partial savings",
        )?;
    }

    Ok(())
}

#[test]
fn rejected_coverage_preserves_published_savings_and_recovers() -> Result<(), Box<dyn Error>> {
    let source = b"cur://wcontainers02-memory";
    let current_evidence = mem(1024, Observed::Known(256), Some(1));
    let (finding, key) = container_finding_for_memory_observation(source, current_evidence)?;
    let view = container_view(&finding, &key, source)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let price_index = container_price_index(
        "us-east-1",
        "1024",
        "2024-12-31T00:00:00Z",
        "2024-01-01T00:00:00Z",
    )?;
    let price = priced_container(&price_index, "0.75")?;
    let priced = current_evidence;
    let classification = classify(CheckId::LowRequestedMemory, priced);
    let selected = finding_view.finding().selected_provenance();
    let valid_observation = ContainerObservation::new(ContainerObservationInput {
        resource: &key,
        check: CheckId::LowRequestedMemory,
        evidence: priced,
        source: selected.source(),
        evidence_reference: selected.evidence_reference(),
        period: finding_view.finding().period(),
    });
    let admitted = AdmittedContainerObservation::bind(finding_view, valid_observation)?;
    let mut current_buffer = String::from("caller-prefix");
    {
        let initial_result = assess_and_project_admitted(
            admitted,
            price,
            BillingPeriod::Monthly,
            &mut current_buffer,
        );
        ensure(
            initial_result.classification == classification,
            "initial current memory observation changed its classification",
        )?;
        let initial_recommendation = initial_result
            .projection
            .map_err(|error| format!("initial memory recommendation failed: {error}"))?
            .ok_or("initial current memory evidence did not project")?;
        ensure(
            initial_recommendation.finding_id() == finding_view.stable_id(),
            "initial memory recommendation changed its finding ID",
        )?;
        ensure(
            initial_recommendation.evidence_reference()
                == finding_view
                    .finding()
                    .selected_provenance()
                    .evidence_reference(),
            "initial memory recommendation changed its evidence identity",
        )?;
        ensure(
            initial_recommendation
                .amount()
                .map(|amount| amount.as_str())
                == Some("768"),
            "initial current memory observation published the wrong savings",
        )?;
    }
    for evidence in [
        ContainerEvidence {
            memory_window_sample_count: Observed::Missing,
            ..mem(1024, Observed::Known(256), Some(1))
        },
        ContainerEvidence {
            memory_window_sample_count: Observed::Partial,
            ..mem(1024, Observed::Known(256), Some(1))
        },
        ContainerEvidence {
            p95_sample_count: Observed::Missing,
            ..mem(1024, Observed::Known(256), Some(1))
        },
        ContainerEvidence {
            p95_sample_count: Observed::Partial,
            ..mem(1024, Observed::Known(256), Some(1))
        },
    ] {
        let rejected = assess_and_project_recommendation(
            finding_view,
            CheckId::LowRequestedMemory,
            evidence,
            &ProjectionContext {
                price: price,
                period: BillingPeriod::Monthly,
            },
            &mut current_buffer,
        );
        ensure(
            rejected.classification
                == Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
            "missing or partial sample evidence retained a priced classification",
        )?;
        ensure(
            matches!(rejected.projection, Ok(None)),
            "unbound missing or partial sample evidence was accepted",
        )?;
        ensure(
            current_buffer == "caller-prefix768",
            "rejected sample evidence changed the publication buffer",
        )?;
    }
    let changed_eligible = ContainerObservation::new(ContainerObservationInput {
        resource: &key,
        check: CheckId::LowRequestedMemory,
        evidence: mem(2048, Observed::Known(128), Some(1)),
        source: selected.source(),
        evidence_reference: selected.evidence_reference(),
        period: finding_view.finding().period(),
    });
    ensure(
        matches!(
            project_observation(
                finding_view,
                changed_eligible,
                price,
                BillingPeriod::Monthly,
                &mut current_buffer,
            ),
            Err(RecommendationError::EvidenceMismatch)
        ),
        "changed but still-priced memory evidence passed after publication",
    )?;
    let changed_consumer_result = assess_and_project_recommendation(
        finding_view,
        CheckId::LowRequestedMemory,
        mem(896, Observed::Known(128), Some(1)),
        &ProjectionContext {
            price: price,
            period: BillingPeriod::Monthly,
        },
        &mut current_buffer,
    );
    ensure(
        matches!(
            changed_consumer_result.projection,
            Err(RecommendationError::EvidenceMismatch)
        ),
        "direct consumer projected changed savings against old finding provenance",
    )?;
    ensure(
        current_buffer == "caller-prefix768",
        "rejected changed memory evidence altered prior caller output",
    )?;
    current_buffer.truncate("caller-prefix".len());
    for incomplete_coverage in [
        || ContainerEvidence {
            memory_window_sample_count: Observed::Missing,
            ..mem(1024, Observed::Known(256), Some(1))
        },
        || ContainerEvidence {
            memory_window_sample_count: Observed::Partial,
            ..mem(1024, Observed::Known(256), Some(1))
        },
        || ContainerEvidence {
            memory_window_required_sample_count: Observed::Missing,
            ..mem(1024, Observed::Known(256), Some(1))
        },
        || ContainerEvidence {
            memory_window_required_sample_count: Observed::Partial,
            ..mem(1024, Observed::Known(256), Some(1))
        },
        || ContainerEvidence {
            p95_sample_count: Observed::Missing,
            ..mem(1024, Observed::Known(256), Some(1))
        },
        || ContainerEvidence {
            p95_sample_count: Observed::Partial,
            ..mem(1024, Observed::Known(256), Some(1))
        },
        || ContainerEvidence {
            p95_required_sample_count: Observed::Missing,
            ..mem(1024, Observed::Known(256), Some(1))
        },
        || ContainerEvidence {
            p95_required_sample_count: Observed::Partial,
            ..mem(1024, Observed::Known(256), Some(1))
        },
        || ContainerEvidence {
            memory_window_covered_day_count: Observed::Missing,
            ..mem(1024, Observed::Known(256), Some(1))
        },
        || ContainerEvidence {
            memory_window_covered_day_count: Observed::Partial,
            ..mem(1024, Observed::Known(256), Some(1))
        },
        || ContainerEvidence {
            p95_covered_day_count: Observed::Missing,
            ..mem(1024, Observed::Known(256), Some(1))
        },
        || ContainerEvidence {
            memory_window_covered_day_count: Observed::Partial,
            ..mem(1024, Observed::Known(256), Some(1))
        },
        || ContainerEvidence {
            p95_covered_day_count: Observed::Partial,
            ..mem(1024, Observed::Known(256), Some(1))
        },
    ]
    .into_iter()
    .map(|make| make())
    {
        let incomplete_result = assess_and_project_recommendation(
            finding_view,
            CheckId::LowRequestedMemory,
            incomplete_coverage,
            &ProjectionContext {
                price: price,
                period: BillingPeriod::Monthly,
            },
            &mut current_buffer,
        );
        ensure(
            incomplete_result.classification
                == Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
            "incomplete sample coverage reused a priced memory classification",
        )?;
        ensure(
            incomplete_result.eligibility
                == ConsumerEligibility::Withheld(Withheld::NotAssessed(
                    NotAssessedReason::IncompleteWindow,
                )),
            "incomplete sample coverage remained eligible for projection",
        )?;
        ensure(
            matches!(incomplete_result.projection, Ok(None)),
            "incomplete sample coverage was accepted against stale finding provenance",
        )?;
        ensure(
            current_buffer == "caller-prefix",
            "incomplete sample coverage changed prior caller output",
        )?;
    }
    let missing_result = assess_and_project_recommendation(
        finding_view,
        CheckId::LowRequestedMemory,
        mem(1024, Observed::Missing, Some(1)),
        &ProjectionContext {
            price: price,
            period: BillingPeriod::Monthly,
        },
        &mut current_buffer,
    );
    ensure(
        missing_result.classification
            == Classification::NotAssessed(NotAssessedReason::MissingP95Usage),
        "missing current memory observation reused the previous classification",
    )?;
    ensure(
        missing_result.eligibility
            == ConsumerEligibility::Withheld(Withheld::NotAssessed(
                NotAssessedReason::MissingP95Usage,
            )),
        "missing current memory observation remained eligible for projection",
    )?;
    ensure(
        matches!(missing_result.projection, Ok(None)),
        "missing current memory observation reached the savings consumer",
    )?;
    ensure(
        current_buffer == "caller-prefix",
        "missing current memory observation changed prior caller output",
    )?;
    let recovered_result = assess_and_project_recommendation(
        finding_view,
        CheckId::LowRequestedMemory,
        priced,
        &ProjectionContext {
            price: price,
            period: BillingPeriod::Monthly,
        },
        &mut current_buffer,
    );
    ensure(
        recovered_result.classification == classification,
        "valid current memory evidence failed to recover",
    )?;
    let recovered_recommendation = recovered_result
        .projection
        .map_err(|error| format!("recovered memory recommendation failed: {error}"))?
        .ok_or("recovered memory evidence did not project")?;
    ensure(
        recovered_recommendation
            .amount()
            .map(|amount| amount.as_str())
            == Some("768"),
        "recovery emitted stale or duplicated memory savings",
    )?;
    ensure(
        recovered_recommendation.finding_id() == finding_view.stable_id(),
        "recovered memory recommendation changed its finding ID",
    )?;
    ensure(
        current_buffer == "caller-prefix768",
        "recovered memory projection did not append exactly the current amount",
    )?;

    let overflow_result = assess_and_project_recommendation(
        finding_view,
        CheckId::LowRequestedMemory,
        mem(i128::MAX, Observed::Known(0), Some(2)),
        &ProjectionContext {
            price: price,
            period: BillingPeriod::Monthly,
        },
        &mut current_buffer,
    );
    ensure(
        overflow_result.classification
            == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
        "overflowing current memory price was not rejected",
    )?;
    ensure(
        overflow_result.eligibility
            == ConsumerEligibility::Withheld(Withheld::NotAssessed(
                NotAssessedReason::ArithmeticOverflow,
            )),
        "overflowing current memory price remained eligible for projection",
    )?;
    ensure(
        matches!(overflow_result.projection, Ok(None)),
        "overflowing current memory price reached the savings consumer",
    )?;
    ensure(
        current_buffer == "caller-prefix768",
        "overflowing current memory price changed prior caller output",
    )?;

    Ok(())
}

#[test]
fn zero_rate_preserves_zero_savings_through_csv() -> Result<(), Box<dyn Error>> {
    use inventory_assessment::report::csv::savings::SAVINGS_CSV_HEADER;
    let priced = mem(1024, Observed::Known(256), Some(1));
    let zero_rate_index = container_price_index(
        "us-east-1",
        "0",
        "2024-12-31T00:00:00Z",
        "2024-01-01T00:00:00Z",
    )?;
    let zero_rate_price = priced_container(&zero_rate_index, "0.75")?;
    let zero_rate_evidence = ContainerEvidence {
        memory_rate_per_mib_month: Some(0),
        ..priced
    };
    let zero_rate_source = b"cur://wcontainers02-zero-rate";
    let (zero_rate_finding, zero_rate_key) =
        container_finding_for_memory_observation(zero_rate_source, zero_rate_evidence)?;
    let zero_rate_view = container_view(&zero_rate_finding, &zero_rate_key, zero_rate_source)?;
    let zero_rate_finding_view = zero_rate_view
        .findings()
        .next()
        .ok_or("zero-rate finding missing")?;
    let zero_rate_safe = container_safe_report(&zero_rate_view)?;
    let zero_rate_classification = classify(CheckId::LowRequestedMemory, zero_rate_evidence);
    ensure(
        zero_rate_classification == Classification::Priced { monthly_savings: 0 },
        "zero unit rate was not classified as exactly zero savings",
    )?;
    let mut zero_rate_buffer = String::new();
    let zero_rate_result = assess_and_project_recommendation(
        zero_rate_finding_view,
        CheckId::LowRequestedMemory,
        zero_rate_evidence,
        &ProjectionContext {
            price: zero_rate_price,
            period: BillingPeriod::Monthly,
        },
        &mut zero_rate_buffer,
    );
    ensure(
        zero_rate_result.classification == zero_rate_classification,
        "current zero-rate evidence changed its classification",
    )?;
    ensure(
        zero_rate_result.eligibility == ConsumerEligibility::EligibleForProjection,
        "zero-rate priced evidence was withheld by the consumer",
    )?;
    let zero_recommendation = zero_rate_result
        .projection
        .map_err(|error| format!("zero-rate recommendation failed: {error}"))?
        .ok_or("zero-rate priced evidence did not project")?;
    ensure(
        zero_recommendation.amount().map(|amount| amount.as_str()) == Some("0"),
        "zero-rate recommendation did not preserve its zero amount",
    )?;
    let zero_batch = BatchRecommendation::new(
        &ContainerAssessment {
            finding: zero_rate_finding_view,
            check: CheckId::LowRequestedMemory,
            evidence: zero_rate_evidence,
            classification: zero_rate_classification,
        },
        zero_recommendation,
        zero_rate_price,
    )?;
    let zero_deduplicated = deduplicate_batch(&[zero_batch])?;
    ensure(
        zero_deduplicated.len() == 1,
        "zero recommendation was discarded",
    )?;
    let zero_csv = encode_savings_csv(&zero_rate_view, &zero_rate_safe, &zero_deduplicated)?;
    ensure(
        zero_csv == format!("{SAVINGS_CSV_HEADER}123456789012,0,USD,monthly,known\r\n"),
        "zero savings recommendation changed at CSV boundary",
    )?;

    Ok(())
}

#[test]
fn distinct_rules_use_distinct_finding_ids_and_batch_rows() -> Result<(), Box<dyn Error>> {
    use inventory_assessment::report::csv::savings::SAVINGS_CSV_HEADER;

    let memory_source = b"cur://wcontainers02-memory";
    let memory_evidence = mem(1024, Observed::Known(256), Some(1));
    let (memory, memory_key) = container_finding_for_observation_with_subject(
        CheckId::LowRequestedMemory,
        memory_evidence,
        memory_source,
        "AWS::ECS::TaskDefinition",
        "ecs-task-wcontainers02",
        "ecs-task-wcontainers02",
        ContainerScope {
            account: "123456789012",
            region: "us-east-1",
            amount_micros: 12_500_000,
        },
    )?;
    let reserved_source = b"cur://wcontainers02-reserved";
    let reserved_evidence = svc(3, Observed::Known(0), Some(10));
    let (reserved, reserved_key) = container_finding_for_observation_with_subject(
        CheckId::UnscheduledReservedCapacity,
        reserved_evidence,
        reserved_source,
        "AWS::ECS::Service",
        "ecs-container-wcontainers02",
        "ecs-container-wcontainers02",
        ContainerScope {
            account: "123456789012",
            region: "us-east-1",
            amount_micros: 12_500_000,
        },
    )?;
    let view = container_view_pair(
        &memory,
        &memory_key,
        b"cur://wcontainers02-memory",
        &reserved,
        &reserved_key,
        b"cur://wcontainers02-reserved",
    )?;
    let safe = container_safe_report(&view)?;
    let memory_view = view
        .findings()
        .find(|finding| {
            finding.finding().rule_id() == CheckId::LowRequestedMemory.as_str().as_bytes()
        })
        .ok_or("memory finding missing")?;
    let reserved_view = view
        .findings()
        .find(|finding| {
            finding.finding().rule_id() == CheckId::UnscheduledReservedCapacity.as_str().as_bytes()
        })
        .ok_or("reservation finding missing")?;
    let memory_price_index = container_price_index(
        "us-east-1",
        "1024",
        "2024-12-31T00:00:00Z",
        "2024-01-01T00:00:00Z",
    )?;
    let memory_price = priced_container(&memory_price_index, "0.75")?;
    let reserved_price_index = container_price_index(
        "us-east-1",
        "10",
        "2024-12-31T00:00:00Z",
        "2024-01-01T00:00:00Z",
    )?;
    let reserved_price = priced_container(&reserved_price_index, "3")?;
    let memory_classification = classify(
        CheckId::LowRequestedMemory,
        mem(1024, Observed::Known(256), Some(1)),
    );
    ensure(
        memory_classification
            == Classification::Priced {
                monthly_savings: 768,
            },
        "memory example did not retain its priced component",
    )?;
    let reserved_classification = classify(
        CheckId::UnscheduledReservedCapacity,
        svc(3, Observed::Known(0), Some(10)),
    );
    ensure(
        reserved_classification
            == Classification::Priced {
                monthly_savings: 30,
            },
        "reserved capacity classification changed",
    )?;
    ensure(
        eligibility_for_classification(CheckId::LowRequestedMemory, memory_classification)
            == ConsumerEligibility::EligibleForProjection,
        "priced memory classification was not eligible for consumer projection",
    )?;
    let mut memory_buffer = String::new();
    ensure(
        eligibility_for_classification(
            CheckId::UnscheduledReservedCapacity,
            reserved_classification,
        ) == ConsumerEligibility::Withheld(Withheld::UnsupportedPriceUnit),
        "reserved capacity was eligible without a supported price unit",
    )?;
    let mut reserved_buffer = String::new();
    let memory_recommendation = project_recommendation(
        &ContainerAssessment {
            finding: memory_view,
            check: CheckId::LowRequestedMemory,
            evidence: mem(1024, Observed::Known(256), Some(1)),
            classification: memory_classification,
        },
        &ProjectionContext {
            price: memory_price,
            period: BillingPeriod::Monthly,
        },
        &mut memory_buffer,
    )?
    .ok_or("memory recommendation missing")?;
    ensure(
        matches!(
            project_recommendation(
                &ContainerAssessment {
                    finding: reserved_view,
                    check: CheckId::UnscheduledReservedCapacity,
                    evidence: svc(3, Observed::Known(0), Some(10)),
                    classification: reserved_classification,
                },
                &ProjectionContext {
                    price: reserved_price,
                    period: BillingPeriod::Monthly,
                },
                &mut reserved_buffer,
            ),
            Err(RecommendationError::UnsupportedPriceUnit)
        ),
        "unrelated GB-month price was accepted for reserved task capacity",
    )?;
    ensure(
        reserved_buffer.is_empty(),
        "rejected reservation changed the output buffer",
    )?;
    ensure(
        reserved_view.finding().rule_id()
            == CheckId::UnscheduledReservedCapacity.as_str().as_bytes(),
        "reservation example was not bound to the reservation check ID",
    )?;
    ensure(
        reserved_view.resource().id.as_str() == "ecs-container-wcontainers02",
        "reservation example changed its resource ID",
    )?;
    ensure(
        reserved_view.stable_id() == reserved.stable_id(),
        "reservation example changed its finding ID",
    )?;
    ensure(
        reserved_view
            .finding()
            .selected_provenance()
            .evidence_reference()
            == reserved.selected_provenance().evidence_reference(),
        "reservation example changed its evidence identity",
    )?;
    let duplicate_reservation = svc(3, Observed::Known(0), Some(10));
    let mut duplicate_reservation_buffer = String::from("caller-prefix");
    for evidence in [duplicate_reservation, duplicate_reservation] {
        let current = assess_and_project_recommendation(
            reserved_view,
            CheckId::UnscheduledReservedCapacity,
            evidence,
            &ProjectionContext {
                price: reserved_price,
                period: BillingPeriod::Monthly,
            },
            &mut duplicate_reservation_buffer,
        );
        ensure(
            current.classification == reserved_classification,
            "duplicate reservation changed the classified evidence",
        )?;
        ensure(
            current.eligibility == ConsumerEligibility::Withheld(Withheld::UnsupportedPriceUnit),
            "duplicate reservation lost its explicit unpriced reason",
        )?;
        ensure(
            matches!(
                current.projection,
                Err(RecommendationError::UnsupportedPriceUnit)
            ),
            "duplicate reservation entered the savings batch despite unsupported units",
        )?;
        ensure(
            duplicate_reservation_buffer == "caller-prefix",
            "duplicate reservation changed prior caller output",
        )?;
    }
    let forged_reservation =
        SavingsRecommendationInput::new(reserved_view, Some("30"), "USD", BillingPeriod::Monthly)?;
    ensure(
        forged_reservation.finding_id() == reserved_view.stable_id(),
        "reservation batch candidate changed its finding ID",
    )?;
    ensure(
        forged_reservation.evidence_reference()
            == reserved_view
                .finding()
                .selected_provenance()
                .evidence_reference(),
        "reservation batch candidate changed its evidence identity",
    )?;
    for _ in 0..2 {
        ensure(
            matches!(
                BatchRecommendation::new(
                    &ContainerAssessment {
                        finding: reserved_view,
                        check: CheckId::UnscheduledReservedCapacity,
                        evidence: duplicate_reservation,
                        classification: reserved_classification,
                    },
                    forged_reservation,
                    reserved_price,
                ),
                Err(RecommendationError::UnsupportedPriceUnit)
            ),
            "duplicate reservation entered batch intake without a supported unit",
        )?;
        ensure(
            duplicate_reservation_buffer == "caller-prefix",
            "rejected reservation changed prior caller output",
        )?;
        ensure(
            reserved_buffer.is_empty(),
            "rejected reservation batch candidate partially published savings",
        )?;
    }
    for (safety, reason) in [
        (
            CleanupSafety::ProtectionEnabled,
            ExclusionReason::ProtectionEnabled,
        ),
        (
            CleanupSafety::RetentionActive,
            ExclusionReason::RetentionPolicyActive,
        ),
    ] {
        let mut evidence = svc(3, Observed::Known(0), Some(10));
        evidence.cleanup_safety = safety;
        let classification = classify(CheckId::UnscheduledReservedCapacity, evidence);
        ensure(
            classification == Classification::Excluded { reason },
            "protected or retained reservation was not excluded",
        )?;
        ensure(
            eligibility_for_classification(CheckId::UnscheduledReservedCapacity, classification)
                == ConsumerEligibility::Withheld(Withheld::Excluded(reason)),
            "protected or retained reservation received cleanup guidance",
        )?;
        ensure(
            project_recommendation(
                &ContainerAssessment {
                    finding: reserved_view,
                    check: CheckId::UnscheduledReservedCapacity,
                    evidence: evidence,
                    classification: classification,
                },
                &ProjectionContext {
                    price: reserved_price,
                    period: BillingPeriod::Monthly,
                },
                &mut reserved_buffer,
            )?
            .is_none(),
            "protected or retained reservation reached savings publication",
        )?;
        ensure(
            reserved_buffer.is_empty(),
            "withheld reservation changed output buffer",
        )?;
    }

    let mut unknown = svc(3, Observed::Known(0), Some(10));
    unknown.cleanup_safety = CleanupSafety::Unknown;
    let unknown_classification = classify(CheckId::UnscheduledReservedCapacity, unknown);
    ensure(
        unknown_classification
            == Classification::NotAssessed(NotAssessedReason::MissingCleanupSafety),
        "unknown cleanup safety was treated as actionable",
    )?;
    ensure(
        eligibility_for_classification(
            CheckId::UnscheduledReservedCapacity,
            unknown_classification,
        ) == ConsumerEligibility::Withheld(Withheld::NotAssessed(
            NotAssessedReason::MissingCleanupSafety,
        )),
        "unknown cleanup safety received cleanup guidance",
    )?;
    ensure(
        project_recommendation(
            &ContainerAssessment {
                finding: reserved_view,
                check: CheckId::UnscheduledReservedCapacity,
                evidence: unknown,
                classification: unknown_classification,
            },
            &ProjectionContext {
                price: reserved_price,
                period: BillingPeriod::Monthly,
            },
            &mut reserved_buffer,
        )?
        .is_none(),
        "unknown cleanup safety reached savings publication",
    )?;
    ensure(
        reserved_buffer.is_empty(),
        "unknown safety changed output buffer",
    )?;

    let recovered = svc(3, Observed::Known(0), Some(10));
    let recovered_classification = classify(CheckId::UnscheduledReservedCapacity, recovered);
    ensure(
        recovered_classification
            == Classification::Priced {
                monthly_savings: 30,
            },
        "clear cleanup safety did not recover the reservation classification",
    )?;
    ensure(
        eligibility_for_classification(
            CheckId::UnscheduledReservedCapacity,
            recovered_classification,
        ) == ConsumerEligibility::Withheld(Withheld::UnsupportedPriceUnit),
        "recovered reservation eligibility ignored unsupported units",
    )?;
    ensure(
        matches!(
            project_recommendation(
                &ContainerAssessment {
                    finding: reserved_view,
                    check: CheckId::UnscheduledReservedCapacity,
                    evidence: recovered,
                    classification: recovered_classification,
                },
                &ProjectionContext {
                    price: reserved_price,
                    period: BillingPeriod::Monthly,
                },
                &mut reserved_buffer,
            ),
            Err(RecommendationError::UnsupportedPriceUnit)
        ),
        "recovered reservation was not rejected by the actual pricing consumer",
    )?;
    ensure(
        reserved_buffer.is_empty(),
        "recovery emitted unsupported savings",
    )?;
    ensure(
        memory_view.finding().subject_key() == memory_view.resource().id.as_str().as_bytes()
            && reserved_view.finding().subject_key()
                == reserved_view.resource().id.as_str().as_bytes(),
        "container finding subject keys did not match their resource IDs",
    )?;
    ensure(
        memory_view.stable_id() != reserved_view.stable_id(),
        "distinct rules shared a finding ID",
    )?;
    ensure(
        memory_view.resource().id.as_str() == "ecs-task-wcontainers02"
            && reserved_view.resource().id.as_str() == "ecs-container-wcontainers02",
        "container checks were not bound to their distinct resource IDs",
    )?;
    let batch = [BatchRecommendation::new(
        &ContainerAssessment {
            finding: memory_view,
            check: CheckId::LowRequestedMemory,
            evidence: mem(1024, Observed::Known(256), Some(1)),
            classification: memory_classification,
        },
        memory_recommendation,
        memory_price,
    )?];
    let unique = deduplicate_batch(&batch)?;
    ensure(unique.len() == 1, "memory recommendation was not retained")?;
    let csv = encode_savings_csv(&view, &safe, &unique)?;
    ensure(
        csv == format!("{SAVINGS_CSV_HEADER}123456789012,768,USD,monthly,known\r\n"),
        "memory savings CSV changed after unsupported reservation pricing was withheld",
    )?;
    Ok(())
}

#[test]
fn same_subject_in_different_resource_scopes_survives_batch() -> Result<(), Box<dyn Error>> {
    use inventory_assessment::report::csv::savings::SAVINGS_CSV_HEADER;

    let rule_id = CheckId::LowRequestedMemory;
    let evidence = mem(1024, Observed::Known(256), Some(1));
    let (first, first_key) = container_finding_for_observation_in_scope(
        rule_id,
        evidence,
        b"cur://wcontainers02-scope-a",
        "AWS::ECS::TaskDefinition",
        "shared-container",
        ContainerScope {
            account: "123456789012",
            region: "us-east-1",
            amount_micros: 12_500_000,
        },
    )?;
    let (second, second_key) = container_finding_for_observation_in_scope(
        rule_id,
        evidence,
        b"cur://wcontainers02-scope-b",
        "AWS::ECS::TaskDefinition",
        "shared-container",
        ContainerScope {
            account: "210987654321",
            region: "us-west-2",
            amount_micros: 12_500_000,
        },
    )?;
    let view = container_view_pair(
        &first,
        &first_key,
        b"cur://wcontainers02-scope-a",
        &second,
        &second_key,
        b"cur://wcontainers02-scope-b",
    )?;
    let safe = container_safe_report(&view)?;
    let first_view = view
        .findings()
        .find(|finding| finding.finding().evidence_source() == b"cur://wcontainers02-scope-a")
        .ok_or("first scoped finding missing")?;
    let second_view = view
        .findings()
        .find(|finding| finding.finding().evidence_source() == b"cur://wcontainers02-scope-b")
        .ok_or("second scoped finding missing")?;
    ensure(
        first_view.finding().subject_key() == second_view.finding().subject_key(),
        "resource scopes unexpectedly changed the subject",
    )?;
    ensure(
        first_view.resource() != second_view.resource(),
        "resource scopes unexpectedly shared a resource",
    )?;
    let classification = classify(
        CheckId::LowRequestedMemory,
        mem(1024, Observed::Known(256), Some(1)),
    );
    let first_price_index = container_price_index(
        "us-east-1",
        "1024",
        "2024-12-31T00:00:00Z",
        "2024-01-01T00:00:00Z",
    )?;
    let first_price = priced_container(&first_price_index, "0.75")?;
    let second_price_index = container_price_index(
        "us-west-2",
        "1024",
        "2024-12-31T00:00:00Z",
        "2024-01-01T00:00:00Z",
    )?;
    let second_price = priced_container(&second_price_index, "0.75")?;
    let mut first_buffer = String::new();
    let mut second_buffer = String::new();
    let first_recommendation = project_recommendation(
        &ContainerAssessment {
            finding: first_view,
            check: CheckId::LowRequestedMemory,
            evidence: mem(1024, Observed::Known(256), Some(1)),
            classification: classification,
        },
        &ProjectionContext {
            price: first_price,
            period: BillingPeriod::Monthly,
        },
        &mut first_buffer,
    )?
    .ok_or("first scoped recommendation missing")?;
    let second_recommendation = project_recommendation(
        &ContainerAssessment {
            finding: second_view,
            check: CheckId::LowRequestedMemory,
            evidence: mem(1024, Observed::Known(256), Some(1)),
            classification: classification,
        },
        &ProjectionContext {
            price: second_price,
            period: BillingPeriod::Monthly,
        },
        &mut second_buffer,
    )?
    .ok_or("second scoped recommendation missing")?;
    let batch = [
        BatchRecommendation::new(
            &ContainerAssessment {
                finding: first_view,
                check: CheckId::LowRequestedMemory,
                evidence: mem(1024, Observed::Known(256), Some(1)),
                classification: classification,
            },
            first_recommendation,
            first_price,
        )?,
        BatchRecommendation::new(
            &ContainerAssessment {
                finding: second_view,
                check: CheckId::LowRequestedMemory,
                evidence: mem(1024, Observed::Known(256), Some(1)),
                classification: classification,
            },
            second_recommendation,
            second_price,
        )?,
    ];
    let unique = deduplicate_batch(&batch)?;
    ensure(
        unique.len() == 2,
        "distinct resource scopes were deduplicated",
    )?;
    let csv = encode_savings_csv(&view, &safe, &unique)?;
    ensure(
        csv == format!(
            "{SAVINGS_CSV_HEADER}123456789012,768,USD,monthly,known\r\n\
             210987654321,768,USD,monthly,known\r\n"
        ),
        "resource-scoped savings CSV changed",
    )?;
    Ok(())
}

#[test]
fn changed_envelope_duplicate_and_mismatched_finding_are_rejected() -> Result<(), Box<dyn Error>> {
    let source = b"cur://wcontainers02-envelope";
    let evidence = mem(1024, Observed::Known(256), Some(1));
    let (first, first_key) = container_finding_for_observation(
        CheckId::LowRequestedMemory,
        evidence,
        source,
        "AWS::ECS::TaskDefinition",
        "shared-container",
    )?;
    let (second, second_key) = container_finding_for_observation_in_scope(
        CheckId::LowRequestedMemory,
        evidence,
        source,
        "AWS::ECS::TaskDefinition",
        "shared-container",
        ContainerScope {
            account: "123456789012",
            region: "us-east-1",
            amount_micros: 13_500_000,
        },
    )?;
    ensure(
        first_key == second_key,
        "changed envelope changed the resource key",
    )?;
    let first_assessment = container_view(&first, &first_key, source)?;
    let second_assessment = container_view(&second, &second_key, source)?;
    let first_view = first_assessment
        .findings()
        .next()
        .ok_or("first envelope finding missing")?;
    let (wrong_kind, wrong_kind_key) = container_finding_for_observation(
        CheckId::LowRequestedMemory,
        evidence,
        source,
        "AWS::ECS::Service",
        "wrong-kind",
    )?;
    let wrong_kind_assessment = container_view(&wrong_kind, &wrong_kind_key, source)?;
    let wrong_kind_view = wrong_kind_assessment
        .findings()
        .next()
        .ok_or("wrong-kind finding missing")?;
    let second_view = second_assessment
        .findings()
        .next()
        .ok_or("second envelope finding missing")?;
    ensure(
        first_view.stable_id() == second_view.stable_id(),
        "changed envelope changed the stable finding ID",
    )?;
    ensure(
        first_view.finding() != second_view.finding(),
        "changed envelope did not change the finding",
    )?;
    let classification = classify(
        CheckId::LowRequestedMemory,
        mem(1024, Observed::Known(256), Some(1)),
    );
    let alternate_price_index = container_price_index(
        "us-east-1",
        "1024",
        "2024-12-30T00:00:00Z",
        "2024-01-01T00:00:00Z",
    )?;
    let future_price_index = container_price_index(
        "us-east-1",
        "1024",
        "2025-01-02T00:00:00Z",
        "2024-01-01T00:00:00Z",
    )?;
    let alternate_price = priced_container(&alternate_price_index, "0.75")?;
    let future_price = priced_container(&future_price_index, "0.75")?;
    let price_index = container_price_index(
        "us-east-1",
        "1024",
        "2024-12-31T00:00:00Z",
        "2024-01-01T00:00:00Z",
    )?;
    let price = priced_container(&price_index, "0.75")?;
    let first_price = priced_container(&price_index, "0.75")?;
    let wrong_kind_price = priced_container(&price_index, "0.75")?;
    let second_price = priced_container(&price_index, "0.75")?;
    let mut first_buffer = String::new();
    let mut second_buffer = String::new();
    let mut wrong_kind_buffer = String::new();
    ensure(
        matches!(
            project_recommendation(
                &ContainerAssessment {
                    finding: wrong_kind_view,
                    check: CheckId::LowRequestedMemory,
                    evidence: mem(1024, Observed::Known(256), Some(1)),
                    classification: classification,
                },
                &ProjectionContext {
                    price: wrong_kind_price,
                    period: BillingPeriod::Monthly,
                },
                &mut wrong_kind_buffer,
            ),
            Err(RecommendationError::CheckFindingMismatch)
        ),
        "memory savings were accepted for a non-task-definition resource",
    )?;
    ensure(
        wrong_kind_buffer.is_empty(),
        "wrong-kind finding changed the consumer buffer",
    )?;
    let first_recommendation = project_recommendation(
        &ContainerAssessment {
            finding: first_view,
            check: CheckId::LowRequestedMemory,
            evidence: mem(1024, Observed::Known(256), Some(1)),
            classification: classification,
        },
        &ProjectionContext {
            price: first_price,
            period: BillingPeriod::Monthly,
        },
        &mut first_buffer,
    )?
    .ok_or("first envelope recommendation missing")?;
    ensure(
        matches!(
            project_recommendation(
                &ContainerAssessment {
                    finding: first_view,
                    check: CheckId::LowRequestedMemory,
                    evidence: mem(1024, Observed::Known(256), Some(1)),
                    classification: classification,
                },
                &ProjectionContext {
                    price: future_price,
                    period: BillingPeriod::Monthly,
                },
                &mut String::new(),
            ),
            Err(RecommendationError::PriceMismatch)
        ),
        "publication newer than the evidence date was accepted",
    )?;
    let second_recommendation = project_recommendation(
        &ContainerAssessment {
            finding: second_view,
            check: CheckId::LowRequestedMemory,
            evidence: mem(1024, Observed::Known(256), Some(1)),
            classification: classification,
        },
        &ProjectionContext {
            price: second_price,
            period: BillingPeriod::Monthly,
        },
        &mut second_buffer,
    )?
    .ok_or("second envelope recommendation missing")?;
    let first_batch = BatchRecommendation::new(
        &ContainerAssessment {
            finding: first_view,
            check: CheckId::LowRequestedMemory,
            evidence: mem(1024, Observed::Known(256), Some(1)),
            classification: classification,
        },
        first_recommendation,
        first_price,
    )?;
    let second_batch = BatchRecommendation::new(
        &ContainerAssessment {
            finding: second_view,
            check: CheckId::LowRequestedMemory,
            evidence: mem(1024, Observed::Known(256), Some(1)),
            classification: classification,
        },
        second_recommendation,
        second_price,
    )?;
    let mut alternate_buffer = String::new();
    let alternate_recommendation = project_recommendation(
        &ContainerAssessment {
            finding: first_view,
            check: CheckId::LowRequestedMemory,
            evidence: mem(1024, Observed::Known(256), Some(1)),
            classification: classification,
        },
        &ProjectionContext {
            price: alternate_price,
            period: BillingPeriod::Monthly,
        },
        &mut alternate_buffer,
    )?
    .ok_or("alternate price recommendation missing")?;
    let alternate_batch = BatchRecommendation::new(
        &ContainerAssessment {
            finding: first_view,
            check: CheckId::LowRequestedMemory,
            evidence: mem(1024, Observed::Known(256), Some(1)),
            classification: classification,
        },
        alternate_recommendation,
        alternate_price,
    )?;
    ensure(
        matches!(
            deduplicate_batch(&[first_batch, alternate_batch]),
            Err(RecommendationError::ConflictingEvidence { .. })
        ),
        "different resolved price identity was accepted for duplicate evidence",
    )?;
    ensure(
        matches!(
            BatchRecommendation::new(
                &ContainerAssessment {
                    finding: first_view,
                    check: CheckId::LowRequestedMemory,
                    evidence: mem(1024, Observed::Known(256), Some(1)),
                    classification: classification,
                },
                second_recommendation,
                price,
            ),
            Err(RecommendationError::CheckFindingMismatch)
        ),
        "mismatched finding view was not rejected",
    )?;
    ensure(
        matches!(
            deduplicate_batch(&[first_batch, second_batch]),
            Err(RecommendationError::ConflictingEvidence { .. })
        ),
        "changed envelope duplicate was not rejected",
    )?;
    Ok(())
}

#[test]
fn withheld_classifications_project_no_recommendation() -> Result<(), Box<dyn Error>> {
    let (finding, key) = container_finding(b"cur://wcontainers02-withheld")?;
    let view = container_view(&finding, &key, b"cur://wcontainers02-withheld")?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let price_index = container_price_index(
        "us-east-1",
        "1",
        "2024-12-31T00:00:00Z",
        "2024-01-01T00:00:00Z",
    )?;
    let price = priced_container(&price_index, "0.01")?;
    for (classification, expected) in [
        (
            Classification::NotEligible,
            ConsumerEligibility::Withheld(Withheld::NotEligible),
        ),
        (
            Classification::BelowThreshold { delta: 767 },
            ConsumerEligibility::Withheld(Withheld::BelowThreshold { delta: 767 }),
        ),
        (
            Classification::Excluded {
                reason: ExclusionReason::Standby,
            },
            ConsumerEligibility::Withheld(Withheld::Excluded(ExclusionReason::Standby)),
        ),
        (
            Classification::NotAssessed(NotAssessedReason::MissingP95Usage),
            ConsumerEligibility::Withheld(Withheld::NotAssessed(
                NotAssessedReason::MissingP95Usage,
            )),
        ),
    ] {
        ensure(
            eligibility_for_classification(CheckId::LowRequestedMemory, classification) == expected,
            "withheld publication decision changed",
        )?;
        let mut scratch = String::new();
        ensure(
            project_recommendation(
                &ContainerAssessment {
                    finding: finding_view,
                    check: CheckId::LowRequestedMemory,
                    evidence: mem(1024, Observed::Known(256), Some(1)),
                    classification: classification,
                },
                &ProjectionContext {
                    price: price,
                    period: BillingPeriod::Monthly,
                },
                &mut scratch,
            )?
            .is_none(),
            "withheld classification produced a recommendation",
        )?;
    }
    Ok(())
}

#[test]
fn published_savings_equals_delta_times_proven_rate_only() {
    let priced = mem(1024, Observed::Known(128), Some(3));
    assert_eq!(
        classify(CheckId::LowRequestedMemory, priced),
        Classification::Priced {
            monthly_savings: 2688
        }
    );

    let neg_rate = mem(1024, Observed::Known(128), Some(-3));
    assert_eq!(
        classify(CheckId::LowRequestedMemory, neg_rate),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );

    let near_miss = mem(1024, Observed::Known(257), Some(3));
    assert_eq!(
        classify(CheckId::LowRequestedMemory, near_miss),
        Classification::BelowThreshold { delta: 767 }
    );
}
