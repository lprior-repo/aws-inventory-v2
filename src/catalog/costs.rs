use super::{EMBEDDED, RuntimeCatalog};
use anyhow::{Context, Result, ensure};
use inventory_core::catalog::runtime::{CallablePlan, ExecutionIndex, ExecutionStage, PlanPurpose};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read},
    path::Path,
};

const SCALE: [u64; 3] = [100, 1_000, 10_000];

#[derive(Clone, Default, Serialize)]
struct Measured {
    attempts: u64,
    attempt_us_sum: u64,
    committed_rows: u64,
    throttles: u64,
    derived: u64,
    last_response_us: Option<u64>,
    commit_us_sum: u64,
    first_attempt_us: Option<u64>,
    first_row_commit_us: Option<u64>,
    last_row_commit_us: Option<u64>,
    last_page_commit_us: Option<u64>,
    rows_by_12s: u64,
}

#[derive(Clone, Default)]
struct ServiceMeasured {
    callable_operations: u64,
    metrics: Measured,
}

struct TraceMetrics<'a> {
    operations: Vec<Measured>,
    services: std::collections::BTreeMap<&'a str, ServiceMeasured>,
}

pub fn report(trace: Option<&Path>) -> Result<Value> {
    let catalog = RuntimeCatalog::from_bytes(EMBEDDED)?;
    let mut index = ExecutionIndex::build(&catalog)?;
    index.prefer_listed_identities(&[])?;
    let measured = trace.map(|path| read_trace(&catalog, path)).transpose()?;
    let operations = catalog
        .plans()
        .iter()
        .enumerate()
        .map(|(i, plan)| {
            operation(
                &index,
                plan,
                measured
                    .as_ref()
                    .and_then(|item_trace| item_trace.operations.get(i)),
            )
        })
        .collect::<Result<Vec<_>>>()?;
    let services = measured.as_ref().map_or(Value::Null, |trace_ref| {
        Value::Array(
            trace_ref
                .services
                .iter()
                .map(|(service, item_measured)| {
                    let metrics = &item_measured.metrics;
                    json!({
                        "service": service,
                        "callable_operations": item_measured.callable_operations,
                        "attempts": metrics.attempts,
                        "throttles": metrics.throttles,
                        "committed_rows": metrics.committed_rows,
                        "first_attempt_us": metrics.first_attempt_us,
                        "last_response_us": metrics.last_response_us,
                        "first_row_commit_us": metrics.first_row_commit_us,
                        "last_row_commit_us": metrics.last_row_commit_us,
                        "last_page_commit_us": metrics.last_page_commit_us,
                        "rows_by_12s": metrics.rows_by_12s,
                    })
                })
                .collect(),
        )
    });
    Ok(json!({
        "callable_operations": operations.len(), "scales": SCALE,
        "model": "Per account, applicable region and branch. N distinct eligible child bindings (first page each), or N root items at full page size. Unknown size is null. Excludes retries, extra child pages and conditional savings. Trace counts cover all regions.",
        "direct_requests": "Direct enumeration, before listed-identity optimizations (sweep --details).",
        "listed_requests": "Best case for a fresh, unfiltered standalone sweep with complete list evidence. Fallback requests are not included.",
        "cost": "Scheduling weight, not a request count or duration. Uses the operation's scope and modeled pagination plus branch dependencies and quota policy.",
        "operations": operations,
        "services": services
    }))
}

