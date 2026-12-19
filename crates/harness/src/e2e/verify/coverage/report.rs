use super::{
    super::{
        Keys,
        coverage_status::{self, Evidence, Probe, ScopeObligations, Selection},
    },
    Coverage,
};
use crate::HarnessError;
use sqlx::{Connection, postgres::PgConnection};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

impl Coverage {
    pub(in crate::e2e::verify) async fn report(
        &self,
        database: &str,
        work: &Path,
        expected: &Keys,
        selection: Selection<'_>,
        home_region: &str,
    ) -> Result<(), HarnessError> {
        let sweep = super::super::latest_sweep_id(database).await?;
        let contexts = scope_contexts(database, &sweep).await?;
        let enabled_regions: BTreeSet<_> = contexts
            .iter()
            .map(|(_, region)| region.clone())
            .filter(|region| region != "global")
            .collect();
        let obligations = self.scope_obligations(
            expected,
            selection,
            home_region,
            &contexts,
            &enabled_regions,
        )?;
        let mut evidence = self
            .report_with_obligations(database, expected, obligations, selection, &sweep)
            .await?;
        if selection.requested.is_empty() {
            self.publish_evidence(work, selection, &mut evidence)
                .await?;
            coverage_status::publish_strict(
                &work.join("coverage-status.report"),
                &self.callable,
                &evidence,
                selection,
            )
        } else {
            self.publish_evidence(work, selection, &mut evidence).await
        }
    }

    pub(in crate::e2e::verify) async fn report_with_obligations(
        &self,
        database: &str,
        expected: &Keys,
        obligations: ScopeObligations,
        _selection: Selection<'_>,
        sweep: &str,
    ) -> Result<Evidence, HarnessError> {
        let mut connection = PgConnection::connect(database).await?;
        let result = collect_with_sweep(&mut connection, expected, obligations, sweep).await;
        let closed = connection.close().await;
        let evidence = result?;
        closed?;
        Ok(evidence)
    }

    pub(super) fn rejected(
        &self,
        matrix: &str,
        evidence: &mut Evidence,
    ) -> Result<(), HarnessError> {
        matrix
            .lines()
            .filter_map(|line| line.split_once("\trejected\t"))
            .try_for_each(|(step, rest)| {
                let kind = self.steps.get(step).ok_or_else(|| {
                    HarnessError::invalid("rejected seed matrix step is not in recipes")
                })?;
                let (code, _) = rest.split_once('\t').ok_or_else(|| {
                    HarnessError::invalid("rejected seed matrix row is malformed")
                })?;
                if !kind.is_empty() {
                    evidence.reject(kind, error_code(code).map_or("unknown", |code| code));
                }
                Ok(())
            })
    }
}

pub(super) async fn validate_child_scope_expectations(
    database: &str,
    sweep: &str,
    reported_census: (u64, [u8; 32], [u8; 32]),
) -> Result<(), HarnessError> {
    let mut connection = PgConnection::connect(database).await?;
    let result =
        child_scope_expectations_with_connection(&mut connection, sweep, reported_census).await;
    let closed = connection.close().await;
    result?;
    closed?;
    Ok(())
}

pub(super) async fn scope_contexts(
    database: &str,
    sweep: &str,
) -> Result<BTreeSet<(String, String)>, HarnessError> {
    let mut connection = PgConnection::connect(database).await?;
    let result = scope_contexts_with_connection(&mut connection, sweep).await;
    let closed = connection.close().await;
    let contexts = result?;
    closed?;
    Ok(contexts)
}

async fn child_scope_expectations_with_connection(
    connection: &mut PgConnection,
    sweep: &str,
    reported_census: (u64, [u8; 32], [u8; 32]),
) -> Result<BTreeSet<inventory_core::inventory::ScopeKey>, HarnessError> {
    let completed_parents = completed_expectation_parents(connection, sweep).await?;
    let expected = expected_child_scopes(connection, sweep, &completed_parents).await?;
    let actual = persisted_child_scopes(connection, sweep).await?;
    compare_child_scope_sets(&expected, &actual)?;
    let outcomes = child_scope_outcomes(connection, sweep).await?;
    let pending = pending_child_scopes(connection, sweep).await?;
    validate_child_scope_terminality(&expected, &outcomes, &pending)?;
    let census = child_scope_census_with_connection(connection, sweep).await?;
    if census != reported_census {
        return Err(HarnessError::invalid(
            "independent durable child scope census differs from reported work census",
        ));
    }
    Ok(expected)
}

