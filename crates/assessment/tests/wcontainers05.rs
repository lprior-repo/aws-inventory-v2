use inventory_assessment::waste::wcontainers05::{
    Assessment, CPU_LOOKBACK_SECONDS, Decision, EcsServiceCpu, FargateTask, NotAssessedReason,
    ORPHAN_LOOKBACK_SECONDS, Observation, ScopeEvidence, VcpuHourPrice, assess_current,
    assess_report,
};

const NOW: u64 = 2_000_000_000;
const PRICE: VcpuHourPrice = VcpuHourPrice {
    sku: "ecs-fargate-cpu-offer-1",
    service_code: "AmazonECS",
    product_family: "Compute Instance",
    usage_type: "USE1-Fargate-vCPU-Hours:perCPU",
    dimension_code: "per vCPU-hour",
    unit: "Hrs",
    term: "OnDemand",
    region: "us-east-1",
    currency: "USD",
    effective_at: NOW,
    component: inventory_assessment::waste::wcontainers05::PriceComponent::FargateVcpu,
    micro_usd_per_unit_hour: 1_000_000,
};

const MEMORY_PRICE: VcpuHourPrice = VcpuHourPrice {
    sku: "ecs-fargate-memory-offer-1",
    service_code: "AmazonECS",
    product_family: "Compute Instance",
    usage_type: "USE1-Fargate-GB-Hours:perGB",
    dimension_code: "per GB-hour",
    unit: "Hrs",
    term: "OnDemand",
    region: "us-east-1",
    currency: "USD",
    effective_at: NOW,
    component: inventory_assessment::waste::wcontainers05::PriceComponent::FargateMemory,
    micro_usd_per_unit_hour: 1_000_000,
};

fn orphan_task() -> Observation<'static> {
    Observation::FargateTask(FargateTask {
        subject: "task/one",
        region: "us-east-1",
        observed_at: NOW,
        scope: Some(ScopeEvidence::Complete),
        running: Some(true),
        fargate: Some(true),
        service_attached: Some(false),
        started_at: Some(NOW - ORPHAN_LOOKBACK_SECONDS),
        allocated_vcpu_milli: Some(1000),
        allocated_memory_milli_mib: Some(1024 * 1000),
        protected: Some(false),
    })
}

fn service() -> Observation<'static> {
    Observation::EcsServiceCpu(EcsServiceCpu {
        subject: "service/api",
        fargate: Some(true),
        region: "us-east-1",
        observed_at: NOW,
        scope: Some(ScopeEvidence::Complete),
        active_deployment: Some(false),
        protected: Some(false),
        guardrails_clear: Some(true),
        mean_cpu_percent: Some(19),
        metric_window_seconds: Some(CPU_LOOKBACK_SECONDS),
        allocated_vcpu_milli: Some(2000),
        target_vcpu_milli: Some(1000),
        minimum_safe_vcpu_milli: Some(1000),
    })
}

fn checked_one<'a, 'obs>(result: &'a [Assessment<'obs>]) -> Result<&'a Assessment<'obs>, String> {
    if result.len() != 1 {
        return Err(format!("expected one assessment, got {}", result.len()));
    }
    result
        .first()
        .ok_or_else(|| "assessment missing after length check".to_owned())
}

macro_rules! check {
    ($condition:expr $(,)?) => {
        if !$condition {
            return Err(format!("{}:{}: {}", file!(), line!(), stringify!($condition)));
        }
    };
}

macro_rules! check_eq {
    ($left:expr, $right:expr $(,)?) => {
        match (&$left, &$right) {
            (left, right) if left != right => {
                return Err(format!(
                    "{}:{}: {} != {} (left {left:?}, right {right:?})",
                    file!(),
                    line!(),
                    stringify!($left),
                    stringify!($right)
                ));
            }
            _ => {}
        }
    };
}

macro_rules! one {
    ($result:expr $(,)?) => {
        checked_one($result)?
    };
}

macro_rules! report_item {
    ($items:expr, $index:expr) => {
        $items.get($index).ok_or_else(|| {
            format!(
                "expected report item at index {}, got {} items",
                $index,
                $items.len()
            )
        })?
    };
}

#[test]
fn production_assessors_share_executable_policy_classifier_results() -> Result<(), String> {
    use inventory_assessment::waste::wcontainers05::{
        OrphanTaskSignalInput, SignalClassification, UnderutilizedServiceSignalInput,
        classify_orphan_task_signal, classify_underutilized_service_signal,
    };

    let Assessment {
        decision: task_decision,
        ..
    } = *one!(
        &assess_current(&[orphan_task()], &[PRICE, MEMORY_PRICE], NOW)
            .map_err(|error| format!("{error:?}"))?,
    );
    check!(matches!(task_decision, Decision::Projected { .. }));
    check_eq!(
        classify_orphan_task_signal(OrphanTaskSignalInput {
            scope: Some(ScopeEvidence::Complete),
            running: Some(true),
            fargate: Some(true),
            service_attached: Some(false),
            started_at: Some(NOW - ORPHAN_LOOKBACK_SECONDS),
            allocated_vcpu_milli: Some(1000),
            allocated_memory_milli_mib: Some(1_024_000),
            protected: Some(false),
            observed_at: NOW,
            now: NOW,
        }),
        SignalClassification::Eligible {
            vcpu_milli: 1000,
            memory_milli_mib: Some(1_024_000),
        }
    );
    check_eq!(
        classify_orphan_task_signal(OrphanTaskSignalInput {
            scope: Some(ScopeEvidence::Complete),
            running: Some(true),
            fargate: Some(true),
            service_attached: Some(false),
            started_at: Some(NOW - ORPHAN_LOOKBACK_SECONDS),
            allocated_vcpu_milli: Some(1000),
            allocated_memory_milli_mib: Some(1_024_000),
            protected: Some(true),
            observed_at: NOW,
            now: NOW,
        }),
        SignalClassification::NoMatch
    );

    check_eq!(
        classify_orphan_task_signal(OrphanTaskSignalInput {
            scope: Some(ScopeEvidence::Complete),
            running: Some(true),
            fargate: Some(true),
            service_attached: Some(true),
            started_at: Some(NOW - ORPHAN_LOOKBACK_SECONDS),
            allocated_vcpu_milli: Some(1000),
            allocated_memory_milli_mib: Some(1_024_000),
            protected: Some(false),
            observed_at: NOW,
            now: NOW,
        }),
        SignalClassification::NoMatch
    );

    let Assessment {
        decision: service_decision,
        ..
    } = *one!(&assess_current(&[service()], &[PRICE], NOW).map_err(|error| format!("{error:?}"))?);
    check!(matches!(service_decision, Decision::Projected { .. }));
    check_eq!(
        classify_underutilized_service_signal(UnderutilizedServiceSignalInput {
            scope: Some(ScopeEvidence::Complete),
            fargate: Some(true),
            active_deployment: Some(false),
            protected: Some(false),
            guardrails_clear: Some(true),
            mean_cpu_percent: Some(19),
            metric_window_seconds: Some(CPU_LOOKBACK_SECONDS),
            allocated_vcpu_milli: Some(2000),
            target_vcpu_milli: Some(1000),
            minimum_safe_vcpu_milli: Some(1000),
            observed_at: NOW,
            now: NOW,
        }),
        SignalClassification::Eligible {
            vcpu_milli: 1000,
            memory_milli_mib: None,
        }
    );
    check_eq!(
        classify_underutilized_service_signal(UnderutilizedServiceSignalInput {
            scope: Some(ScopeEvidence::Complete),
            fargate: Some(true),
            active_deployment: Some(true),
            protected: Some(false),
            guardrails_clear: Some(true),
            mean_cpu_percent: Some(19),
            metric_window_seconds: Some(CPU_LOOKBACK_SECONDS),
            allocated_vcpu_milli: Some(2000),
            target_vcpu_milli: Some(1000),
            minimum_safe_vcpu_milli: Some(1000),
            observed_at: NOW,
            now: NOW,
        }),
        SignalClassification::NoMatch
    );
    Ok(())
}