fn operation(
    index: &ExecutionIndex<'_, '_>,
    plan: &CallablePlan<'_>,
    measured: Option<&Measured>,
) -> Result<Value> {
    let service = plan.service_name();
    let operation = plan.operation_name();
    let id = index
        .plan_id(service, operation)
        .context("missing plan in execution index")?;
    let skipped = index.listed_detail_skipped(service, operation);
    let mode = match (service, operation) {
        ("lambda", "ListVersionsByFunction") => "regional_versions",
        ("lambda", "ListProvisionedConcurrencyConfigs") | ("sfn", "ListStateMachineAliases") => {
            "conditional_versions"
        }
        ("eventbridge", "DescribeRule") => "listed_batch",
        _ if skipped => "listed_identity",
        _ => "direct",
    };
    let inner_measured = measured.map(|metric| {
        let mut metric_copy = metric.clone();
        if metric_copy.attempts == 0 {
            metric_copy.last_response_us = Some(0);
        }
        metric_copy
    });
    let page = plan.pagination();
    let requested = page.page_size.as_ref().map(|size| size.max);
    let limit = requested.or(page.max_page_size).filter(|n| *n > 0);
    let branches = index.stages_for_plan(id).iter().map(|stage| {
        let children = index.dependents(stage.id()).len();
        let size = requested.or_else(|| fixed_limit(plan, stage)).or(limit);
        let requests = SCALE.map(|n| estimate(plan, stage, size, n));
        let downstream = index.downstream_count(stage.id());
        let policy = match stage.branch().and_then(|b| b.row_policy.as_ref()) {
            Some(policy) => policy,
            None => plan.row_policy(),
        };
        let conditional_child = policy.child.as_ref().map(|child| child.operation.as_ref());
        let parents: Vec<_> = index.parents(stage.id()).iter().filter_map(|parent| index.stage(*parent))
            .filter_map(|s| index.plan(s.plan_id())).map(|p| [p.service_name(), p.operation_name()]).collect();
        json!({"branch":stage.branch().map(|b| &b.discriminator), "scope":format!("{:?}", stage.scope()),
            "parents":parents, "requires_parent":stage.requires_parent(), "dependents":children,
            "cost":inventory_sweep::cold_start_cost(plan, downstream), "direct_requests":requests,
            "conditional_child":conditional_child, "listed_skips":plan.skips(),
            "page_size":size, "unknown_page_size_request_bounds":if requests.iter().all(Option::is_none) { Some(SCALE.map(|n| [1, n])) } else { None },
            "listed_requests":if matches!(mode, "listed_identity" | "regional_versions" | "listed_batch") { [Some(0); 3] } else { requests }})
    }).collect::<Vec<_>>();
    Ok(
        json!({"service":service,"operation":operation,"kind":plan.kind().as_str(),"mode":mode,
        "quota_group":inventory_sweep::cold_quota_group(plan),"page_size":limit,"paginated":!page.tokens.is_empty(),
        "paced_interval_ns":inventory_sweep::throttle_spacing(plan).map(|d| d.as_nanos()),
        "emissions":plan.resource_emissions().iter().map(|e| e.kind().as_str()).collect::<Vec<_>>(),
        "stages":branches,"measured":inner_measured}),
    )
}

fn fixed_limit(plan: &CallablePlan<'_>, stage: &ExecutionStage<'_>) -> Option<u32> {
    use inventory_core::catalog::runtime::{BindingSource, BindingValue};
    plan.effective_bindings(stage.branch()).find_map(|binding| {
        let [field] = binding.path.as_ref() else {
            return None;
        };
        let BindingSource::Fixed(BindingValue::Integer(value)) = binding.source else {
            return None;
        };
        match plan.service().field_name(*field).ok()? {
            "MaxResults" | "maxResults" | "MaxItems" | "MaxRecords" | "PageSize" | "Limit"
            | "limit" => u32::try_from(value).ok().filter(|n| *n != 0),
            _ => None,
        }
    })
}

fn estimate(
    plan: &CallablePlan<'_>,
    stage: &ExecutionStage<'_>,
    limit: Option<u32>,
    n: u64,
) -> Option<u64> {
    if stage.requires_parent() || matches!(plan.purpose(), PlanPurpose::TagEndpoint(_)) {
        return Some(n);
    }
    if plan.pagination().tokens.is_empty() {
        return Some(1);
    }
    limit.map(|size| n.div_ceil(u64::from(size)))
}

