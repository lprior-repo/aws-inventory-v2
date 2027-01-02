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

use inventory_assessment::evidence::fact::{EvidenceReference, FindingLog};
use inventory_assessment::report::json;
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey, ScopeOutcome};
use std::sync::LazyLock;

use inventory_assessment::waste::wcontainers05::{
    CPU_LOOKBACK_SECONDS, Decision, EcsServiceCpu, FargateTask, NotAssessedReason,
    ORPHAN_LOOKBACK_SECONDS, Observation, PublishContext, ScopeEvidence, assess_current,
    assess_report, publish_current,
};

const NOW: u64 = 2_000_000_000;

static TASK_RESOURCE: LazyLock<ResourceKey> = LazyLock::new(|| ResourceKey {
    account: AccountId::parse("123456789012").expect("account"),
    region: Region::parse("us-east-1").expect("region"),
    kind: Kind::parse("aws::ecs::task").expect("kind"),
    id: ResourceId::parse("task/one").expect("resource id"),
});
static SERVICE_RESOURCE: LazyLock<ResourceKey> = LazyLock::new(|| ResourceKey {
    account: AccountId::parse("123456789012").expect("account"),
    region: Region::parse("us-east-1").expect("region"),
    kind: Kind::parse("aws::ecs::service").expect("kind"),
    id: ResourceId::parse("api").expect("resource id"),
});

fn scope(service: &str, operation: &str) -> inventory_core::inventory::ScopeKey {
    use inventory_core::inventory::{OperationId, ScopeKey, ServiceId};

    ScopeKey::new(
        TASK_RESOURCE.account.clone(),
        TASK_RESOURCE.region.clone(),
        ServiceId::parse(service).expect("valid service"),
        OperationId::parse(operation).expect("valid operation"),
        None,
    )
    .expect("valid scope")
}

fn reference(seed: u8) -> EvidenceReference {
    EvidenceReference::from_bytes([seed; 32])
}

fn orphan_task() -> Observation<'static> {
    Observation::FargateTask(FargateTask {
        resource: &TASK_RESOURCE,
        evidence_reference: reference(1),
        observed_at: NOW,
        scope: Some(ScopeEvidence::Complete),
        running: Some(false),
        fargate: Some(true),
        stopped_at: Some(NOW - ORPHAN_LOOKBACK_SECONDS - 1),
        billed_ephemeral_resource_id: Some("resource/volume-1"),
        resource_task_owned: Some(true),
        billed_ephemeral_bytes_per_hour: Some(1),
        continuing_ephemeral_charge: Some(true),
        owner_verified_continuing_charge: Some(true),
        ephemeral_data_in_use: Some(false),
    })
}

fn service() -> Observation<'static> {
    Observation::EcsServiceCpu(EcsServiceCpu {
        resource: &SERVICE_RESOURCE,
        evidence_reference: reference(2),
        observed_at: NOW,
        scope: Some(ScopeEvidence::Complete),
        cpu_reservation_millicores: Some(2000),
        p95_cpu_tenths_percent: Some(200),
        metric_window_seconds: Some(CPU_LOOKBACK_SECONDS),
        metric_coverage_complete: Some(true),
        latency_headroom_required: Some(false),
    })
}

fn only<'a, 'view>(
    result: &'a [inventory_assessment::waste::wcontainers05::Assessment<'view>],
) -> &'a inventory_assessment::waste::wcontainers05::Assessment<'view> {
    result
        .first()
        .filter(|_| result.len() == 1)
        .expect("one assessment")
}