#[test]
fn deployed_orphan_isolated_and_currently_priced() -> Result<(), String> {
    let result = assess_current(&[orphan_task()], &[PRICE, MEMORY_PRICE], NOW)
        .map_err(|error| format!("{error:?}"))?;
    let assessment = one!(&result);
    check_eq!(assessment.policy_id, "wcontainers05.orphaned_fargate_task");
    check_eq!(assessment.subject, "task/one");
    check_eq!(assessment.observed_at, NOW);
    check_eq!(
        assessment.evidence_source,
        "ecs:ListTasks+DescribeTasks+complete-service-scope"
    );
    check_eq!(
        assessment.decision,
        Decision::Projected {
            monthly_savings_micro_usd: 1_440_000_000,
            vcpu_monthly_micro_usd: 720_000_000,
            memory_monthly_micro_usd: Some(720_000_000),
            currency: "USD",
            projection_seconds:
                inventory_assessment::waste::wcontainers05::CURRENT_PROJECTION_SECONDS,
            remediation: "review ownership and stop the standalone task",
        }
    );
    Ok(())
}

#[test]
fn deployed_underutilized_service_isolated_and_priced_on_reducible_cpu_only() -> Result<(), String>
{
    let result =
        assess_current(&[service()], &[PRICE], NOW).map_err(|error| format!("{error:?}"))?;
    let assessment = one!(&result);
    check_eq!(assessment.policy_id, "wcontainers05.underutilized_ecs_cpu");
    check_eq!(assessment.subject, "service/api");
    check_eq!(assessment.observed_at, NOW);
    check_eq!(
        assessment.decision,
        Decision::Projected {
            monthly_savings_micro_usd: 720_000_000,
            vcpu_monthly_micro_usd: 720_000_000,
            memory_monthly_micro_usd: None,
            currency: "USD",
            projection_seconds:
                inventory_assessment::waste::wcontainers05::CURRENT_PROJECTION_SECONDS,
            remediation: "review and deploy the evidenced lower service CPU allocation",
        }
    );
    Ok(())
}

#[test]
fn missing_scope_after_success_is_unknown_without_stale_projection_and_recovers()
-> Result<(), String> {
    let accepted = assess_current(&[orphan_task()], &[PRICE, MEMORY_PRICE], NOW)
        .map_err(|error| format!("{error:?}"))?;
    check!(matches!(
        one!(&accepted).decision,
        Decision::Projected { .. }
    ));

    let Observation::FargateTask(mut rejected) = orphan_task() else {
        return Err("unexpected fixture variant".to_owned())
    };
    rejected.scope = None;
    let rejected = assess_current(&[Observation::FargateTask(rejected)], &[PRICE], NOW)
        .map_err(|error| format!("{error:?}"))?;
    check_eq!(
        one!(&rejected).decision,
        Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence)
    );

    let Observation::FargateTask(mut missing_interval) = orphan_task() else {
        return Err("unexpected fixture variant".to_owned())
    };
    missing_interval.started_at = None;
    let missing_interval =
        assess_current(&[Observation::FargateTask(missing_interval)], &[PRICE], NOW)
            .map_err(|error| format!("{error:?}"))?;
    check_eq!(
        one!(&missing_interval).decision,
        Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence)
    );

    let Observation::FargateTask(mut protected_task) = orphan_task() else {
        return Err("unexpected fixture variant".to_owned())
    };
    protected_task.protected = Some(true);
    check_eq!(
        one!(
            &assess_current(
                &[Observation::FargateTask(protected_task)],
                &[PRICE, MEMORY_PRICE],
                NOW,
            )
            .map_err(|error| format!("{error:?}"))?
        )
        .decision,
        Decision::NoMatch
    );
    let Observation::EcsServiceCpu(mut missing_window) = service() else {
        return Err("unexpected fixture variant".to_owned())
    };
    missing_window.metric_window_seconds = None;
    let missing_window =
        assess_current(&[Observation::EcsServiceCpu(missing_window)], &[PRICE], NOW)
            .map_err(|error| format!("{error:?}"))?;
    check_eq!(
        one!(&missing_window).decision,
        Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence)
    );

    let recovered = assess_current(&[orphan_task()], &[PRICE, MEMORY_PRICE], NOW)
        .map_err(|error| format!("{error:?}"))?;
    check_eq!(one!(&recovered).decision, one!(&accepted).decision);
    Ok(())
}