fn read_trace<'a>(catalog: &'a RuntimeCatalog<'_>, path: &Path) -> Result<TraceMetrics<'a>> {
    let mut metrics = vec![Measured::default(); catalog.plans().len()];
    let mut input = BufReader::new(super::open_regular(path)?);
    let mut line = String::new();
    let mut remaining = input.get_ref().metadata()?.len();
    ensure!(remaining <= 1 << 30, "trace exceeds 1 GiB");
    let trace_bytes = remaining;
    for _ in 0..trace_bytes {
        if remaining == 0 {
            break;
        }
        line.clear();
        let size = (&mut input)
            .take(remaining.min(1_048_577))
            .read_line(&mut line)?;
        ensure!(
            size > 0 && size <= 1_048_576,
            "trace truncated or line exceeds 1 MiB"
        );
        remaining = remaining
            .checked_sub(u64::try_from(size)?)
            .context("invalid trace size")?;
        observe(catalog, &mut metrics, &line)?;
    }
    ensure!(
        metrics.iter().any(|m| m.attempts > 0),
        "no catalog attempts in inventory_timing trace"
    );
    let mut services = std::collections::BTreeMap::<&str, ServiceMeasured>::new();
    catalog
        .plans()
        .iter()
        .zip(&metrics)
        .for_each(|(plan, metric)| {
            let service = services.entry(plan.service_name()).or_default();
            service.callable_operations = service.callable_operations.saturating_add(1);
            merge_metrics(&mut service.metrics, metric);
        });
    Ok(TraceMetrics {
        operations: metrics,
        services,
    })
}

fn merge_metrics(target: &mut Measured, source: &Measured) {
    target.attempts = target.attempts.saturating_add(source.attempts);
    target.throttles = target.throttles.saturating_add(source.throttles);
    target.committed_rows = target.committed_rows.saturating_add(source.committed_rows);
    target.rows_by_12s = target.rows_by_12s.saturating_add(source.rows_by_12s);
    target.first_attempt_us = minimum(target.first_attempt_us, source.first_attempt_us);
    target.last_response_us = maximum(target.last_response_us, source.last_response_us);
    target.first_row_commit_us = minimum(target.first_row_commit_us, source.first_row_commit_us);
    target.last_row_commit_us = maximum(target.last_row_commit_us, source.last_row_commit_us);
    target.last_page_commit_us = maximum(target.last_page_commit_us, source.last_page_commit_us);
}

fn minimum(left: Option<u64>, right: Option<u64>) -> Option<u64> {
    match (left, right) {
        (Some(present_left), Some(present_right)) => Some(present_left.min(present_right)),
        (Some(value), None) | (None, Some(value)) => Some(value),
        (None, None) => None,
    }
}

fn maximum(left: Option<u64>, right: Option<u64>) -> Option<u64> {
    match (left, right) {
        (Some(present_left), Some(present_right)) => Some(present_left.max(present_right)),
        (Some(value), None) | (None, Some(value)) => Some(value),
        (None, None) => None,
    }
}

#[derive(Default)]
struct TraceFields<'a> {
    kind: Option<&'a str>,
    service: Option<&'a str>,
    operation: Option<&'a str>,
    class: Option<&'a str>,
    start_us: Option<&'a str>,
    elapsed_us: Option<&'a str>,
    rows: Option<&'a str>,
    ok: Option<&'a str>,
}

fn parse_trace_fields(fields: &str) -> TraceFields<'_> {
    fields
        .split_ascii_whitespace()
        .filter_map(|part| part.split_once('='))
        .fold(TraceFields::default(), |mut item_fields, (name, value)| {
            let inner_value = value.trim_matches('"');
            match name {
                "kind" if item_fields.kind.is_none() => item_fields.kind = Some(inner_value),
                "service" if item_fields.service.is_none() => {
                    item_fields.service = Some(inner_value)
                }
                "operation" if item_fields.operation.is_none() => {
                    item_fields.operation = Some(inner_value)
                }
                "class" if item_fields.class.is_none() => item_fields.class = Some(inner_value),
                "start_us" if item_fields.start_us.is_none() => {
                    item_fields.start_us = Some(inner_value)
                }
                "elapsed_us" if item_fields.elapsed_us.is_none() => {
                    item_fields.elapsed_us = Some(inner_value)
                }
                "rows" if item_fields.rows.is_none() => item_fields.rows = Some(inner_value),
                "ok" if item_fields.ok.is_none() => item_fields.ok = Some(inner_value),
                _ => {}
            }
            item_fields
        })
}

fn observe_attempt(sample: &mut Measured, fields: &TraceFields<'_>) -> Result<()> {
    let number = |value: Option<&str>| -> Result<u64> {
        Ok(value.context("missing timing field")?.parse()?)
    };
    sample.attempts = sample.attempts.saturating_add(1);
    sample.throttles = sample
        .throttles
        .saturating_add(u64::from(fields.class == Some("throttled")));
    let elapsed = number(fields.elapsed_us)?;
    sample.attempt_us_sum = sample.attempt_us_sum.saturating_add(elapsed);
    let start = number(fields.start_us)?;
    let end = start
        .checked_add(elapsed)
        .context("invalid attempt timing")?;
    sample.first_attempt_us = minimum(sample.first_attempt_us, Some(start));
    sample.last_response_us = maximum(sample.last_response_us, Some(end));
    Ok(())
}