async fn completed_expectation_parents(
    connection: &mut PgConnection,
    sweep: &str,
) -> Result<BTreeSet<Vec<u8>>, HarnessError> {
    let runs: Vec<(Vec<u8>, bool)> = sqlx::query_as(
        "SELECT parent_scope,complete FROM inventory.child_scope_expectation_runs WHERE sweep_id=$1 LIMIT 100001",
    )
    .bind(sweep).fetch_all(&mut *connection).await?;
    check_limit(runs.len())?;
    runs.into_iter()
        .try_fold(BTreeSet::new(), |mut parents, (key, complete)| {
            let parent = inventory_engine::inventory::decode_scope_key(&key).map_err(|error| {
                HarnessError::invalid(format!("persisted child expectation parent: {error}"))
            })?;
            if parent.parent().is_some() {
                return Err(HarnessError::invalid(
                    "persisted child expectation parent is itself a child scope",
                ));
            }
            if !complete {
                return Err(HarnessError::invalid(
                    "persisted child scope expectation run is incomplete",
                ));
            }
            parents.insert(key);
            Ok(parents)
        })
}

async fn expected_child_scopes(
    connection: &mut PgConnection,
    sweep: &str,
    completed_parents: &BTreeSet<Vec<u8>>,
) -> Result<BTreeSet<inventory_core::inventory::ScopeKey>, HarnessError> {
    let rows: Vec<(Vec<u8>, Vec<u8>)> = sqlx::query_as(
        "SELECT parent_scope,child_scope FROM inventory.child_scope_expectations WHERE sweep_id=$1 LIMIT 100001",
    )
    .bind(sweep).fetch_all(&mut *connection).await?;
    check_limit(rows.len())?;
    rows.into_iter()
        .try_fold(BTreeSet::new(), |mut scopes, (parent, child)| {
            if !completed_parents.contains(&parent) {
                return Err(HarnessError::invalid(
                    "child scope expectation has no completed parent run",
                ));
            }
            let scope = inventory_engine::inventory::decode_scope_key(&child).map_err(|error| {
                HarnessError::invalid(format!("persisted expected child scope: {error}"))
            })?;
            let Some(resource_parent) = scope.parent() else {
                return Err(HarnessError::invalid(
                    "expected child scope has no parent identity",
                ));
            };
            if resource_parent.account != *scope.account()
                || resource_parent.region != *scope.region()
            {
                return Err(HarnessError::invalid(
                    "expected child scope parent identity differs from its account or region",
                ));
            }
            scopes.insert(scope);
            Ok(scopes)
        })
}

async fn persisted_child_scopes(
    connection: &mut PgConnection,
    sweep: &str,
) -> Result<BTreeSet<inventory_core::inventory::ScopeKey>, HarnessError> {
    let rows: Vec<Vec<u8>> = sqlx::query_scalar(
        "SELECT scope_key FROM inventory.scope_outcomes WHERE sweep_id=$1 UNION SELECT scope_key FROM inventory.work_queue WHERE sweep_id=$1 LIMIT 100001",
    )
    .bind(sweep).fetch_all(&mut *connection).await?;
    check_limit(rows.len())?;
    rows.into_iter()
        .try_fold(BTreeSet::new(), |mut scopes, key| {
            let scope = inventory_engine::inventory::decode_scope_key(&key).map_err(|error| {
                HarnessError::invalid(format!("persisted child scope: {error}"))
            })?;
            if scope.parent().is_some() {
                scopes.insert(scope);
            }
            Ok(scopes)
        })
}

async fn child_scope_outcomes(
    connection: &mut PgConnection,
    sweep: &str,
) -> Result<BTreeMap<inventory_core::inventory::ScopeKey, String>, HarnessError> {
    let rows: Vec<(Vec<u8>, String)> = sqlx::query_as(
        "SELECT scope_key,outcome FROM inventory.scope_outcomes WHERE sweep_id=$1 LIMIT 100001",
    )
    .bind(sweep)
    .fetch_all(&mut *connection)
    .await?;
    check_limit(rows.len())?;
    rows.into_iter()
        .try_fold(BTreeMap::new(), |mut outcomes, (key, outcome)| {
            let scope = inventory_engine::inventory::decode_scope_key(&key).map_err(|error| {
                HarnessError::invalid(format!("persisted child outcome scope: {error}"))
            })?;
            if scope.parent().is_some() {
                outcomes.insert(scope, outcome);
            }
            Ok(outcomes)
        })
}