#[test]
fn service_rejection_after_success_has_no_stale_result_and_recovers_at_public_boundary()
-> Result<(), String> {
    let accepted =
        assess_current(&[service()], &[PRICE], NOW).map_err(|error| format!("{error:?}"))?;
    check!(matches!(
        one!(&accepted).decision,
        Decision::Projected { .. }
    ));

    let Observation::EcsServiceCpu(mut missing_window) = service() else {
        return Err("unexpected fixture variant".to_owned())
    };
    missing_window.metric_window_seconds = None;
    let rejected = assess_current(&[Observation::EcsServiceCpu(missing_window)], &[PRICE], NOW)
        .map_err(|error| format!("{error:?}"))?;
    check_eq!(rejected.len(), 1);
    check_eq!(
        one!(&rejected).policy_id,
        "wcontainers05.underutilized_ecs_cpu"
    );
    check_eq!(
        one!(&rejected).decision,
        Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence)
    );

    let recovered =
        assess_current(&[service()], &[PRICE], NOW).map_err(|error| format!("{error:?}"))?;
    check_eq!(recovered, accepted);
    Ok(())
}

#[test]
fn priced_batch_report_preserves_policy_amounts_and_typed_observation_evidence()
-> Result<(), String> {
    let report = assess_report(&[orphan_task(), service()], &[PRICE, MEMORY_PRICE], NOW)
        .map_err(|error| format!("{error:?}"))?;

    check_eq!(report.items.len(), 2);
    check_eq!(
        report
            .items
            .get(0)
            .ok_or_else(|| "expected report item".to_owned())?
            .observation,
        orphan_task()
    );
    check_eq!(
        report
            .items
            .get(0)
            .ok_or_else(|| "expected report item".to_owned())?
            .policy_id,
        "wcontainers05.orphaned_fargate_task"
    );
    check_eq!(
        report
            .items
            .get(0)
            .ok_or_else(|| "expected report item".to_owned())?
            .evidence_source,
        "ecs:ListTasks+DescribeTasks+complete-service-scope"
    );
    check_eq!(
        report
            .items
            .get(0)
            .ok_or_else(|| "expected report item".to_owned())?
            .decision,
        Decision::Projected {
            monthly_savings_micro_usd: 1_440_000_000,
            vcpu_monthly_micro_usd: 720_000_000,
            memory_monthly_micro_usd: Some(720_000_000),
            currency: "USD",
            projection_seconds: 30 * 24 * 60 * 60,
            remediation: "review ownership and stop the standalone task",
        }
    );

    check_eq!(
        report
            .items
            .get(1)
            .ok_or_else(|| "expected report item".to_owned())?
            .observation,
        service()
    );
    check_eq!(
        report
            .items
            .get(1)
            .ok_or_else(|| "expected report item".to_owned())?
            .policy_id,
        "wcontainers05.underutilized_ecs_cpu"
    );
    check_eq!(
        report
            .items
            .get(1)
            .ok_or_else(|| "expected report item".to_owned())?
            .evidence_source,
        "ecs:DescribeServices+cloudwatch:CPUUtilization"
    );
    check_eq!(
        report
            .items
            .get(1)
            .ok_or_else(|| "expected report item".to_owned())?
            .decision,
        Decision::Projected {
            monthly_savings_micro_usd: 720_000_000,
            vcpu_monthly_micro_usd: 720_000_000,
            memory_monthly_micro_usd: None,
            currency: "USD",
            projection_seconds: 30 * 24 * 60 * 60,
            remediation: "review and deploy the evidenced lower service CPU allocation",
        }
    );
    check_eq!(report.total_projected_savings_micro_usd, 2_160_000_000);
    Ok(())
}

#[test]
fn isolated_report_results_keep_each_policy_id_and_priced_components() -> Result<(), String> {
    let task_report = assess_report(&[orphan_task()], &[PRICE, MEMORY_PRICE], NOW)
        .map_err(|error| format!("{error:?}"))?;
    check_eq!(task_report.items.len(), 1);
    check_eq!(
        task_report
            .items
            .get(0)
            .ok_or_else(|| "expected report item".to_owned())?
            .policy_id,
        "wcontainers05.orphaned_fargate_task"
    );
    check_eq!(
        task_report
            .items
            .get(0)
            .ok_or_else(|| "expected report item".to_owned())?
            .observation,
        orphan_task()
    );
    check_eq!(
        task_report
            .items
            .get(0)
            .ok_or_else(|| "expected report item".to_owned())?
            .evidence_source,
        "ecs:ListTasks+DescribeTasks+complete-service-scope"
    );
    check_eq!(
        task_report
            .items
            .get(0)
            .ok_or_else(|| "expected report item".to_owned())?
            .decision,
        Decision::Projected {
            monthly_savings_micro_usd: 1_440_000_000,
            vcpu_monthly_micro_usd: 720_000_000,
            memory_monthly_micro_usd: Some(720_000_000),
            currency: "USD",
            projection_seconds: 30 * 24 * 60 * 60,
            remediation: "review ownership and stop the standalone task",
        }
    );

    let service_report =
        assess_report(&[service()], &[PRICE], NOW).map_err(|error| format!("{error:?}"))?;
    check_eq!(service_report.items.len(), 1);
    check_eq!(
        service_report
            .items
            .get(0)
            .ok_or_else(|| "expected report item".to_owned())?
            .policy_id,
        "wcontainers05.underutilized_ecs_cpu"
    );
    check_eq!(
        service_report
            .items
            .get(0)
            .ok_or_else(|| "expected report item".to_owned())?
            .observation,
        service()
    );
    check_eq!(
        service_report
            .items
            .get(0)
            .ok_or_else(|| "expected report item".to_owned())?
            .evidence_source,
        "ecs:DescribeServices+cloudwatch:CPUUtilization"
    );
    check_eq!(
        service_report
            .items
            .get(0)
            .ok_or_else(|| "expected report item".to_owned())?
            .decision,
        Decision::Projected {
            monthly_savings_micro_usd: 720_000_000,
            vcpu_monthly_micro_usd: 720_000_000,
            memory_monthly_micro_usd: None,
            currency: "USD",
            projection_seconds: 30 * 24 * 60 * 60,
            remediation: "review and deploy the evidenced lower service CPU allocation",
        }
    );
    Ok(())
}

