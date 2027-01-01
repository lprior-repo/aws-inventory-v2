mod coverage;
#[path = "../coverage_status.rs"]
mod coverage_status;
mod failures;
mod snapshot;
use crate::{HarnessError, postgres::TestDatabase};
pub use coverage::{Coverage, SweepCoverageInput};
pub(super) use coverage_status::Selection;
pub use failures::failed_operations;
pub use snapshot::capture_baseline;
use sqlx::Connection;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::Path,
};

type Keys = BTreeMap<String, BTreeSet<(String, String, String)>>;
type Counts = BTreeMap<String, usize>;
type StoredEdgeRow = (
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct EdgeEndpoint {
    account: String,
    region: String,
    kind: String,
    id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct SeedEdge {
    from: EdgeEndpoint,
    relation: String,
    to: EdgeEndpoint,
}

type SeedEdges = BTreeSet<SeedEdge>;

pub struct Baseline(Keys);

#[derive(Clone, Copy)]
pub struct PristineDatabase<'a>(&'a str);

const PRISTINE_DATABASE: &str = "SELECT current_database()=$1 AND NOT EXISTS (SELECT 1 FROM pg_namespace WHERE nspname NOT IN ('public','information_schema') AND left(nspname,3)<>'pg_') AND NOT EXISTS (SELECT 1 FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname NOT IN ('information_schema') AND left(n.nspname,3)<>'pg_') AND NOT EXISTS (SELECT 1 FROM pg_proc p JOIN pg_namespace n ON n.oid=p.pronamespace WHERE n.nspname='public') AND NOT EXISTS (SELECT 1 FROM pg_type t JOIN pg_namespace n ON n.oid=t.typnamespace WHERE n.nspname='public' AND t.typrelid=0)";

pub async fn pristine_database(
    database: &TestDatabase,
) -> Result<PristineDatabase<'_>, HarnessError> {
    let mut connection = sqlx::postgres::PgConnection::connect(database.url()).await?;
    let result = sqlx::query_scalar(PRISTINE_DATABASE)
        .bind(database.name())
        .fetch_one(&mut connection)
        .await;
    let closed = connection.close().await;
    let pristine: bool = result?;
    closed?;
    if !pristine {
        return Err(HarnessError::invalid(
            "cold sweep requires a pristine owned database",
        ));
    }
    Ok(PristineDatabase(database.name()))
}

pub fn read_text(path: &Path) -> Result<String, HarnessError> {
    let mut text = String::new();
    std::fs::File::open(path)?
        .take(16_777_217)
        .read_to_string(&mut text)?;
    if text.len() > 16_777_216 {
        return Err(HarnessError::invalid("e2e text exceeds 16 MiB"));
    }
    Ok(text)
}

pub fn zero(summary: &str, metric: &str) -> Result<(), HarnessError> {
    let value = metric_value(summary, metric)?;
    if value != 0 {
        return Err(HarnessError::invalid(format!(
            "collector {metric}={value}; expected 0"
        )));
    }
    Ok(())
}

pub(super) fn metric_value(summary: &str, metric: &str) -> Result<u64, HarnessError> {
    let line = summary
        .lines()
        .rev()
        .find(|line| line.starts_with("resource_writes_scope=invocation "))
        .ok_or_else(|| HarnessError::invalid("collector summary missing"))?;
    let mut values = line.split_whitespace().filter_map(|field| {
        field
            .split_once('=')
            .filter(|(key, _)| *key == metric)
            .map(|(_, value)| value)
    });
    let value = values
        .next()
        .ok_or_else(|| HarnessError::invalid(format!("collector summary lacks {metric}")))?;
    if values.next().is_some() {
        return Err(HarnessError::invalid(format!(
            "collector summary repeats {metric}"
        )));
    }
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(HarnessError::invalid(format!(
            "collector summary has invalid {metric}"
        )));
    }
    value
        .parse()
        .map_err(|_| HarnessError::invalid(format!("collector summary has invalid {metric}")))
}