fn commit_row_timing(sample: &mut Measured, end: u64, rows: u64) {
    if rows == 0 {
        return;
    }
    sample.first_row_commit_us = minimum(sample.first_row_commit_us, Some(end));
    sample.last_row_commit_us = maximum(sample.last_row_commit_us, Some(end));
    if end <= 12_000_000 {
        sample.rows_by_12s = sample.rows_by_12s.saturating_add(rows);
    }
}

fn observe_page_commit(sample: &mut Measured, fields: &TraceFields<'_>) -> Result<()> {
    if fields.ok != Some("true") {
        return Ok(());
    }
    let number = |value: Option<&str>| -> Result<u64> {
        Ok(value.context("missing timing field")?.parse()?)
    };
    let elapsed = number(fields.elapsed_us)?;
    let end = number(fields.start_us)?
        .checked_add(elapsed)
        .context("invalid page commit timing")?;
    let rows = number(fields.rows)?;
    sample.commit_us_sum = sample.commit_us_sum.saturating_add(elapsed);
    sample.committed_rows = sample.committed_rows.saturating_add(rows);
    sample.last_page_commit_us = maximum(sample.last_page_commit_us, Some(end));
    commit_row_timing(sample, end, rows);
    Ok(())
}

fn observe(catalog: &RuntimeCatalog<'_>, metrics: &mut [Measured], line: &str) -> Result<()> {
    let Some((_, fields)) = line.split_once("inventory_timing: ") else {
        return Ok(());
    };
    let inner_fields = parse_trace_fields(fields);
    let Some(kind @ ("attempt" | "derived_empty" | "listed_batch" | "page_commit")) =
        inner_fields.kind
    else {
        return Ok(());
    };
    let service = inner_fields.service.context("missing trace service")?;
    let operation = inner_fields.operation.context("missing trace operation")?;
    let Some(i) = catalog.plan_index(service, operation) else {
        return Ok(());
    };
    let sample = metrics.get_mut(i).context("unknown trace index")?;
    match kind {
        "attempt" => observe_attempt(sample, &inner_fields)?,
        "page_commit" => observe_page_commit(sample, &inner_fields)?,
        _ => sample.derived = sample.derived.saturating_add(1),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn trace_metrics<'a>(
        catalog: &'a RuntimeCatalog<'_>,
        lines: &[&str],
    ) -> Result<TraceMetrics<'a>> {
        let mut file = tempfile::NamedTempFile::new()?;
        lines.iter().try_for_each(|line| writeln!(file, "{line}"))?;
        read_trace(catalog, file.path())
    }

    fn metric<'a>(
        trace: &'a TraceMetrics<'_>,
        service: &str,
        operation: &str,
    ) -> Result<&'a Measured> {
        let catalog = RuntimeCatalog::from_bytes(EMBEDDED)?;
        let index = catalog
            .plan_index(service, operation)
            .context("missing test plan")?;
        trace.operations.get(index).context("missing test metric")
    }

    #[test]
    fn empty_success_and_failed_pages_count_only_acknowledged_rows() -> Result<()> {
        let catalog = RuntimeCatalog::from_bytes(EMBEDDED)?;
        let trace = trace_metrics(
            &catalog,
            &[
                "inventory_timing: kind=\"attempt\" service=\"ec2\" operation=\"DescribeInstances\" start_us=100 elapsed_us=10 class=\"success\"",
                "inventory_timing: kind=\"page_commit\" service=\"ec2\" operation=\"DescribeInstances\" start_us=200 elapsed_us=5 rows=0 ok=true",
                "inventory_timing: kind=\"page_commit\" service=\"ec2\" operation=\"DescribeInstances\" start_us=300 elapsed_us=7 rows=8 ok=false",
                "inventory_timing: kind=\"page_commit\" service=\"ec2\" operation=\"DescribeInstances\" start_us=400 elapsed_us=6 rows=3 ok=true",
            ],
        )?;
        let measured = metric(&trace, "ec2", "DescribeInstances")?;
        assert_eq!(measured.committed_rows, 3);
        assert_eq!(measured.rows_by_12s, 3);
        assert_eq!(measured.first_row_commit_us, Some(406));
        assert_eq!(measured.last_row_commit_us, Some(406));
        assert_eq!(measured.last_page_commit_us, Some(406));
        Ok(())
    }

    #[test]
    fn service_summary_merges_multiple_operations_without_changing_operation_metrics() -> Result<()>
    {
        let catalog = RuntimeCatalog::from_bytes(EMBEDDED)?;
        let trace = trace_metrics(
            &catalog,
            &[
                "inventory_timing: kind=\"attempt\" service=\"ec2\" operation=\"DescribeInstances\" start_us=100 elapsed_us=10 class=\"success\"",
                "inventory_timing: kind=\"attempt\" service=\"ec2\" operation=\"DescribeVolumes\" start_us=300 elapsed_us=20 class=\"success\"",
            ],
        )?;
        let service = trace.services.get("ec2").context("missing ec2 summary")?;
        let ec2_operations = catalog
            .plans()
            .iter()
            .filter(|plan| plan.service_name() == "ec2")
            .count();
        assert_eq!(service.callable_operations, u64::try_from(ec2_operations)?);
        assert_eq!(service.metrics.attempts, 2);
        assert_eq!(service.metrics.last_response_us, Some(320));
        assert_eq!(
            metric(&trace, "ec2", "DescribeInstances")?.last_response_us,
            Some(110)
        );
        Ok(())
    }

    #[test]
    fn measured_unattempted_operations_have_zero_response_time() -> Result<()> {
        let catalog = RuntimeCatalog::from_bytes(EMBEDDED)?;
        let trace = trace_metrics(
            &catalog,
            &[
                "inventory_timing: kind=\"attempt\" service=\"ec2\" operation=\"DescribeInstances\" start_us=100 elapsed_us=10 class=\"success\"",
            ],
        )?;
        let plan = catalog
            .lookup("ec2", "DescribeVolumes")
            .context("missing plan")?;
        let index = ExecutionIndex::build(&catalog)?;
        let report = operation(
            &index,
            plan,
            Some(metric(&trace, "ec2", "DescribeVolumes")?),
        )?;
        assert_eq!(
            report
                .get("measured")
                .and_then(|value| value.get("last_response_us")),
            Some(&Value::from(0))
        );
        Ok(())
    }

    #[test]
    fn summaries_use_offsets_not_trace_line_order_and_include_unattempted_services() -> Result<()> {
        let catalog = RuntimeCatalog::from_bytes(EMBEDDED)?;
        let trace = trace_metrics(
            &catalog,
            &[
                "inventory_timing: kind=\"attempt\" service=\"ec2\" operation=\"DescribeInstances\" start_us=900 elapsed_us=20 class=\"success\"",
                "inventory_timing: kind=\"attempt\" service=\"ec2\" operation=\"DescribeInstances\" start_us=100 elapsed_us=10 class=\"throttled\"",
                "inventory_timing: kind=\"page_commit\" service=\"ec2\" operation=\"DescribeInstances\" start_us=12000000 elapsed_us=1 rows=4 ok=true",
            ],
        )?;
        let ec2 = trace.services.get("ec2").context("missing ec2 summary")?;
        assert_eq!(ec2.metrics.first_attempt_us, Some(100));
        assert_eq!(ec2.metrics.last_response_us, Some(920));
        assert_eq!(ec2.metrics.rows_by_12s, 0);
        assert!(trace.services.iter().any(|(name, summary)| *name != "ec2"
            && summary.callable_operations > 0
            && summary.metrics.attempts == 0
            && summary.metrics.last_response_us.is_none()));
        Ok(())
    }

    #[test]
    fn report_without_trace_marks_service_measurement_unavailable() -> Result<()> {
        let report = report(None)?;
        assert_eq!(report.get("services"), Some(&Value::Null));
        let operation = report
            .get("operations")
            .and_then(Value::as_array)
            .and_then(|items| items.first())
            .context("missing operation")?;
        assert_eq!(operation.get("measured"), Some(&Value::Null));
        Ok(())
    }
}