#[test]
fn service_duplicates_and_conflicts_are_resolved_by_the_report_consumer() -> Result<(), String> {
    let duplicate = assess_report(&[service(), service()], &[PRICE], NOW)
        .map_err(|error| format!("{error:?}"))?;
    check_eq!(duplicate.items.len(), 1);
    check_eq!(
        duplicate
            .items
            .get(0)
            .ok_or_else(|| "expected report item".to_owned())?
            .policy_id,
        "wcontainers05.underutilized_ecs_cpu"
    );
    check_eq!(
        duplicate
            .items
            .get(0)
            .ok_or_else(|| "expected report item".to_owned())?
            .observation,
        service()
    );
    check!(matches!(
        duplicate
            .items
            .get(0)
            .ok_or_else(|| "expected report item".to_owned())?
            .decision,
        Decision::Projected { .. }
    ));
    check!(duplicate.total_projected_savings_micro_usd > 0);

    let Observation::EcsServiceCpu(mut changed_service) = service() else {
        return Err("unexpected fixture variant".to_owned())
    };
    changed_service.mean_cpu_percent = Some(18);
    let changed_service = Observation::EcsServiceCpu(changed_service);
    let observation_permutations: [[Observation<'static>; 2]; 2] =
        [[service(), changed_service], [changed_service, service()]];
    for observations in &observation_permutations {
        let conflict =
            assess_report(observations, &[PRICE], NOW).map_err(|error| format!("{error:?}"))?;
        check_eq!(conflict.items.len(), 1);
        check_eq!(
            conflict
                .items
                .get(0)
                .ok_or_else(|| "expected report item".to_owned())?
                .policy_id,
            "wcontainers05.underutilized_ecs_cpu"
        );
        check_eq!(
            conflict
                .items
                .get(0)
                .ok_or_else(|| "expected report item".to_owned())?
                .evidence_source,
            "ecs:DescribeServices+cloudwatch:CPUUtilization"
        );
        check_eq!(
            conflict
                .items
                .get(0)
                .ok_or_else(|| "expected report item".to_owned())?
                .decision,
            Decision::NotAssessed(NotAssessedReason::ConflictingDuplicateEvidence)
        );
        check_eq!(conflict.total_projected_savings_micro_usd, 0);
    }
    Ok(())
}

#[test]
fn same_service_name_in_distinct_regions_keeps_scoped_report_identity() -> Result<(), String> {
    let Observation::EcsServiceCpu(mut west) = service() else {
        return Err("expected ECS service fixture".to_owned());
    };
    west.region = "us-west-2";
    let west = Observation::EcsServiceCpu(west);
    let west_price = VcpuHourPrice {
        sku: "ecs-fargate-cpu-west-offer-1",
        usage_type: "USW2-Fargate-vCPU-Hours:perCPU",
        region: "us-west-2",
        ..PRICE
    };

    let separate = assess_report(&[service(), west], &[PRICE, west_price], NOW)
        .map_err(|error| format!("{error:?}"))?;
    check_eq!(separate.items.len(), 2);
    check_eq!(separate.total_projected_savings_micro_usd, 1_440_000_000);
    for item in &separate.items {
        check_eq!(item.subject, "service/api");
        check_eq!(item.policy_id, "wcontainers05.underutilized_ecs_cpu");
        check_eq!(
            item.evidence_source,
            "ecs:DescribeServices+cloudwatch:CPUUtilization"
        );
        check!(matches!(item.decision, Decision::Projected { .. }));
        let Observation::EcsServiceCpu(row) = item.observation else {
            return Err("expected ECS service report observation".to_owned());
        };
        check!(row.region == "us-east-1" || row.region == "us-west-2");
    }
    check!(separate.items.iter().any(|item| {
        matches!(item.observation, Observation::EcsServiceCpu(row) if row.region == "us-east-1")
    }));
    check!(separate.items.iter().any(|item| {
        matches!(item.observation, Observation::EcsServiceCpu(row) if row.region == "us-west-2")
    }));

    let replayed = assess_report(
        &[service(), service(), west, west],
        &[PRICE, west_price],
        NOW,
    )
    .map_err(|error| format!("{error:?}"))?;
    check_eq!(replayed.items.len(), 2);
    check_eq!(
        replayed.total_projected_savings_micro_usd,
        separate.total_projected_savings_micro_usd
    );

    let Observation::EcsServiceCpu(mut changed_east) = service() else {
        return Err("expected ECS service fixture".to_owned());
    };
    changed_east.mean_cpu_percent = Some(18);
    let changed_east = Observation::EcsServiceCpu(changed_east);
    let observation_permutations: [[Observation<'static>; 3]; 2] = [
        [service(), changed_east, west],
        [changed_east, service(), west],
    ];
    for observations in &observation_permutations {
        let adverse = assess_report(observations, &[PRICE, west_price], NOW)
            .map_err(|error| format!("{error:?}"))?;
        check_eq!(adverse.items.len(), 2);
        check_eq!(adverse.total_projected_savings_micro_usd, 720_000_000);
        let east = adverse.items.iter().find(|item| {
            matches!(item.observation, Observation::EcsServiceCpu(row) if row.region == "us-east-1")
        }).ok_or_else(|| "missing us-east-1 report row".to_owned())?;
        check_eq!(
            east.decision,
            Decision::NotAssessed(NotAssessedReason::ConflictingDuplicateEvidence)
        );
        let west_row = adverse.items.iter().find(|item| {
            matches!(item.observation, Observation::EcsServiceCpu(row) if row.region == "us-west-2")
        }).ok_or_else(|| "missing us-west-2 report row".to_owned())?;
        check!(matches!(west_row.decision, Decision::Projected { .. }));

        let recovered = assess_report(&[service(), west], &[PRICE, west_price], NOW)
            .map_err(|error| format!("{error:?}"))?;
        check_eq!(recovered.items.len(), 2);
        check_eq!(recovered.total_projected_savings_micro_usd, 1_440_000_000);
        check!(
            recovered
                .items
                .iter()
                .all(|item| matches!(item.decision, Decision::Projected { .. }))
        );
    }
    Ok(())
}

#[test]
fn batch_report_consumer_preserves_success_rejection_and_recovery_per_policy() -> Result<(), String>
{
    let task_ok = assess_report(&[orphan_task(), orphan_task()], &[], NOW)
        .map_err(|error| format!("{error:?}"))?;
    check_eq!(task_ok.items.len(), 1);
    check_eq!(
        task_ok
            .items
            .get(0)
            .ok_or_else(|| "expected report item".to_owned())?
            .policy_id,
        "wcontainers05.orphaned_fargate_task"
    );
    check_eq!(
        task_ok
            .items
            .get(0)
            .ok_or_else(|| "expected report item".to_owned())?
            .decision,
        Decision::NotAssessed(NotAssessedReason::MissingPrice)
    );
    check_eq!(task_ok.total_projected_savings_micro_usd, 0);

    let Observation::FargateTask(mut task_missing_scope) = orphan_task() else {
        return Err("unexpected fixture variant".to_owned())
    };
    task_missing_scope.scope = None;
    let task_rejected = assess_report(&[Observation::FargateTask(task_missing_scope)], &[], NOW)
        .map_err(|error| format!("{error:?}"))?;
    check_eq!(task_rejected.items.len(), 1);
    check_eq!(
        task_rejected
            .items
            .get(0)
            .ok_or_else(|| "expected report item".to_owned())?
            .decision,
        Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence)
    );
    check_eq!(task_rejected.total_projected_savings_micro_usd, 0);
    check_eq!(
        assess_report(&[orphan_task()], &[], NOW).map_err(|error| format!("{error:?}"))?,
        task_ok
    );

    let service_ok = assess_report(&[service()], &[], NOW).map_err(|error| format!("{error:?}"))?;
    check_eq!(service_ok.items.len(), 1);
    check_eq!(
        service_ok
            .items
            .get(0)
            .ok_or_else(|| "expected report item".to_owned())?
            .policy_id,
        "wcontainers05.underutilized_ecs_cpu"
    );
    check_eq!(
        service_ok
            .items
            .get(0)
            .ok_or_else(|| "expected report item".to_owned())?
            .decision,
        Decision::NotAssessed(NotAssessedReason::MissingPrice)
    );
    check_eq!(service_ok.total_projected_savings_micro_usd, 0);

    let Observation::EcsServiceCpu(mut service_missing_window) = service() else {
        return Err("unexpected fixture variant".to_owned())
    };
    service_missing_window.metric_window_seconds = None;
    let service_rejected = assess_report(
        &[Observation::EcsServiceCpu(service_missing_window)],
        &[],
        NOW,
    )
    .map_err(|error| format!("{error:?}"))?;
    check_eq!(service_rejected.items.len(), 1);
    check_eq!(
        service_rejected
            .items
            .get(0)
            .ok_or_else(|| "expected report item".to_owned())?
            .decision,
        Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence)
    );
    check_eq!(service_rejected.total_projected_savings_micro_usd, 0);
    check_eq!(
        assess_report(&[service()], &[], NOW).map_err(|error| format!("{error:?}"))?,
        service_ok
    );

    let Observation::EcsServiceCpu(mut active_service) = service() else {
        return Err("unexpected fixture variant".to_owned())
    };
    active_service.active_deployment = Some(true);
    let excluded = assess_report(&[Observation::EcsServiceCpu(active_service)], &[], NOW)
        .map_err(|error| format!("{error:?}"))?;
    check_eq!(excluded.items.len(), 1);
    check_eq!(
        excluded
            .items
            .get(0)
            .ok_or_else(|| "expected report item".to_owned())?
            .decision,
        Decision::NoMatch
    );
    check_eq!(excluded.total_projected_savings_micro_usd, 0);
    Ok(())
}

#[test]
fn eligible_observations_without_authoritative_price_records_remain_unpriced() -> Result<(), String>
{
    check_eq!(
        one!(&assess_current(&[orphan_task()], &[], NOW).map_err(|error| format!("{error:?}"))?)
            .decision,
        Decision::NotAssessed(NotAssessedReason::MissingPrice)
    );
    check_eq!(
        one!(&assess_current(&[service()], &[], NOW).map_err(|error| format!("{error:?}"))?)
            .decision,
        Decision::NotAssessed(NotAssessedReason::MissingPrice)
    );
    Ok(())
}

#[test]
fn orphan_report_requires_both_cpu_and_memory_prices() -> Result<(), String> {
    let report =
        assess_report(&[orphan_task()], &[PRICE], NOW).map_err(|error| format!("{error:?}"))?;
    check_eq!(report.items.len(), 1);
    check_eq!(
        report_item!(&report.items, 0).decision,
        Decision::NotAssessed(NotAssessedReason::MissingPrice)
    );
    check_eq!(report.total_projected_savings_micro_usd, 0);
    Ok(())
}

#[test]
fn stale_and_future_observations_are_unknown_at_the_public_boundary() -> Result<(), String> {
    let Observation::FargateTask(mut stale_task) = orphan_task() else {
        return Err("unexpected fixture variant".to_owned())
    };
    stale_task.observed_at = NOW - 1;
    check_eq!(
        one!(
            &assess_current(
                &[Observation::FargateTask(stale_task)],
                &[PRICE, MEMORY_PRICE],
                NOW
            )
            .map_err(|error| format!("{error:?}"))?
        )
        .decision,
        Decision::NotAssessed(NotAssessedReason::InvalidObservationInterval)
    );
    stale_task.observed_at = NOW + 1;
    check_eq!(
        one!(
            &assess_current(
                &[Observation::FargateTask(stale_task)],
                &[PRICE, MEMORY_PRICE],
                NOW
            )
            .map_err(|error| format!("{error:?}"))?
        )
        .decision,
        Decision::NotAssessed(NotAssessedReason::InvalidObservationInterval)
    );

    let Observation::EcsServiceCpu(mut stale_service) = service() else {
        return Err("unexpected fixture variant".to_owned())
    };
    stale_service.observed_at = NOW - 1;
    check_eq!(
        one!(
            &assess_current(&[Observation::EcsServiceCpu(stale_service)], &[PRICE], NOW)
                .map_err(|error| format!("{error:?}"))?
        )
        .decision,
        Decision::NotAssessed(NotAssessedReason::InvalidObservationInterval)
    );
    stale_service.observed_at = NOW + 1;
    check_eq!(
        one!(
            &assess_current(&[Observation::EcsServiceCpu(stale_service)], &[PRICE], NOW)
                .map_err(|error| format!("{error:?}"))?
        )
        .decision,
        Decision::NotAssessed(NotAssessedReason::InvalidObservationInterval)
    );
    Ok(())
}

#[test]
fn incomplete_dependency_scope_never_matches_or_prices() -> Result<(), String> {
    let Observation::FargateTask(mut task) = orphan_task() else {
        return Err("unexpected fixture variant".to_owned())
    };
    task.scope = Some(ScopeEvidence::Incomplete);
    let result = assess_current(&[Observation::FargateTask(task)], &[PRICE], NOW)
        .map_err(|error| format!("{error:?}"))?;
    check_eq!(
        one!(&result).decision,
        Decision::NotAssessed(NotAssessedReason::IncompleteDependencyScope)
    );

    let eligible_report =
        assess_report(&[service()], &[PRICE], NOW).map_err(|error| format!("{error:?}"))?;
    check!(eligible_report.total_projected_savings_micro_usd > 0);

    for scope in [None, Some(ScopeEvidence::Incomplete)] {
        let Observation::EcsServiceCpu(mut service) = service() else {
            return Err("unexpected fixture variant".to_owned())
        };
        service.scope = scope;
        let report = assess_report(&[Observation::EcsServiceCpu(service)], &[PRICE], NOW)
            .map_err(|error| format!("{error:?}"))?;
        check_eq!(report.items.len(), 1);
        check_eq!(
            report_item!(&report.items, 0).decision,
            if scope == Some(ScopeEvidence::Incomplete) {
                Decision::NotAssessed(NotAssessedReason::IncompleteDependencyScope)
            } else {
                Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence)
            }
        );
        check_eq!(report.total_projected_savings_micro_usd, 0);
    }
    Ok(())
}