#[test]
fn production_consumer_publishes_unpriced_finding_in_partial_json_section() {
    let observation = service();
    let mut findings = FindingLog::new();
    let view = publish_current(
        &[observation],
        &PublishContext {
            account: &TASK_RESOURCE.account,
            region: &TASK_RESOURCE.region,
            unobserved_scopes: &[],
        },
        NOW,
        &mut findings,
    )
    .expect("published view");
    let encoded = json::encode(&view).expect("JSON report");
    let report: serde_json::Value = serde_json::from_str(&encoded).expect("valid report JSON");
    assert_eq!(findings.len(), 1);
    let section = report["sections"]
        .as_array()
        .and_then(|sections| {
            sections
                .iter()
                .find(|section| section["id"] == "underutilized-ecs-cpu")
        })
        .expect("underutilized CPU section");
    assert_eq!(section["status"], "partial");
    assert_eq!(
        section["findings"].as_array().expect("finding row").len(),
        1
    );
    assert_eq!(
        section["findings"][0]["subject_key"],
        serde_json::json!([97, 112, 105])
    );
    assert_eq!(
        section["findings"][0]["envelope"]["amount_basis"]["state"],
        "uncertain"
    );
    assert_eq!(
        section["findings"][0]["envelope"]["amount_basis"]["usd_micros"],
        0
    );
    assert_eq!(report["is_green"], false);
}

#[test]
fn report_consumer_excludes_no_match_and_unassessed_observations() {
    let Observation::EcsServiceCpu(mut cpu) = service() else {
        unreachable!()
    };
    cpu.p95_cpu_tenths_percent = Some(201);
    let mut findings = FindingLog::new();
    let view = publish_current(
        &[Observation::EcsServiceCpu(cpu)],
        &PublishContext {
            account: &TASK_RESOURCE.account,
            region: &TASK_RESOURCE.region,
            unobserved_scopes: &[],
        },
        NOW,
        &mut findings,
    )
    .expect("published no-match assessment");
    let report: serde_json::Value =
        serde_json::from_str(&json::encode(&view).expect("JSON report")).expect("valid JSON");
    let section = report["sections"]
        .as_array()
        .and_then(|sections| {
            sections
                .iter()
                .find(|section| section["id"] == "underutilized-ecs-cpu")
        })
        .expect("section for assessed resource");
    assert!(section["findings"].as_array().expect("findings").is_empty());

    cpu.p95_cpu_tenths_percent = None;
    let mut next_findings = FindingLog::new();
    let next_view = publish_current(
        &[Observation::EcsServiceCpu(cpu)],
        &PublishContext {
            account: &TASK_RESOURCE.account,
            region: &TASK_RESOURCE.region,
            unobserved_scopes: &[],
        },
        NOW,
        &mut next_findings,
    )
    .expect("published incomplete assessment");
    let next_report: serde_json::Value =
        serde_json::from_str(&json::encode(&next_view).expect("JSON report")).expect("valid JSON");
    let next_section = next_report["sections"]
        .as_array()
        .and_then(|sections| {
            sections
                .iter()
                .find(|item_section| item_section["id"] == "underutilized-ecs-cpu")
        })
        .expect("section for incomplete resource");
    assert!(
        next_section["findings"]
            .as_array()
            .expect("findings")
            .is_empty()
    );
}

#[test]
fn report_consumer_rejects_conflicting_duplicate_resources() {
    let first = service();
    let Observation::EcsServiceCpu(mut conflicting) = service() else {
        unreachable!()
    };
    conflicting.p95_cpu_tenths_percent = Some(201);
    conflicting.evidence_reference = reference(3);
    let mut findings = FindingLog::new();
    assert_eq!(
        publish_current(
            &[first, Observation::EcsServiceCpu(conflicting)],
            &PublishContext {
                account: &TASK_RESOURCE.account,
                region: &TASK_RESOURCE.region,
                unobserved_scopes: &[],
            },
            NOW,
            &mut findings,
        )
        .expect_err("same resource cannot carry conflicting observations"),
        inventory_assessment::waste::wcontainers05::PublishError::DuplicateResource
    );
    assert!(findings.is_empty());
}

#[test]
fn identical_duplicate_observations_collapse_and_conflicts_reject_in_either_order()
-> Result<(), String> {
    let duplicate = orphan_task();
    let same =
        assess_current(&[duplicate, duplicate], NOW).map_err(|error| format!("{error:?}"))?;
    assert_eq!(same.len(), 1);
    assert!(matches!(only(&same).decision, Decision::Finding { .. }));

    let Observation::FargateTask(mut changed) = orphan_task() else {
        return Err("unexpected fixture variant".to_owned());
    };
    changed.billed_ephemeral_bytes_per_hour = Some(2);
    let fargate_task_changed = Observation::FargateTask(changed);
    for observations in [
        [duplicate, fargate_task_changed],
        [fargate_task_changed, duplicate],
    ] {
        let result = assess_current(&observations, NOW).map_err(|error| format!("{error:?}"))?;
        assert_eq!(result.len(), 1);
        assert_eq!(
            only(&result).decision,
            Decision::NotAssessed(NotAssessedReason::ConflictingDuplicateEvidence)
        );
    }
    Ok(())
}