async fn pending_child_scopes(
    connection: &mut PgConnection,
    sweep: &str,
) -> Result<BTreeSet<inventory_core::inventory::ScopeKey>, HarnessError> {
    let rows: Vec<Vec<u8>> = sqlx::query_scalar(
        "SELECT scope_key FROM inventory.work_queue WHERE sweep_id=$1 AND state IN (0,1) LIMIT 100001",
    )
    .bind(sweep).fetch_all(&mut *connection).await?;
    check_limit(rows.len())?;
    rows.into_iter()
        .try_fold(BTreeSet::new(), |mut scopes, key| {
            let scope = inventory_engine::inventory::decode_scope_key(&key)
                .map_err(|error| HarnessError::invalid(format!("pending child scope: {error}")))?;
            if scope.parent().is_some() {
                scopes.insert(scope);
            }
            Ok(scopes)
        })
}

pub(super) fn validate_child_scope_terminality(
    expected: &BTreeSet<inventory_core::inventory::ScopeKey>,
    outcomes: &BTreeMap<inventory_core::inventory::ScopeKey, String>,
    pending: &BTreeSet<inventory_core::inventory::ScopeKey>,
) -> Result<(), HarnessError> {
    if !pending.is_empty() {
        return Err(HarnessError::invalid("child scope remains pending"));
    }
    let outcome_scopes: BTreeSet<_> = outcomes.keys().cloned().collect();
    if expected != &outcome_scopes
        || expected.iter().any(|scope| {
            outcomes
                .get(scope)
                .is_none_or(|outcome| outcome != "complete")
        })
    {
        return Err(HarnessError::invalid(
            "expected child scope lacks a complete terminal outcome",
        ));
    }
    Ok(())
}

pub(super) fn compare_child_scope_sets(
    expected: &BTreeSet<inventory_core::inventory::ScopeKey>,
    actual: &BTreeSet<inventory_core::inventory::ScopeKey>,
) -> Result<(), HarnessError> {
    if expected == actual {
        return Ok(());
    }
    Err(HarnessError::invalid(
        "durable child scopes differ from independently recorded expected child scopes",
    ))
}

async fn child_scope_census_with_connection(
    connection: &mut PgConnection,
    sweep: &str,
) -> Result<(u64, [u8; 32], [u8; 32]), HarnessError> {
    use sha2::{Digest, Sha256};
    let rows: Vec<Vec<u8>> = sqlx::query_scalar(
        "SELECT scope_key FROM inventory.scope_outcomes WHERE sweep_id=$1 UNION SELECT scope_key FROM inventory.work_queue WHERE sweep_id=$1 LIMIT 100001",
    )
    .bind(sweep)
    .fetch_all(&mut *connection)
    .await?;
    check_limit(rows.len())?;
    let mut count = 0u64;
    let mut xor = [0u8; 32];
    let mut sum = [0u8; 32];
    for key in rows {
        let scope = inventory_engine::inventory::decode_scope_key(&key)
            .map_err(|error| HarnessError::invalid(format!("persisted child scope: {error}")))?;
        if scope.parent().is_none() {
            continue;
        }
        let mut hash = Sha256::new();
        hash.update(b"aws-inventory-child-scope/v1\0");
        for value in [
            scope.account().as_str(),
            scope.region().as_str(),
            scope.service().as_str(),
            scope.operation().as_str(),
        ] {
            let length = u64::try_from(value.len())
                .map_err(|_| HarnessError::invalid("child scope field exceeds bound"))?;
            hash.update(length.to_be_bytes());
            hash.update(value.as_bytes());
        }
        if let Some(parent) = scope.parent() {
            hash.update([1]);
            for value in [
                parent.account.as_str(),
                parent.region.as_str(),
                parent.kind.as_str(),
                parent.id.as_str(),
            ] {
                let length = u64::try_from(value.len())
                    .map_err(|_| HarnessError::invalid("child scope field exceeds bound"))?;
                hash.update(length.to_be_bytes());
                hash.update(value.as_bytes());
            }
        } else {
            hash.update([0]);
        }
        let branch = scope.branch().unwrap_or_default();
        hash.update(
            u64::try_from(branch.len())
                .map_err(|_| HarnessError::invalid("child scope branch exceeds bound"))?
                .to_be_bytes(),
        );
        hash.update(branch.as_bytes());
        if let Some(context) = scope.context() {
            hash.update([1]);
            hash.update(context.as_bytes());
        } else {
            hash.update([0]);
        }
        for (index, byte) in hash.finalize().into_iter().enumerate() {
            if let Some(value) = xor.get_mut(index) {
                *value ^= byte;
            }
            if let Some(value) = sum.get_mut(index) {
                *value = value.wrapping_add(byte);
            }
        }
        count = count
            .checked_add(1)
            .ok_or_else(|| HarnessError::invalid("child scope census count overflow"))?;
    }
    Ok((count, xor, sum))
}