#[test]
fn active_deployment_and_protection_are_counterexamples_not_successes() -> Result<(), String> {
    let Observation::EcsServiceCpu(mut active) = service() else {
        return Err("unexpected fixture variant".to_owned())
    };
    active.active_deployment = Some(true);
    let Observation::EcsServiceCpu(mut protected) = service() else {
        return Err("unexpected fixture variant".to_owned())
    };
    protected.protected = Some(true);
    let Observation::FargateTask(mut attached) = orphan_task() else {
        return Err("unexpected fixture variant".to_owned())
    };
    attached.service_attached = Some(true);
    check_eq!(
        one!(
            &assess_current(
                &[Observation::FargateTask(attached)],
                &[PRICE, MEMORY_PRICE],
                NOW,
            )
            .map_err(|error| format!("{error:?}"))?
        )
        .decision,
        Decision::NoMatch
    );
    for observation in [
        Observation::EcsServiceCpu(active),
        Observation::EcsServiceCpu(protected),
    ] {
        let result =
            assess_current(&[observation], &[PRICE], NOW).map_err(|error| format!("{error:?}"))?;
        check_eq!(one!(&result).decision, Decision::NoMatch);
    }
    Ok(())
}

#[test]
fn exact_policy_thresholds_and_adjacent_values_are_deterministic() -> Result<(), String> {
    let Observation::FargateTask(mut task) = orphan_task() else {
        return Err("unexpected fixture variant".to_owned())
    };
    task.started_at = Some(NOW - ORPHAN_LOOKBACK_SECONDS + 1);
    let just_short = assess_current(&[Observation::FargateTask(task)], &[PRICE], NOW)
        .map_err(|error| format!("{error:?}"))?;
    check_eq!(one!(&just_short).decision, Decision::NoMatch);
    task.started_at = Some(NOW - ORPHAN_LOOKBACK_SECONDS);
    let exact = assess_current(
        &[Observation::FargateTask(task)],
        &[PRICE, MEMORY_PRICE],
        NOW,
    )
    .map_err(|error| format!("{error:?}"))?;
    check!(matches!(one!(&exact).decision, Decision::Projected { .. }));

    let Observation::EcsServiceCpu(mut cpu) = service() else {
        return Err("unexpected fixture variant".to_owned())
    };
    cpu.mean_cpu_percent = Some(20);
    let at_threshold = assess_current(&[Observation::EcsServiceCpu(cpu)], &[PRICE], NOW)
        .map_err(|error| format!("{error:?}"))?;
    check_eq!(
        one!(&at_threshold).policy_id,
        "wcontainers05.underutilized_ecs_cpu"
    );
    check_eq!(one!(&at_threshold).decision, Decision::NoMatch);
    cpu.mean_cpu_percent = Some(19);
    let below_threshold = assess_current(&[Observation::EcsServiceCpu(cpu)], &[PRICE], NOW)
        .map_err(|error| format!("{error:?}"))?;
    check_eq!(
        one!(&below_threshold).policy_id,
        "wcontainers05.underutilized_ecs_cpu"
    );
    check!(matches!(
        one!(&below_threshold).decision,
        Decision::Projected { .. }
    ));
    Ok(())
}