#[test]
fn unknown_empty_population_is_only_valid_for_unobserved_expected_scopes() {
    use inventory_assessment::evidence::view::{
        ResourceDenominator, ScopeDenominator, ScopeExplanation, ScopeOutcomeEvidence,
        SectionInput, SectionStatus, ViewBuilder, ViewError,
    };

    let expected = scope("ecs", "ListTasks");
    let source = b"ecs:ListTasks";
    let unobserved = [ScopeOutcomeEvidence::new(
        &expected,
        ScopeOutcome::Unobserved,
        source,
    )];
    let explanation = [ScopeExplanation::new(
        ScopeOutcome::Unobserved,
        &expected,
        source,
        b"NotAssessed: collector has not run",
    )];
    let mut builder = ViewBuilder::new();
    assert!(
        builder
            .add_section(SectionInput {
                id: "not-collected",
                status: SectionStatus::Partial,
                findings: &[],
                eligible_resources: ResourceDenominator::Unknown,
                default_resources: ResourceDenominator::Unknown,
                resource_coverage: &[],
                expected_scopes: ScopeDenominator::Known { expected: 1 },
                scope_outcomes: &unobserved,
                source_links: &[],
                scope_explanations: &explanation,
                observed_at_ms: 1,
            })
            .is_ok()
    );
    assert_eq!(
        builder
            .finish()
            .section("not-collected")
            .unwrap()
            .eligible_resources(),
        ResourceDenominator::Unknown,
    );

    let complete = [ScopeOutcomeEvidence::new(
        &expected,
        ScopeOutcome::Complete,
        source,
    )];
    let mut next_builder = ViewBuilder::new();
    assert_eq!(
        next_builder.add_section(SectionInput {
            id: "unsupported-unknown",
            status: SectionStatus::Partial,
            findings: &[],
            eligible_resources: ResourceDenominator::Unknown,
            default_resources: ResourceDenominator::Unknown,
            resource_coverage: &[],
            expected_scopes: ScopeDenominator::Known { expected: 1 },
            scope_outcomes: &complete,
            source_links: &[],
            scope_explanations: &[],
            observed_at_ms: 1,
        }),
        Err(ViewError::InvalidDenominator)
    );
}

