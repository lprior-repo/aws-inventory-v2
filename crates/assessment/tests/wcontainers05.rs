use inventory_assessment::waste::wcontainers05::{
    CPU_LOOKBACK_SECONDS, Decision, EcsServiceCpu, FargateTask, NotAssessedReason,
    ORPHAN_LOOKBACK_SECONDS, Observation, ScopeEvidence, assess_current, assess_report,
};

const NOW: u64 = 2_000_000_000;

fn orphan_task() -> Observation<'static> {
    Observation::FargateTask(FargateTask {
        subject: "task/one",
        region: "us-east-1",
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
        subject: "task-definition/api:4",
        region: "us-east-1",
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
}