#[must_use]
pub fn outcome(summary: &str) -> String {
    [
        "resource_writes",
        "rows",
        "complete",
        "partial",
        "unsupported",
        "failed",
        "work_remaining",
        "graph_pending",
        "inaccessible",
        "unobserved",
    ]
    .iter()
    .filter_map(|metric| {
        metric_value(summary, metric)
            .ok()
            .map(|value| format!("{metric}={value}"))
    })
    .collect::<Vec<_>>()
    .join(" ")
}

pub async fn counts(
    database: &str,
    oracle: &Path,
    baseline: &Baseline,
    coverage: &Coverage,
) -> Result<(), HarnessError> {
    let expected = verified_keys(oracle_keys(&read_text(oracle)?)?, coverage)?;
    verify_keys(database, baseline, &expected).await
}

pub async fn latest_sweep_id(database: &str) -> Result<String, HarnessError> {
    let mut connection = sqlx::postgres::PgConnection::connect(database).await?;
    let result = sqlx::query_as::<_, (String, bool)>(
        "SELECT sweep_id, completed=1 AND ended_at<>0 FROM inventory.sweeps ORDER BY started_at DESC,sweep_id DESC LIMIT 1",
    )
    .fetch_optional(&mut connection)
    .await;
    let closed = connection.close().await;
    let latest = result?;
    closed?;
    match latest {
        Some((sweep, true)) => Ok(sweep),
        Some((_, false)) => Err(HarnessError::invalid(
            "latest collector sweep is incomplete",
        )),
        None => Err(HarnessError::invalid("collector did not record a sweep")),
    }
}

pub async fn observed_sweep(
    database: &str,
    oracle: &Path,
    coverage: &Coverage,
    sweep: &str,
) -> Result<(), HarnessError> {
    observe_sweep(database, oracle, coverage, sweep, false).await
}

pub async fn observed_sweep_parts(
    database: &str,
    oracle: &Path,
    coverage: &Coverage,
    sweep: &str,
) -> Result<EdgeEvidence, HarnessError> {
    observe_sweep_parts(database, oracle, coverage, sweep, false).await
}

#[derive(Debug)]
pub enum EdgeEvidence {
    Verified,
    Unavailable(String),
}

pub async fn observed_first_sweep(
    database: &TestDatabase,
    oracle: &Path,
    coverage: &Coverage,
    sweep: &str,
    pristine: PristineDatabase<'_>,
) -> Result<(), HarnessError> {
    if pristine.0 != database.name() {
        return Err(HarnessError::invalid(
            "cold sweep proof belongs to a different database",
        ));
    }
    require_single_completed_sweep(database.url(), sweep).await?;
    observe_sweep(database.url(), oracle, coverage, sweep, true).await
}

async fn require_single_completed_sweep(
    database: &str,
    expected: &str,
) -> Result<(), HarnessError> {
    let mut connection = sqlx::postgres::PgConnection::connect(database).await?;
    let result =
        sqlx::query_as("SELECT sweep_id,completed=1 AND ended_at<>0 FROM inventory.sweeps LIMIT 2")
            .fetch_all(&mut connection)
            .await;
    let closed = connection.close().await;
    let rows: Vec<(String, bool)> = result?;
    closed?;
    if rows.len() != 1
        || rows
            .first()
            .is_none_or(|(sweep, complete)| sweep.as_str() != expected || !*complete)
    {
        return Err(HarnessError::invalid(
            "cold sweep requires exactly one matching completed sweep in its pristine database",
        ));
    }
    Ok(())
}

async fn observe_sweep(
    database: &str,
    oracle: &Path,
    coverage: &Coverage,
    sweep: &str,
    first_sweep: bool,
) -> Result<(), HarnessError> {
    let edges = observe_sweep_parts(database, oracle, coverage, sweep, first_sweep).await?;
    match edges {
        EdgeEvidence::Verified => Ok(()),
        EdgeEvidence::Unavailable(message) => Err(HarnessError::invalid(message)),
    }
}