#[test]
fn absent_sweep_inputs_are_published_as_unassessed_with_specific_reasons() {
    let mut findings = FindingLog::new();
    let expected_scopes = [
        scope("ecs", "ListTasks"),
        scope("ecs", "DescribeTasks"),
        scope("ecs", "DescribeTaskDefinition"),
        scope("cloudwatch", "GetMetricData"),
    ];
    let view = publish_current(
        &[],
        &PublishContext {
            account: &TASK_RESOURCE.account,
            region: &TASK_RESOURCE.region,
            unobserved_scopes: &expected_scopes,
        },
        NOW,
        &mut findings,
    )
    .expect("published missing-evidence view");
    let encoded = json::encode(&view).expect("JSON report");
    let report: serde_json::Value = serde_json::from_str(&encoded).expect("valid report JSON");
    for (id, operations) in [
        (
            "orphaned-fargate-tasks",
            [
                ("ListTasks", "ecs:ListTasks"),
                ("DescribeTasks", "ecs:DescribeTasks"),
            ],
        ),
        (
            "underutilized-ecs-cpu",
            [
                ("DescribeTaskDefinition", "ecs:DescribeTaskDefinition"),
                ("GetMetricData", "cloudwatch:GetMetricData"),
            ],
        ),
    ] {
        let section = view.section(id).expect("policy section published");
        let published_section = report["sections"]
            .as_array()
            .and_then(|sections| {
                sections
                    .iter()
                    .find(|item_section| item_section["id"] == id)
            })
            .expect("policy section serialized");
        assert_eq!(published_section["status"], "partial");
        assert!(!section.is_green());
        assert!(section.findings().is_empty());
        assert!(
            published_section["findings"]
                .as_array()
                .expect("findings")
                .is_empty()
        );
        assert_eq!(
            section.eligible_resources(),
            inventory_assessment::evidence::view::ResourceDenominator::Unknown
        );
        assert_eq!(
            section.default_resources(),
            inventory_assessment::evidence::view::ResourceDenominator::Unknown
        );
        assert_eq!(
            section.expected_scopes(),
            inventory_assessment::evidence::view::ScopeDenominator::Known { expected: 2 }
        );
        assert!(published_section["coverage"]["eligible_resources"].is_null());
        assert!(published_section["coverage"]["default_resources"].is_null());
        assert_eq!(
            published_section["coverage"]["expected_scopes"]["expected"],
            2
        );
        assert_eq!(section.scope_outcomes().len(), 2);
        assert!(
            section
                .scope_outcomes()
                .iter()
                .all(|outcome| outcome.outcome() == ScopeOutcome::Unobserved)
        );
        let explanations: Vec<_> = section.unknown_scope_explanations().collect();
        assert_eq!(explanations.len(), 2);
        for (operation, missing_api) in operations {
            let explanation = explanations
                .iter()
                .find(|explanation| explanation.scope().operation().as_str() == operation)
                .expect("collector-specific missing-evidence explanation");
            assert!(
                explanation
                    .explanation()
                    .windows(missing_api.len())
                    .any(|window| window == missing_api.as_bytes())
            );
            assert!(
                explanation
                    .explanation()
                    .windows(b"NotAssessed".len())
                    .any(|window| window == b"NotAssessed")
            );
            assert!(
                explanation
                    .explanation()
                    .windows(b"no ".len())
                    .any(|window| window == b"no ")
            );
            let published_explanation = published_section["coverage"]["explanations"]
                .as_array()
                .and_then(|item_explanations| {
                    item_explanations
                        .iter()
                        .find(|item| item["scope"]["operation"] == operation)
                })
                .expect("collector-specific explanation is published");
            let reason_bytes = published_explanation["explanation"]
                .as_array()
                .expect("explanation bytes")
                .iter()
                .map(|byte| {
                    u8::try_from(byte.as_u64().expect("byte")).expect("fixture byte fits in u8")
                })
                .collect::<Vec<_>>();
            let reason = std::str::from_utf8(&reason_bytes).expect("UTF-8 explanation");
            assert!(reason.starts_with("NotAssessed:"));
            assert!(reason.contains(missing_api));
            assert!(reason.contains("no "));
        }
    }
}