#[test]
fn duplicates_collapse_and_conflicts_reject_without_first_wins() -> Result<(), String> {
    let duplicate = orphan_task();
    let same = assess_current(&[duplicate, duplicate], &[PRICE, MEMORY_PRICE], NOW)
        .map_err(|error| format!("{error:?}"))?;
    check_eq!(same.len(), 1);
    check!(matches!(one!(&same).decision, Decision::Projected { .. }));

    let Observation::FargateTask(mut changed) = duplicate else {
        return Err("unexpected fixture variant".to_owned())
    };
    changed.allocated_vcpu_milli = Some(2000);
    let changed = Observation::FargateTask(changed);
    let conflict = assess_current(&[duplicate, changed], &[PRICE, MEMORY_PRICE], NOW)
        .map_err(|error| format!("{error:?}"))?;
    let reverse = assess_current(&[changed, duplicate], &[PRICE, MEMORY_PRICE], NOW)
        .map_err(|error| format!("{error:?}"))?;
    for result in [&conflict, &reverse] {
        check_eq!(result.len(), 1);
        check_eq!(
            one!(result).decision,
            Decision::NotAssessed(NotAssessedReason::ConflictingDuplicateEvidence)
        );
    }
    Ok(())
}

#[test]
fn price_join_requires_current_unique_exact_price_and_exact_projection() -> Result<(), String> {
    check_eq!(
        one!(
            &assess_current(&[orphan_task()], &[MEMORY_PRICE], NOW)
                .map_err(|error| format!("{error:?}"))?
        )
        .decision,
        Decision::NotAssessed(NotAssessedReason::MissingPrice)
    );

    let wrong_cpu_region = VcpuHourPrice {
        usage_type: "USW2-Fargate-vCPU-Hours:perCPU",
        ..PRICE
    };
    let unrelated_cpu_usage = VcpuHourPrice {
        usage_type: "USE1-Unrelated-Fargate-vCPU-Hours:perCPU",
        ..PRICE
    };
    check_eq!(
        one!(
            &assess_current(&[service()], &[unrelated_cpu_usage], NOW)
                .map_err(|error| format!("{error:?}"))?
        )
        .decision,
        Decision::NotAssessed(NotAssessedReason::MissingPrice)
    );
    check!(matches!(
        one!(
            &assess_current(&[service()], &[unrelated_cpu_usage, PRICE], NOW)
                .map_err(|error| format!("{error:?}"))?
        )
        .decision,
        Decision::Projected { .. }
    ));

    check_eq!(
        one!(
            &assess_current(&[orphan_task()], &[wrong_cpu_region, MEMORY_PRICE], NOW)
                .map_err(|error| format!("{error:?}"))?
        )
        .decision,
        Decision::NotAssessed(NotAssessedReason::MissingPrice)
    );
    let wrong_memory_region = VcpuHourPrice {
        usage_type: "USW2-Fargate-GB-Hours:perGB",
        ..MEMORY_PRICE
    };
    let unrelated_memory_usage = VcpuHourPrice {
        usage_type: "USE1-Unrelated-Fargate-GB-Hours:perGB",
        ..MEMORY_PRICE
    };
    check_eq!(
        one!(
            &assess_current(&[orphan_task()], &[PRICE, unrelated_memory_usage], NOW,)
                .map_err(|error| format!("{error:?}"))?
        )
        .decision,
        Decision::NotAssessed(NotAssessedReason::MissingPrice)
    );
    check_eq!(
        one!(
            &assess_current(&[orphan_task()], &[PRICE, wrong_memory_region], NOW)
                .map_err(|error| format!("{error:?}"))?
        )
        .decision,
        Decision::NotAssessed(NotAssessedReason::MissingPrice)
    );

    let historical = VcpuHourPrice {
        effective_at: NOW - 1,
        unit: "Hours",
        ..PRICE
    };
    check_eq!(
        one!(
            &assess_current(&[orphan_task()], &[historical, MEMORY_PRICE], NOW)
                .map_err(|error| format!("{error:?}"))?
        )
        .decision,
        one!(
            &assess_current(&[orphan_task()], &[PRICE, MEMORY_PRICE], NOW)
                .map_err(|error| format!("{error:?}"))?
        )
        .decision
    );
    let conflicting = VcpuHourPrice {
        micro_usd_per_unit_hour: 2_000_000,
        ..PRICE
    };
    check_eq!(
        one!(
            &assess_current(&[orphan_task()], &[PRICE, conflicting, MEMORY_PRICE], NOW)
                .map_err(|error| format!("{error:?}"))?
        )
        .decision,
        Decision::NotAssessed(NotAssessedReason::AmbiguousPrice)
    );
    let distinct_offer = VcpuHourPrice {
        sku: "ecs-fargate-cpu-offer-2",
        ..PRICE
    };
    check_eq!(
        one!(
            &assess_current(&[service()], &[PRICE, distinct_offer], NOW)
                .map_err(|error| format!("{error:?}"))?
        )
        .decision,
        Decision::NotAssessed(NotAssessedReason::AmbiguousPrice)
    );
    let short_hour_label = VcpuHourPrice {
        unit: "Hr",
        ..PRICE
    };
    check!(matches!(
        one!(
            &assess_current(&[service()], &[short_hour_label], NOW)
                .map_err(|error| format!("{error:?}"))?
        )
        .decision,
        Decision::Projected { .. }
    ));

    let inexact = VcpuHourPrice {
        micro_usd_per_unit_hour: 1,
        ..PRICE
    };
    check_eq!(
        one!(
            &assess_current(&[orphan_task()], &[inexact, MEMORY_PRICE], NOW)
                .map_err(|error| format!("{error:?}"))?
        )
        .decision,
        Decision::NotAssessed(NotAssessedReason::InexactProjection)
    );
    Ok(())
}