async fn observe_sweep_parts(
    database: &str,
    oracle: &Path,
    coverage: &Coverage,
    sweep: &str,
    first_sweep: bool,
) -> Result<EdgeEvidence, HarnessError> {
    let resolved_oracle = read_text(oracle)?;
    let resources = oracle_keys(&resolved_oracle)?;
    let edges = oracle_edges(&resolved_oracle, &resources)?;
    let expected = verified_keys(resources, coverage)?;
    let mut connection = sqlx::postgres::PgConnection::connect(database).await?;
    let outcome = async {
        let mut kinds = expected.required.keys().cloned().collect::<BTreeSet<_>>();
        edges.iter().for_each(|edge| {
            kinds.insert(edge.from.kind.clone());
            kinds.insert(edge.to.kind.clone());
        });
        let kinds_iter = kinds.iter().map(String::as_str).collect::<Vec<_>>();
        let rows: Vec<(String, String, String, String)> = sqlx::query_as(
            "SELECT kind,account,region,id FROM inventory.resource_scopes WHERE observed_sweep=$1 AND kind=ANY($2) LIMIT 100001",
        )
        .bind(sweep)
        .bind(kinds_iter)
        .fetch_all(&mut connection)
        .await?;
        if rows.len() > 100_000 {
            return Err(HarnessError::invalid("observed sweep evidence exceeds 100000 rows"));
        }
        let observed = rows.into_iter().fold(Keys::new(), |mut observed, (kind, account, region, id)| {
            observed.entry(kind).or_default().insert((account, region, id));
            observed
        });
        let missing = missing_observed_keys(&expected.required, &observed)?;
        if missing != 0 {
            return Err(HarnessError::invalid(format!("sweep did not observe {missing} seeded callable identities")));
        }
        if !first_sweep {
            let required_observed = expected
                .required
                .keys()
                .filter_map(|kind| observed.get(kind).map(|keys| (kind.clone(), keys.clone())))
                .collect();
            compare_exact_keys(&expected.required, &required_observed)?;
        }
        verify_observed_edges(&mut connection, &edges, &observed, first_sweep).await
    }
    .await;
    let closed = connection.close().await;
    let edge_result = outcome?;
    closed?;
    Ok(edge_result)
}

async fn verify_observed_edges(
    connection: &mut sqlx::PgConnection,
    expected: &SeedEdges,
    observed: &Keys,
    first_sweep: bool,
) -> Result<EdgeEvidence, HarnessError> {
    if expected.is_empty() {
        return Ok(EdgeEvidence::Verified);
    }
    let actual = observed_seed_edges(connection, expected).await?;
    let comparison =
        compare_observed_seed_edges_with_origin(expected, &actual, observed, first_sweep);
    if first_sweep {
        comparison?;
        return Ok(EdgeEvidence::Verified);
    }
    if let Err(error) = comparison {
        if error
            .to_string()
            .contains("seeded edge endpoint was not observed in this sweep")
        {
            return Err(error);
        }
        return Ok(EdgeEvidence::Unavailable(error.to_string()));
    }
    Ok(EdgeEvidence::Unavailable(
        "full seeded edge identities were compared for explicitly seeded endpoint pairs whose endpoints were observed in this sweep, but inventory.edges has no sweep provenance; matching rows may be historical and missing rows cannot be attributed to this sweep, so strict current-sweep relationship verification is unverified and fails closed".into(),
    ))
}