#[test]
fn billed_stopped_fargate_ephemeral_resource_requires_complete_positive_evidence() {
    let accepted = assess_current(&[orphan_task()], NOW).expect("assessment");
    assert_eq!(
        only(&accepted).policy_id,
        "containers.orphaned_fargate_tasks"
    );
    assert_eq!(
        only(&accepted).evidence_source,
        "ecs:ListTasks/DescribeTasks+billing"
    );
    assert!(matches!(only(&accepted).decision, Decision::Finding { .. }));

    let Observation::FargateTask(mut task) = orphan_task() else {
        unreachable!()
    };
    task.stopped_at = Some(NOW - ORPHAN_LOOKBACK_SECONDS);
    let at_boundary = assess_current(&[Observation::FargateTask(task)], NOW).expect("assessment");
    assert_eq!(only(&at_boundary).decision, Decision::NoMatch);

    task.stopped_at = Some(NOW - ORPHAN_LOOKBACK_SECONDS - 1);
    task.billed_ephemeral_bytes_per_hour = Some(1);
    task.continuing_ephemeral_charge = Some(false);
    let stopped_charge =
        assess_current(&[Observation::FargateTask(task)], NOW).expect("assessment");
    assert_eq!(only(&stopped_charge).decision, Decision::NoMatch);

    task.continuing_ephemeral_charge = None;
    let unknown_charge =
        assess_current(&[Observation::FargateTask(task)], NOW).expect("assessment");
    assert_eq!(
        only(&unknown_charge).decision,
        Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence)
    );

    task.continuing_ephemeral_charge = Some(true);
    task.owner_verified_continuing_charge = Some(false);
    let unverified_charge =
        assess_current(&[Observation::FargateTask(task)], NOW).expect("assessment");
    assert_eq!(only(&unverified_charge).decision, Decision::NoMatch);

    task.owner_verified_continuing_charge = None;
    let missing_owner_verification =
        assess_current(&[Observation::FargateTask(task)], NOW).expect("assessment");
    assert_eq!(
        only(&missing_owner_verification).decision,
        Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence)
    );

    task.owner_verified_continuing_charge = Some(true);
    let confirmed_charge =
        assess_current(&[Observation::FargateTask(task)], NOW).expect("assessment");
    assert!(matches!(
        only(&confirmed_charge).decision,
        Decision::Finding { .. }
    ));

    task.billed_ephemeral_bytes_per_hour = None;
    let missing_charge =
        assess_current(&[Observation::FargateTask(task)], NOW).expect("assessment");
    assert_eq!(
        only(&missing_charge).decision,
        Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence)
    );
    task.billed_ephemeral_bytes_per_hour = Some(1);

    task.resource_task_owned = Some(false);
    let not_task_owned =
        assess_current(&[Observation::FargateTask(task)], NOW).expect("assessment");
    assert_eq!(only(&not_task_owned).decision, Decision::NoMatch);

    task.resource_task_owned = Some(true);
    task.billed_ephemeral_bytes_per_hour = Some(1);
    task.ephemeral_data_in_use = Some(true);
    let data_in_use = assess_current(&[Observation::FargateTask(task)], NOW).expect("assessment");
    assert_eq!(only(&data_in_use).decision, Decision::NoMatch);

    task.ephemeral_data_in_use = Some(false);
    task.stopped_at = None;
    let missing_stop = assess_current(&[Observation::FargateTask(task)], NOW).expect("assessment");
    assert_eq!(
        only(&missing_stop).decision,
        Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence)
    );

    task.stopped_at = Some(NOW - ORPHAN_LOOKBACK_SECONDS - 1);
    task.scope = Some(ScopeEvidence::Incomplete);
    let incomplete = assess_current(&[Observation::FargateTask(task)], NOW).expect("assessment");
    assert_eq!(
        only(&incomplete).decision,
        Decision::NotAssessed(NotAssessedReason::IncompleteDependencyScope)
    );

    task.scope = Some(ScopeEvidence::Complete);
    task.running = Some(true);
    assert_eq!(
        only(&assess_current(&[Observation::FargateTask(task)], NOW).expect("running task"))
            .decision,
        Decision::NoMatch
    );
    task.running = Some(false);
    task.fargate = Some(false);
    assert_eq!(
        only(&assess_current(&[Observation::FargateTask(task)], NOW).expect("non-Fargate task"))
            .decision,
        Decision::NoMatch
    );
    task.fargate = Some(true);
    task.billed_ephemeral_resource_id = Some("");
    assert_eq!(
        only(&assess_current(&[Observation::FargateTask(task)], NOW).expect("empty resource ID"))
            .decision,
        Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence)
    );
    task.billed_ephemeral_resource_id = Some("resource/volume-1");
    task.scope = None;
    assert_eq!(
        only(&assess_current(&[Observation::FargateTask(task)], NOW).expect("missing task scope"))
            .decision,
        Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence)
    );
}

