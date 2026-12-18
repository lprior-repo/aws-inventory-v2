use super::{
    super::{
        Keys,
        coverage_status::{self, Evidence, Probe, ScopeObligations, Selection},
    },
    Coverage,
};
use crate::HarnessError;
use sqlx::{Connection, postgres::PgConnection};
use std::{collections::BTreeSet, path::Path};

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
        let operations: BTreeSet<_> = if selection.requested.is_empty() {
            self.scope_plans.keys().cloned().collect()
        } else {
            expected.keys().filter_map(|kind| self.callable.get(kind))
                .flatten().cloned().collect()
        };
        let contexts = scope_contexts(database, &sweep, &operations).await?;
        let obligations = self.scope_obligations(expected, selection, home_region, &contexts)?;
        let mut evidence = self.report_with_obligations(
            database, expected, obligations, selection, &sweep,
        ).await?;
        if selection.requested.is_empty() {
            self.publish_evidence(work, selection, &mut evidence)?;
            coverage_status::publish_strict(
                &work.join("coverage-status.report"), &self.callable, &evidence, selection,
            )
        } else {
            self.publish_evidence(work, selection, &mut evidence)
        }
    }

    pub(in crate::e2e::verify) async fn report_with_obligations(
        &self,
        database: &str,
        expected: &Keys,
        obligations: ScopeObligations,
        selection: Selection<'_>,
        sweep: &str,
    ) -> Result<Evidence, HarnessError> {
        let mut connection = PgConnection::connect(database).await?;
        let result = collect_with_sweep(&mut connection, expected, obligations, sweep).await;
        let closed = connection.close().await;
        let evidence = result?;
        closed?;
        Ok(evidence)
    }

    fn rejected(&self, matrix: &str, evidence: &mut Evidence) -> Result<(), HarnessError> {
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

pub(super) async fn scope_contexts(
    database: &str,
    sweep: &str,
    operations: &BTreeSet<String>,
) -> Result<BTreeSet<(String, String)>, HarnessError> {
    let mut connection = PgConnection::connect(database).await?;
    let result = scope_contexts_with_connection(&mut connection, sweep, operations).await;
    let closed = connection.close().await;
    let contexts = result?;
    closed?;
    Ok(contexts)
}

async fn scope_contexts_with_connection(
    connection: &mut PgConnection,
    sweep: &str,
    operations: &BTreeSet<String>,
) -> Result<BTreeSet<(String, String)>, HarnessError> {
    let rows: Vec<Vec<u8>> = sqlx::query_scalar(
        "SELECT scope_key FROM inventory.scope_outcomes WHERE sweep_id=$1 AND (service || ':' || operation)=ANY($2) UNION SELECT scope_key FROM inventory.work_queue WHERE sweep_id=$1 AND (service || ':' || operation)=ANY($2) LIMIT 100001",
    )
    .bind(sweep)
    .bind(operations.iter().collect::<Vec<_>>())
    .fetch_all(connection)
    .await?;
    check_limit(rows.len())?;
    rows.into_iter().try_fold(BTreeSet::new(), |mut contexts, key| {
        let scope = inventory_engine::inventory::decode_scope_key(&key)
            .map_err(|error| HarnessError::invalid(format!("persisted coverage scope context: {error}")))?;
        let operation = format!("{}:{}", scope.service().as_str(), scope.operation().as_str());
        if operations.contains(&operation) {
            contexts.insert((scope.account().as_str().to_owned(), scope.region().as_str().to_owned()));
        }
        Ok(contexts)
    })
}

pub(super) async fn collect(
    database: &str,
    expected: &Keys,
    obligations: ScopeObligations,
    sweep: &str,
) -> Result<Evidence, HarnessError> {
    let mut connection = PgConnection::connect(database).await?;
    let result = collect_with_sweep(&mut connection, expected, obligations, sweep).await;
    let closed = connection.close().await;
    let evidence = result?;
    closed?;
    Ok(evidence)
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
    rows.into_iter().try_fold(
        Evidence::default(),
        |mut evidence, (key, outcome, detail)| {
            let scope = inventory_engine::inventory::decode_scope_key(&key)
                .map_err(|error| HarnessError::invalid(format!("persisted coverage scope: {error}")))?;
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
    ).map(|mut evidence| {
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
    let kinds: Vec<_> = expected.keys().map(String::as_str).collect();
    let rows: Vec<(String, String, String, String, Vec<u8>)> = sqlx::query_as(
        "SELECT kind,account,region,id,scope_key FROM inventory.resource_scopes WHERE observed_sweep=$1 AND kind=ANY($2) LIMIT 100001",
    )
    .bind(sweep).fetch_all(connection).await?;
    check_limit(rows.len())?;
    rows.into_iter()
        .try_for_each(|(kind, account, region, id, key)| {
            let scope = inventory_engine::inventory::decode_scope_key(&key)
                .map_err(|error| HarnessError::invalid(format!("observed coverage scope: {error}")))?;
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
    let observed_operation = format!("{}:{}", scope.service().as_str(), scope.operation().as_str());
    let planned = evidence.obligations().get(&observed_operation)
        .is_some_and(|scopes| scopes.contains(scope));
    if planned && expected.get(&kind).is_some_and(|ids| ids.contains(&identity)) {
        evidence.observe(kind, observed_operation);
    }
    Ok(())
}

fn operation(key: &[u8]) -> Result<String, HarnessError> {
    let scope = inventory_engine::inventory::decode_scope_key(key)
        .map_err(|error| HarnessError::invalid(format!("persisted coverage scope: {error}")))?;
    Ok(format!(
        "{}:{}",
        scope.service().as_str(),
        scope.operation().as_str()
    ))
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