fn compare_observed_seed_edges_with_origin(
    expected: &SeedEdges,
    actual: &SeedEdges,
    observed: &Keys,
    first_sweep: bool,
) -> Result<(), HarnessError> {
    if expected.is_empty() {
        return Ok(());
    }
    let comparable = comparable_seed_edges(expected, observed)?;
    let missing = missing_seed_edges(expected, actual);
    let contradictory = contradictory_seed_edges(&comparable, actual);
    if missing.is_empty() && contradictory.is_empty() {
        return Ok(());
    }
    let mut diagnostics = Vec::new();
    if !missing.is_empty() {
        let diagnostic = if first_sweep {
            format!(
                "sweep did not persist {} seeded edges: {}",
                missing.len(),
                format_seed_edges(&missing)
            )
        } else {
            format!(
                "sweep did not persist {} seeded edges (stored rows lack sweep provenance; current-sweep absence is unverified): {}",
                missing.len(),
                format_seed_edges(&missing)
            )
        };
        diagnostics.push(diagnostic);
    }
    if !contradictory.is_empty() {
        let diagnostic = if first_sweep {
            format!(
                "stored inventory contains {} contradictory edges on explicitly seeded endpoint pairs: {}",
                contradictory.len(),
                format_seed_edges(&contradictory)
            )
        } else {
            format!(
                "stored inventory contains {} contradictory edges on explicitly seeded endpoint pairs: {}; edge rows have no sweep provenance, so strict current-sweep comparison is unverified and fails closed",
                contradictory.len(),
                format_seed_edges(&contradictory)
            )
        };
        diagnostics.push(diagnostic);
    }
    Err(HarnessError::invalid(diagnostics.join("; ")))
}

async fn observed_seed_edges(
    connection: &mut sqlx::PgConnection,
    expected: &SeedEdges,
) -> Result<SeedEdges, HarnessError> {
    let endpoint_pairs = expected
        .iter()
        .map(|edge| (&edge.from, &edge.to))
        .collect::<BTreeSet<_>>();
    let rows = query_seed_edge_pairs(connection, &endpoint_pairs).await?;
    if rows.len() > 100_000 {
        return Err(HarnessError::invalid(
            "seeded edge evidence exceeds 100000 rows",
        ));
    }
    Ok(rows.into_iter().map(seed_edge_from_row).collect())
}

async fn query_seed_edge_pairs(
    connection: &mut sqlx::PgConnection,
    endpoint_pairs: &BTreeSet<(&EdgeEndpoint, &EdgeEndpoint)>,
) -> Result<Vec<StoredEdgeRow>, HarnessError> {
    const PAIR_BATCH: usize = 1000;
    let pairs = endpoint_pairs.iter().copied().collect::<Vec<_>>();
    let mut rows = Vec::new();
    for batch in pairs.chunks(PAIR_BATCH) {
        let from_accounts = batch
            .iter()
            .map(|(from, _)| from.account.as_str())
            .collect::<Vec<_>>();
        let from_regions = batch
            .iter()
            .map(|(from, _)| from.region.as_str())
            .collect::<Vec<_>>();
        let from_kinds = batch
            .iter()
            .map(|(from, _)| from.kind.as_str())
            .collect::<Vec<_>>();
        let from_ids = batch
            .iter()
            .map(|(from, _)| from.id.as_str())
            .collect::<Vec<_>>();
        let to_accounts = batch
            .iter()
            .map(|(_, to)| to.account.as_str())
            .collect::<Vec<_>>();
        let to_regions = batch
            .iter()
            .map(|(_, to)| to.region.as_str())
            .collect::<Vec<_>>();
        let to_kinds = batch
            .iter()
            .map(|(_, to)| to.kind.as_str())
            .collect::<Vec<_>>();
        let to_ids = batch
            .iter()
            .map(|(_, to)| to.id.as_str())
            .collect::<Vec<_>>();
        let remaining = 100_001usize
            .checked_sub(rows.len())
            .ok_or_else(|| HarnessError::invalid("seeded edge evidence exceeds 100000 rows"))?;
        let limit = i64::try_from(remaining)
            .map_err(|_| HarnessError::invalid("seeded edge evidence exceeds 100000 rows"))?;
        let mut found: Vec<StoredEdgeRow> = sqlx::query_as(
            "SELECT from_account,from_region,from_kind,from_id,to_account,to_region,to_kind,to_id,relation FROM inventory.edges WHERE EXISTS (SELECT 1 FROM unnest($1::text[],$2::text[],$3::text[],$4::text[],$5::text[],$6::text[],$7::text[],$8::text[]) AS expected(fa,fr,fk,fi,ta,tr,tk,ti) WHERE inventory.edges.from_account=expected.fa AND inventory.edges.from_region=expected.fr AND inventory.edges.from_kind=expected.fk AND inventory.edges.from_id=expected.fi AND inventory.edges.to_account=expected.ta AND inventory.edges.to_region=expected.tr AND inventory.edges.to_kind=expected.tk AND inventory.edges.to_id=expected.ti) LIMIT $9",
        )
        .bind(from_accounts)
        .bind(from_regions)
        .bind(from_kinds)
        .bind(from_ids)
        .bind(to_accounts)
        .bind(to_regions)
        .bind(to_kinds)
        .bind(to_ids)
        .bind(limit)
        .fetch_all(&mut *connection)
        .await?;
        rows.append(&mut found);
        if rows.len() > 100_000 {
            return Ok(rows);
        }
    }
    Ok(rows)
}