#[test]
fn mixed_slice_keeps_each_policy_id_and_observation_period_separate() -> Result<(), String> {
    let result = assess_current(&[service(), orphan_task()], &[PRICE, MEMORY_PRICE], NOW)
        .map_err(|error| format!("{error:?}"))?;
    check_eq!(result.len(), 2);
    check_eq!(
        result
            .get(0)
            .ok_or_else(|| "service result is present".to_owned())?
            .policy_id,
        "wcontainers05.underutilized_ecs_cpu"
    );
    check_eq!(
        result
            .get(1)
            .ok_or_else(|| "task result is present".to_owned())?
            .policy_id,
        "wcontainers05.orphaned_fargate_task"
    );
    check!(result.iter().all(|item| item.observed_at == NOW));
    Ok(())
}

#[test]
fn zero_reducible_cpu_is_no_match_for_each_policy_id() -> Result<(), String> {
    let Observation::FargateTask(mut task) = orphan_task() else {
        return Err("unexpected fixture variant".to_owned())
    };
    task.allocated_vcpu_milli = Some(0);
    let task_result = assess_current(
        &[Observation::FargateTask(task)],
        &[PRICE, MEMORY_PRICE],
        NOW,
    )
    .map_err(|error| format!("{error:?}"))?;
    check_eq!(
        one!(&task_result).policy_id,
        "wcontainers05.orphaned_fargate_task"
    );
    check_eq!(one!(&task_result).decision, Decision::NoMatch);

    let Observation::EcsServiceCpu(mut service_evidence) = service() else {
        return Err("unexpected fixture variant".to_owned())
    };
    service_evidence.target_vcpu_milli = service_evidence.allocated_vcpu_milli;
    let service_result = assess_current(
        &[Observation::EcsServiceCpu(service_evidence)],
        &[PRICE],
        NOW,
    )
    .map_err(|error| format!("{error:?}"))?;
    check_eq!(
        one!(&service_result).policy_id,
        "wcontainers05.underutilized_ecs_cpu"
    );
    check_eq!(one!(&service_result).decision, Decision::NoMatch);
    Ok(())
}

