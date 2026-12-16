use super::{EMBEDDED, RuntimeCatalog};
use anyhow::{Context, Result, ensure};
use inventory_core::catalog::runtime::{CallablePlan, ExecutionIndex, ExecutionStage, PlanPurpose};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    fs::File,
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
    last_response_us: u64,
    commit_us_sum: u64,
}

pub(crate) fn report(trace: Option<&Path>) -> Result<Value> {
    let catalog = RuntimeCatalog::from_bytes(EMBEDDED)?;
    let mut index = ExecutionIndex::build(&catalog)?;
    index.prefer_listed_identities(&[])?;
    let measured = trace.map(|path| read_trace(&catalog, path)).transpose()?;
    let operations = catalog
        .plans()
        .iter()
        .enumerate()
        .map(|(i, plan)| operation(&index, plan, measured.as_ref().and_then(|v| v.get(i))))
        .collect::<Result<Vec<_>>>()?;
    Ok(json!({
        "callable_operations": operations.len(), "scales": SCALE,
        "model": "Per account, applicable region and branch. N distinct eligible child bindings (first page each), or N root items at full page size. Unknown size is null. Excludes retries, extra child pages and conditional savings. Trace counts cover all regions.",
        "direct_requests": "Direct enumeration, before listed-identity optimizations (sweep --details).",
        "listed_requests": "Best case for a fresh, unfiltered standalone sweep with complete list evidence. Fallback requests are not included.",
        "cost": "Scheduling weight, not a request count or duration. Uses the operation's scope and modeled pagination plus branch dependencies and quota policy.",
        "operations": operations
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
        ("eventbridge", "DescribeRule" | "DescribeEventBus") => "listed_batch",
        _ if skipped => "listed_identity",
        _ => "direct",
    };
    let page = plan.pagination();
    let requested = page.page_size.as_ref().map(|size| size.max);
    let limit = requested.or(page.max_page_size).filter(|n| *n > 0);
    let branches = index.stages_for_plan(id).iter().map(|stage| {
        let children = index.dependents(stage.id()).len();
        let size = requested.or_else(|| fixed_limit(plan, stage)).or(limit);
        let requests = SCALE.map(|n| estimate(plan, stage, size, n));
        let downstream = index.downstream_count(stage.id());
        let policy = stage.branch().and_then(|b| b.row_policy.as_ref()).unwrap_or_else(|| plan.row_policy());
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
        "stages":branches,"measured":measured}),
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

fn read_trace(catalog: &RuntimeCatalog<'_>, path: &Path) -> Result<Vec<Measured>> {
    let mut metrics = vec![Measured::default(); catalog.plans().len()];
    let mut input = BufReader::new(File::open(path)?);
    let mut line = String::new();
    let mut remaining = input.get_ref().metadata()?.len();
    while remaining != 0 {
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
    Ok(metrics)
}

fn observe(catalog: &RuntimeCatalog<'_>, metrics: &mut [Measured], line: &str) -> Result<()> {
    let Some((_, fields)) = line.split_once("inventory_timing: ") else {
        return Ok(());
    };
    let field = |name: &str| {
        fields
            .split_ascii_whitespace()
            .find_map(|part| part.strip_prefix(name))
            .map(|v| v.trim_matches('"'))
    };
    let Some(kind @ ("attempt" | "derived_empty" | "listed_batch" | "page_commit")) =
        field("kind=")
    else {
        return Ok(());
    };
    let service = field("service=").context("missing trace service")?;
    let operation = field("operation=").context("missing trace operation")?;
    let Some(i) = catalog.plan_index(service, operation) else {
        return Ok(());
    };
    let sample = metrics.get_mut(i).context("unknown trace index")?;
    let number =
        |name| -> Result<u64> { Ok(field(name).context("missing timing field")?.parse()?) };
    match kind {
        "attempt" => {
            sample.attempts = sample.attempts.saturating_add(1);
            sample.throttles = sample
                .throttles
                .saturating_add(u64::from(field("class=") == Some("throttled")));
            let elapsed = number("elapsed_us=")?;
            sample.attempt_us_sum = sample.attempt_us_sum.saturating_add(elapsed);
            let end = number("start_us=")?
                .checked_add(elapsed)
                .context("invalid attempt timing")?;
            sample.last_response_us = sample.last_response_us.max(end);
        }
        "page_commit" if field("ok=") == Some("true") => {
            sample.commit_us_sum = sample.commit_us_sum.saturating_add(number("elapsed_us=")?);
            sample.committed_rows = sample.committed_rows.saturating_add(number("rows=")?);
        }
        "page_commit" => {}
        _ => sample.derived = sample.derived.saturating_add(1),
    }
    Ok(())
}