#[test]
fn task_cpu_finding_uses_complete_thirty_day_p95_without_savings_projection() {
    let accepted = assess_current(&[service()], NOW).expect("assessment");
    assert_eq!(
        only(&accepted).policy_id,
        "containers.underutilized_ecs_cpu"
    );
    assert_eq!(
        only(&accepted).evidence_source,
        "ecs:DescribeTaskDefinition+cloudwatch:GetMetricData"
    );
    assert!(matches!(only(&accepted).decision, Decision::Finding { .. }));
    let report = assess_report(&[service()], NOW).expect("report");
    assert_eq!(report.findings, 1);

    let Observation::EcsServiceCpu(mut cpu) = service() else {
        unreachable!()
    };
    cpu.p95_cpu_tenths_percent = Some(201);
    let near_miss = assess_current(&[Observation::EcsServiceCpu(cpu)], NOW).expect("assessment");
    assert_eq!(only(&near_miss).decision, Decision::NoMatch);

    cpu.p95_cpu_tenths_percent = Some(200);
    cpu.metric_coverage_complete = Some(true);
    cpu.latency_headroom_required = Some(true);
    let headroom = assess_current(&[Observation::EcsServiceCpu(cpu)], NOW).expect("assessment");
    assert_eq!(only(&headroom).decision, Decision::NoMatch);

    cpu.latency_headroom_required = Some(false);
    cpu.metric_coverage_complete = Some(false);
    let incomplete = assess_current(&[Observation::EcsServiceCpu(cpu)], NOW).expect("assessment");
    assert_eq!(
        only(&incomplete).decision,
        Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence)
    );

    cpu.metric_coverage_complete = Some(true);
    cpu.metric_window_seconds = Some(CPU_LOOKBACK_SECONDS - 1);
    let short = assess_current(&[Observation::EcsServiceCpu(cpu)], NOW).expect("assessment");
    assert_eq!(
        only(&short).decision,
        Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence)
    );

    cpu.metric_window_seconds = Some(CPU_LOOKBACK_SECONDS + 1);
    let longer = assess_current(&[Observation::EcsServiceCpu(cpu)], NOW).expect("assessment");
    assert_eq!(
        only(&longer).decision,
        Decision::NotAssessed(NotAssessedReason::InvalidObservationInterval)
    );

    cpu.metric_window_seconds = Some(CPU_LOOKBACK_SECONDS);
    cpu.latency_headroom_required = Some(false);
    cpu.metric_coverage_complete = Some(true);
    let recovered = assess_current(&[Observation::EcsServiceCpu(cpu)], NOW).expect("assessment");
    assert!(matches!(
        only(&recovered).decision,
        Decision::Finding { .. }
    ));

    cpu.latency_headroom_required = None;
    let unknown_headroom =
        assess_current(&[Observation::EcsServiceCpu(cpu)], NOW).expect("assessment");
    assert_eq!(
        only(&unknown_headroom).decision,
        Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence)
    );

    cpu.latency_headroom_required = Some(false);
    cpu.cpu_reservation_millicores = None;
    assert_eq!(
        only(
            &assess_current(&[Observation::EcsServiceCpu(cpu)], NOW).expect("missing reservation")
        )
        .decision,
        Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence)
    );
    cpu.cpu_reservation_millicores = Some(0);
    assert_eq!(
        only(&assess_current(&[Observation::EcsServiceCpu(cpu)], NOW).expect("zero reservation"))
            .decision,
        Decision::NoMatch
    );
    cpu.cpu_reservation_millicores = Some(2000);
    cpu.p95_cpu_tenths_percent = None;
    assert_eq!(
        only(&assess_current(&[Observation::EcsServiceCpu(cpu)], NOW).expect("missing p95"))
            .decision,
        Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence)
    );
    cpu.p95_cpu_tenths_percent = Some(200);
    cpu.metric_window_seconds = None;
    assert_eq!(
        only(&assess_current(&[Observation::EcsServiceCpu(cpu)], NOW).expect("missing window"))
            .decision,
        Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence)
    );
    cpu.metric_window_seconds = Some(CPU_LOOKBACK_SECONDS);
    cpu.metric_coverage_complete = None;
    assert_eq!(
        only(
            &assess_current(&[Observation::EcsServiceCpu(cpu)], NOW)
                .expect("unknown metric coverage")
        )
        .decision,
        Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence)
    );
    cpu.metric_coverage_complete = Some(true);
    cpu.scope = None;
    assert_eq!(
        only(&assess_current(&[Observation::EcsServiceCpu(cpu)], NOW).expect("missing CPU scope"))
            .decision,
        Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence)
    );
}