async fn scope_contexts_with_connection(
    connection: &mut PgConnection,
    sweep: &str,
) -> Result<BTreeSet<(String, String)>, HarnessError> {
    let rows: Vec<Vec<u8>> = sqlx::query_scalar(
        "SELECT scope_key FROM inventory.scope_outcomes WHERE sweep_id=$1 UNION SELECT scope_key FROM inventory.work_queue WHERE sweep_id=$1 LIMIT 100001",
    )
    .bind(sweep)
    .fetch_all(connection)
    .await?;
    check_limit(rows.len())?;
    rows.into_iter()
        .try_fold(BTreeSet::new(), |mut contexts, key| {
            let scope = inventory_engine::inventory::decode_scope_key(&key).map_err(|error| {
                HarnessError::invalid(format!("persisted coverage scope context: {error}"))
            })?;
            contexts.insert((
                scope.account().as_str().to_owned(),
                scope.region().as_str().to_owned(),
            ));
            Ok(contexts)
        })
}

pub(super) async fn collect_with_sweep(
    connection: &mut PgConnection,
    expected: &Keys,
    obligations: ScopeObligations,
    sweep: &str,
) -> Result<Evidence, HarnessError> {
    let mut evidence = probes_for_sweep(connection, sweep, obligations).await?;
    pending(connection, sweep, &mut evidence).await?;
    if !expected.is_empty() {
        observations(connection, sweep, expected, &mut evidence).await?;
    }
    Ok(evidence)
}

async fn probes_for_sweep(
    connection: &mut PgConnection,
    sweep: &str,
    obligations: ScopeObligations,
) -> Result<Evidence, HarnessError> {
    let rows: Vec<(Vec<u8>, String, Option<String>)> = sqlx::query_as(
        "SELECT scope_key,outcome,detail FROM inventory.scope_outcomes WHERE sweep_id=$1 LIMIT 100001",
    )
    .bind(sweep).fetch_all(connection).await?;
    check_limit(rows.len())?;
    rows.into_iter()
        .try_fold(
            Evidence::default(),
            |mut evidence, (key, outcome, detail)| {
                let scope =
                    inventory_engine::inventory::decode_scope_key(&key).map_err(|error| {
                        HarnessError::invalid(format!("persisted coverage scope: {error}"))
                    })?;
                let probe = match outcome.as_str() {
                    "complete" => Probe::Complete,
                    "partial" => Probe::Partial,
                    "inaccessible" => Probe::Inaccessible,
                    "unsupported" => Probe::Unsupported,
                    "failed" => Probe::Failed(failed_code(detail.as_deref())),
                    "unobserved" => Probe::Unobserved,
                    _ => return Err(HarnessError::invalid("invalid coverage scope outcome")),
                };
                evidence.scope_probe(scope, probe);
                Ok(evidence)
            },
        )
        .map(|mut evidence| {
            evidence.set_obligations(obligations);
            evidence
        })
}

async fn pending(
    connection: &mut PgConnection,
    sweep: &str,
    evidence: &mut Evidence,
) -> Result<(), HarnessError> {
    let rows: Vec<Vec<u8>> = sqlx::query_scalar(
        "SELECT scope_key FROM inventory.work_queue WHERE sweep_id=$1 AND state IN (0,1) LIMIT 100001",
    ).bind(sweep).fetch_all(connection).await?;
    check_limit(rows.len())?;
    rows.into_iter().try_for_each(|key| {
        let scope = inventory_engine::inventory::decode_scope_key(&key)
            .map_err(|error| HarnessError::invalid(format!("pending coverage scope: {error}")))?;
        evidence.pending(scope);
        Ok(())
    })
}