fn seed_edge_from_row(row: StoredEdgeRow) -> SeedEdge {
    let (
        from_account,
        from_region,
        from_kind,
        from_id,
        to_account,
        to_region,
        to_kind,
        to_id,
        relation,
    ) = row;
    SeedEdge {
        from: EdgeEndpoint {
            account: from_account,
            region: from_region,
            kind: from_kind,
            id: from_id,
        },
        relation,
        to: EdgeEndpoint {
            account: to_account,
            region: to_region,
            kind: to_kind,
            id: to_id,
        },
    }
}

fn format_seed_edges(edges: &[SeedEdge]) -> String {
    edges
        .iter()
        .take(5)
        .map(|edge| {
            format!(
                "{}/{}/{}/{} -{}-> {}/{}/{}/{}",
                edge.from.account,
                edge.from.region,
                edge.from.kind,
                edge.from.id,
                edge.relation,
                edge.to.account,
                edge.to.region,
                edge.to.kind,
                edge.to.id
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn observed_endpoint(endpoint: &EdgeEndpoint, observed: &Keys) -> bool {
    observed.get(&endpoint.kind).is_some_and(|identities| {
        identities.contains(&(
            endpoint.account.clone(),
            endpoint.region.clone(),
            endpoint.id.clone(),
        ))
    })
}

fn missing_seed_edges(expected: &SeedEdges, actual: &SeedEdges) -> Vec<SeedEdge> {
    expected.difference(actual).cloned().collect()
}

type ComparableSeedEdges = BTreeMap<(EdgeEndpoint, EdgeEndpoint), SeedEdges>;

fn comparable_seed_edges(
    expected: &SeedEdges,
    observed: &Keys,
) -> Result<ComparableSeedEdges, HarnessError> {
    expected
        .iter()
        .try_fold(ComparableSeedEdges::new(), |mut comparable, edge| {
            if !observed_endpoint(&edge.from, observed) || !observed_endpoint(&edge.to, observed) {
                return Err(HarnessError::invalid(format!(
                    "seeded edge endpoint was not observed in this sweep: {} {} -> {} {}",
                    edge.from.kind, edge.from.id, edge.to.kind, edge.to.id
                )));
            }
            comparable
                .entry((edge.from.clone(), edge.to.clone()))
                .or_default()
                .insert(edge.clone());
            Ok(comparable)
        })
}

fn contradictory_seed_edges(comparable: &ComparableSeedEdges, actual: &SeedEdges) -> Vec<SeedEdge> {
    actual
        .iter()
        .filter(|edge| {
            comparable
                .get(&(edge.from.clone(), edge.to.clone()))
                .is_some_and(|expected| !expected.contains(*edge))
        })
        .cloned()
        .collect()
}

fn oracle_edges(text: &str, resources: &Keys) -> Result<SeedEdges, HarnessError> {
    text.lines()
        .filter(|line| line.starts_with("edge\t"))
        .try_fold(SeedEdges::new(), |mut edges, line| {
            let fields = line.split('\t').collect::<Vec<_>>();
            let ["edge", from_kind, from_id, relation, to_kind, to_id] = fields.as_slice() else {
                return Err(HarnessError::invalid("malformed seed edge oracle row"));
            };
            let from = oracle_endpoint(resources, from_kind, from_id)?;
            let to = oracle_endpoint(resources, to_kind, to_id)?;
            let edge = SeedEdge {
                from,
                relation: (*relation).to_owned(),
                to,
            };
            if !edges.insert(edge) {
                return Err(HarnessError::invalid("duplicate seed edge oracle row"));
            }
            Ok(edges)
        })
}

fn oracle_endpoint(resources: &Keys, kind: &str, id: &str) -> Result<EdgeEndpoint, HarnessError> {
    let identities = resources
        .get(kind)
        .ok_or_else(|| HarnessError::invalid("seed edge endpoint kind is absent from oracle"))?;
    let mut matches = identities
        .iter()
        .filter(|(_, _, candidate_id)| candidate_id.as_str() == id);
    let Some((account, region, _)) = matches.next() else {
        return Err(HarnessError::invalid(
            "seed edge endpoint identity is absent from oracle",
        ));
    };
    if matches.next().is_some() {
        return Err(HarnessError::invalid(
            "seed edge endpoint identity is ambiguous in oracle",
        ));
    }
    Ok(EdgeEndpoint {
        account: account.clone(),
        region: region.clone(),
        kind: kind.to_owned(),
        id: id.to_owned(),
    })
}

fn missing_observed_keys(expected: &Keys, observed: &Keys) -> Result<usize, HarnessError> {
    expected
        .iter()
        .try_fold(0usize, |missing, (kind, identities)| {
            let found = observed.get(kind);
            missing
                .checked_add(
                    identities
                        .iter()
                        .filter(|identity| !found.is_some_and(|set| set.contains(*identity)))
                        .count(),
                )
                .ok_or_else(|| HarnessError::invalid("observed identity count overflow"))
        })
}

pub(super) async fn counts_with_report(
    database: &str,
    work: &Path,
    baseline: &Baseline,
    coverage: &Coverage,
    selection: Selection<'_>,
    enabled_regions: &BTreeSet<String>,
) -> Result<(), HarnessError> {
    let expected = read_text(&work.join("oracle.tsv"))
        .and_then(|text| oracle_keys(&text))
        .and_then(|keys| verified_keys(keys, coverage));
    let empty = Keys::new();
    report_then_verify(
        expected,
        async |keys| {
            coverage
                .report(
                    database,
                    work,
                    keys.map_or(&empty, |item_keys| &item_keys.required),
                    selection,
                    "us-east-1",
                    enabled_regions,
                )
                .await
        },
        async |keys| verify_keys(database, baseline, &keys).await,
    )
    .await
}

async fn report_then_verify<T>(
    expected: Result<T, HarnessError>,
    report: impl AsyncFnOnce(Option<&T>) -> Result<(), HarnessError>,
    verify: impl AsyncFnOnce(T) -> Result<(), HarnessError>,
) -> Result<(), HarnessError> {
    report(expected.as_ref().ok()).await?;
    verify(expected?).await
}

async fn verify_keys(
    database: &str,
    baseline: &Baseline,
    expected: &Expected,
) -> Result<(), HarnessError> {
    let (mut actual, mut counts) = snapshot::read_snapshot(database).await?;
    snapshot::relevant(
        &mut actual,
        &mut counts,
        baseline,
        expected,
        &mut std::io::stderr().lock(),
    )?;
    compare(&expected.required, &actual, &counts)
}

#[derive(Default)]
struct Expected {
    required: Keys,
    deferred: Keys,
}

fn verified_keys(expected: Keys, coverage: &Coverage) -> Result<Expected, HarnessError> {
    let verified = expected.into_iter().try_fold(
        Expected::default(),
        |mut verified, (kind, identities)| {
            if let Some(reason) = coverage.reason(&kind)? {
                eprintln!(
                    "count {kind} seeded={} not-verified: catalog-deferred ({reason})",
                    identities.len()
                );
                verified.deferred.insert(kind, identities);
            } else {
                verified.required.insert(kind, identities);
            }
            Ok::<_, HarnessError>(verified)
        },
    )?;
    if verified.required.is_empty() {
        return Err(HarnessError::invalid("no callable seeded kinds to verify"));
    }
    Ok(verified)
}

pub(crate) fn oracle_keys(text: &str) -> Result<Keys, HarnessError> {
    let keys = text
        .lines()
        .filter(|line| !line.is_empty())
        .try_fold(Keys::new(), oracle_row)?;
    if keys.is_empty() {
        return Err(HarnessError::invalid(
            "seed oracle contains no resources; nothing verified",
        ));
    }
    Ok(keys)
}

fn oracle_row(mut keys: Keys, line: &str) -> Result<Keys, HarnessError> {
    let fields: Vec<_> = line.split('\t').collect();
    match fields.as_slice() {
        ["resource", kind, account, region, id]
        | ["resource", kind, account, region, id, "service-created"]
            if [kind, account, region, id]
                .iter()
                .all(|value| !value.is_empty()) =>
        {
            let key = ((*account).into(), (*region).into(), (*id).into());
            if !keys.entry((*kind).into()).or_default().insert(key) {
                return Err(HarnessError::invalid("duplicate oracle resource"));
            }
        }
        [
            "edge",
            source_kind,
            source_id,
            relation,
            target_kind,
            target_id,
        ] if [source_kind, source_id, relation, target_kind, target_id]
            .iter()
            .all(|value| !value.is_empty()) => {}
        _ => return Err(HarnessError::invalid("malformed seed oracle row")),
    }
    Ok(keys)
}

type Identities = BTreeSet<(String, String, String)>;

fn listed<'a>(identities: impl Iterator<Item = &'a (String, String, String)>) -> String {
    let mut inner_identities = identities;
    let mut listed = inner_identities
        .by_ref()
        .take(5)
        .map(|(account, region, id)| format!("{account}/{region}/{id}"))
        .collect::<Vec<_>>();
    let omitted = inner_identities.count();
    if omitted != 0 {
        listed.push(format!("+{omitted} more"));
    }
    listed.join(", ")
}

fn identity_mismatch(
    kind: &str,
    expected: &Identities,
    actual: Option<&Identities>,
    count: usize,
) -> String {
    let empty = BTreeSet::new();
    let inner_actual = actual.map_or(&empty, |identities| identities);
    format!(
        "{kind} expected={} actual={count} missing=[{}] unexpected=[{}]",
        expected.len(),
        listed(expected.difference(inner_actual)),
        listed(inner_actual.difference(expected))
    )
}

fn compare_exact_keys(expected: &Keys, actual: &Keys) -> Result<(), HarnessError> {
    let counts: Counts = actual
        .iter()
        .map(|(kind, identities)| (kind.clone(), identities.len()))
        .collect();
    compare(expected, actual, &counts)
}

fn compare(expected: &Keys, actual: &Keys, counts: &Counts) -> Result<(), HarnessError> {
    let kinds: BTreeSet<_> = expected
        .keys()
        .chain(
            actual
                .iter()
                .filter(|(_, ids)| !ids.is_empty())
                .map(|(kind, _)| kind),
        )
        .chain(
            counts
                .iter()
                .filter(|(_, count)| **count != 0)
                .map(|(kind, _)| kind),
        )
        .collect();
    let empty = BTreeSet::new();
    let mismatches: Vec<String> = kinds
        .iter()
        .filter_map(|&kind| {
            let keys = expected.get(kind).map_or(&empty, |keys| keys);
            let found = actual.get(kind);
            let count = counts.get(kind).map_or(0, |value| *value);
            eprintln!("count {kind} expected={} actual={count}", keys.len());
            (found.map_or(&empty, |ids| ids) != keys || count != keys.len())
                .then(|| identity_mismatch(kind, keys, found, count))
        })
        .collect();
    if mismatches.is_empty() {
        return Ok(());
    }
    Err(HarnessError::invalid(format!(
        "seeded identities/counts differ for {} of {} kinds: {}",
        mismatches.len(),
        kinds.len(),
        mismatches.join("; ")
    )))
}

#[cfg(test)]
mod tests;