#[test]
fn zero_target_cpu_is_rejected_even_with_valid_price_and_zero_minimum() -> Result<(), String> {
    let Observation::EcsServiceCpu(mut service_evidence) = service() else {
        return Err("unexpected fixture variant".to_owned())
    };
    service_evidence.allocated_vcpu_milli = Some(2000);
    service_evidence.target_vcpu_milli = Some(0);
    service_evidence.minimum_safe_vcpu_milli = Some(0);
    let result = assess_current(
        &[Observation::EcsServiceCpu(service_evidence)],
        &[PRICE],
        NOW,
    )
    .map_err(|error| format!("{error:?}"))?;
    check_eq!(
        one!(&result).policy_id,
        "wcontainers05.underutilized_ecs_cpu"
    );
    check_eq!(one!(&result).decision, Decision::NoMatch);
    Ok(())
}

#[test]
fn price_and_evidence_are_distinct_gates_and_valid_evidence_recovers() -> Result<(), String> {
    let price_missing =
        assess_current(&[orphan_task()], &[], NOW).map_err(|error| format!("{error:?}"))?;
    check_eq!(
        one!(&price_missing).decision,
        Decision::NotAssessed(NotAssessedReason::MissingPrice)
    );

    let Observation::FargateTask(mut missing_age) = orphan_task() else {
        return Err("unexpected fixture variant".to_owned())
    };
    missing_age.started_at = None;
    let evidence_missing = assess_current(&[Observation::FargateTask(missing_age)], &[], NOW)
        .map_err(|error| format!("{error:?}"))?;
    check_eq!(
        one!(&evidence_missing).decision,
        Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence)
    );

    let recovered = assess_current(&[orphan_task()], &[PRICE, MEMORY_PRICE], NOW)
        .map_err(|error| format!("{error:?}"))?;
    check!(matches!(
        one!(&recovered).decision,
        Decision::Projected { .. }
    ));
    Ok(())
}

#[test]
fn future_only_price_is_missing_until_its_effective_cutover() -> Result<(), String> {
    let future = VcpuHourPrice {
        effective_at: NOW + 1,
        ..PRICE
    };
    check_eq!(
        one!(&assess_current(&[service()], &[future], NOW).map_err(|error| format!("{error:?}"))?)
            .decision,
        Decision::NotAssessed(NotAssessedReason::MissingPrice)
    );
    let Observation::EcsServiceCpu(mut evidence) = service() else {
        return Err("unexpected fixture variant".to_owned())
    };
    evidence.observed_at = NOW + 1;
    check!(matches!(
        one!(
            &assess_current(&[Observation::EcsServiceCpu(evidence)], &[future], NOW + 1)
                .map_err(|error| format!("{error:?}"))?
        )
        .decision,
        Decision::Projected { .. }
    ));
    Ok(())
}

#[test]
fn latest_effective_price_applies_at_inclusive_cutover_and_hour_units_are_canonical()
-> Result<(), String> {
    let Observation::EcsServiceCpu(mut evidence) = service() else {
        return Err("unexpected fixture variant".to_owned())
    };
    let earlier = VcpuHourPrice {
        effective_at: NOW - 1,
        unit: "Hours",
        ..PRICE
    };
    let later = VcpuHourPrice {
        effective_at: NOW + 100,
        unit: "hours",
        micro_usd_per_unit_hour: 2_000_000,
        ..PRICE
    };
    let canonical_unit_duplicate = VcpuHourPrice {
        unit: "Hour",
        ..earlier
    };
    check!(matches!(
        one!(
            &assess_current(
                &[Observation::EcsServiceCpu(evidence)],
                &[earlier, canonical_unit_duplicate],
                NOW,
            )
            .map_err(|error| format!("{error:?}"))?
        )
        .decision,
        Decision::Projected { .. }
    ));
    let before = assess_current(
        &[Observation::EcsServiceCpu(evidence)],
        &[earlier, later],
        NOW,
    )
    .map_err(|error| format!("{error:?}"))?;
    check_eq!(
        one!(&before).decision,
        Decision::Projected {
            monthly_savings_micro_usd: 720_000_000,
            vcpu_monthly_micro_usd: 720_000_000,
            memory_monthly_micro_usd: None,
            currency: "USD",
            projection_seconds:
                inventory_assessment::waste::wcontainers05::CURRENT_PROJECTION_SECONDS,
            remediation: "review and deploy the evidenced lower service CPU allocation",
        }
    );

    evidence.observed_at = NOW + 100;
    let at_cutover = assess_current(
        &[Observation::EcsServiceCpu(evidence)],
        &[earlier, later],
        NOW + 100,
    )
    .map_err(|error| format!("{error:?}"))?;
    check_eq!(
        one!(&at_cutover).decision,
        Decision::Projected {
            monthly_savings_micro_usd: 1_440_000_000,
            vcpu_monthly_micro_usd: 1_440_000_000,
            memory_monthly_micro_usd: None,
            currency: "USD",
            projection_seconds:
                inventory_assessment::waste::wcontainers05::CURRENT_PROJECTION_SECONDS,
            remediation: "review and deploy the evidenced lower service CPU allocation",
        }
    );
    Ok(())
}