async fn observations(
    connection: &mut PgConnection,
    sweep: &str,
    expected: &Keys,
    evidence: &mut Evidence,
) -> Result<(), HarnessError> {
    let kinds = expected.keys().cloned().collect::<Vec<_>>();
    let rows: Vec<(String, String, String, String, Vec<u8>)> = sqlx::query_as(
        "SELECT kind,account,region,id,scope_key FROM inventory.resource_scopes WHERE observed_sweep=$1 AND kind=ANY($2) LIMIT 100001",
    )
    .bind(sweep).bind(&kinds).fetch_all(connection).await?;
    check_limit(rows.len())?;
    rows.into_iter()
        .try_for_each(|(kind, account, region, id, key)| {
            let scope = inventory_engine::inventory::decode_scope_key(&key).map_err(|error| {
                HarnessError::invalid(format!("observed coverage scope: {error}"))
            })?;
            observe_identity(expected, evidence, kind, account, region, id, &scope)
        })
}

fn observe_identity(
    expected: &Keys,
    evidence: &mut Evidence,
    kind: String,
    account: String,
    region: String,
    id: String,
    scope: &inventory_core::inventory::ScopeKey,
) -> Result<(), HarnessError> {
    let identity = (account, region, id);
    let observed_operation = format!(
        "{}:{}",
        scope.service().as_str(),
        scope.operation().as_str()
    );
    let planned = evidence
        .obligations()
        .get(&observed_operation)
        .is_some_and(|scopes| scopes.contains(scope));
    if planned
        && expected
            .get(&kind)
            .is_some_and(|ids| ids.contains(&identity))
    {
        evidence.observe(kind, observed_operation);
    }
    Ok(())
}

fn check_limit(rows: usize) -> Result<(), HarnessError> {
    if rows > 100_000 {
        return Err(HarnessError::invalid(
            "coverage evidence exceeds 100000 rows",
        ));
    }
    Ok(())
}

fn failed_code(detail: Option<&str>) -> &str {
    let Some(detail) = detail else {
        return "unknown";
    };
    if let Some(failure) = detail.strip_prefix("scope-failure:v1:") {
        return scope_failure_code(failure);
    }
    if let Some((_, failure)) = detail.split_once("AWS service failure: ") {
        let code = failure
            .split_once(" (")
            .and_then(|(_, tail)| tail.strip_suffix(')'))
            .map_or(failure, |code| code);
        return error_code(code).map_or("unknown", |code| code);
    }
    detail
        .split_once(':')
        .and_then(|(category, _)| error_code(category))
        .map_or("unknown", |code| code)
}

fn scope_failure_code(failure: &str) -> &str {
    let (reason, code) = failure
        .split_once(':')
        .map_or((failure, None), |(reason, code)| (reason, Some(code)));
    match (reason, code) {
        ("disabled", Some(code))
            if matches!(
                code,
                "OptInRequired"
                    | "OptInRequiredException"
                    | "AWSServiceNotEnabledException"
                    | "ServiceNotEnabledException"
                    | "SubscriptionRequiredException"
            ) =>
        {
            code
        }
        ("denied", Some(code))
            if matches!(
                code,
                "AccessDenied"
                    | "AccessDeniedException"
                    | "Unauthorized"
                    | "UnauthorizedException"
                    | "UnauthorizedOperation"
                    | "UnrecognizedClient"
                    | "UnrecognizedClientException"
                    | "InvalidClientTokenId"
            ) =>
        {
            code
        }
        ("input_shape", Some(code))
            if matches!(
                code,
                "ValidationException"
                    | "InvalidParameter"
                    | "InvalidParameterException"
                    | "InvalidParameterValue"
                    | "MalformedQueryString"
            ) =>
        {
            code
        }
        (reason, None)
            if matches!(
                reason,
                "prerequisite"
                    | "denied"
                    | "absent"
                    | "throttled"
                    | "timeout"
                    | "transport"
                    | "dns"
                    | "decode"
                    | "unknown"
            ) =>
        {
            reason
        }
        _ => "unknown",
    }
}

fn error_code(code: &str) -> Option<&str> {
    (!code.is_empty()
        && code.len() <= 128
        && code
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'#')))
    .then_some(code)
}

#[cfg(test)]
#[path = "report/scope_tests.rs"]
mod scope_tests;
#[cfg(test)]
mod tests;
