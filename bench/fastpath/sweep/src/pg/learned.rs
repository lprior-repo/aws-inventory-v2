//! What the previous sweep of an account says about its scopes, read before the sweep starts
//! its chains. Pages decide which scopes are sharded. For a scope that splits by name, the
//! names of its rows (their first characters, counted) decide where the shards split.

use super::conn::{SslChoice, connect, db};
use crate::Result;
use rustls::ClientConfig;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tokio_postgres::{Client, Config};

/// An operation that splits by name: its table and the column that holds the name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameScope {
    pub service: String,
    pub operation: String,
    pub table: String,
    pub column: String,
}

/// Pages and name heads by (service, operation, region). Missing scopes have no learned count.
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Learned {
    /// Sweeps of the account before this one, whatever their status.
    sweeps: u64,
    pages: HashMap<(String, String, String), u64>,
    observations: HashMap<(String, String, String), u64>,
    /// `(first fastpath::shard::NAME_DEPTH characters of a name, names with that head)`.
    heads: HashMap<(String, String, String), Vec<(String, u64)>>,
    /// Scopes whose latest successful sweep saw rate-limit responses.
    throttled: HashSet<(String, String, String)>,
    /// Clean sweeps still to plan whole after a throttled one (`scope_state.throttle_hold`).
    throttle_hold: HashMap<(String, String, String), u64>,
}

/// A sharded listing pays one successful response even when its slice is empty.  Remove
/// those mandatory responses before comparing with the unsharded threshold, then add back
/// the one response an unsharded chain would need.
fn unsharded_pages(sum: i64, responses: i64) -> u64 {
    if sum <= 0 || responses <= 0 {
        return 0;
    }
    u64::try_from(sum.saturating_sub(responses).saturating_add(1)).unwrap_or(0)
}

/// Estimate how many pages a scope would need as one chain. When every shard fits in one
/// page, the response count alone suggests one page even if the scope's rows need more.
fn learned_pages(sum: i64, chains: i64, rows: i64, page_size: Option<i64>) -> u64 {
    let estimate = unsharded_pages(sum, chains);
    let Some(size) = page_size
        .and_then(|size| u64::try_from(size).ok())
        .filter(|size| *size > 0)
    else {
        return estimate;
    };
    if chains <= 1 || rows <= 0 {
        return estimate;
    }
    match u64::try_from(rows) {
        Ok(rows) => estimate.max(rows.div_ceil(size)),
        Err(_) => estimate,
    }
}

impl Learned {
    /// How many sweeps the account had before this one. Every Nth sweep reconciles.
    pub fn sweeps(&self) -> u64 {
        self.sweeps
    }

    pub fn set_sweeps(&mut self, sweeps: u64) {
        self.sweeps = sweeps;
    }

    pub fn insert(&mut self, service: &str, operation: &str, region: &str, pages: u64) {
        self.pages.insert(key(service, operation, region), pages);
    }

    /// Pages the scope needed last time, or 0 when it is not known.
    pub fn pages(&self, service: &str, operation: &str, region: &str) -> u64 {
        self.pages
            .get(&key(service, operation, region))
            .copied()
            .unwrap_or(0)
    }

    /// Successful published observations of this scope. On an upgraded database, history that
    /// was already pruned cannot be reconstructed, so a newly added counter may start at zero.
    pub fn observations(&self, service: &str, operation: &str, region: &str) -> u64 {
        self.observations
            .get(&key(service, operation, region))
            .copied()
            .unwrap_or(0)
    }

    #[cfg(test)]
    pub fn insert_observations(
        &mut self,
        service: &str,
        operation: &str,
        region: &str,
        count: u64,
    ) {
        self.observations
            .insert(key(service, operation, region), count);
    }

    pub fn insert_heads(
        &mut self,
        service: &str,
        operation: &str,
        region: &str,
        heads: Vec<(String, u64)>,
    ) {
        self.heads.insert(key(service, operation, region), heads);
    }

    #[cfg(test)]
    pub fn insert_throttled(&mut self, service: &str, operation: &str, region: &str) {
        self.throttled.insert(key(service, operation, region));
    }

    #[cfg(test)]
    pub fn insert_throttle_hold(
        &mut self,
        service: &str,
        operation: &str,
        region: &str,
        hold: u64,
    ) {
        self.throttle_hold
            .insert(key(service, operation, region), hold);
    }

    #[cfg(test)]
    pub fn throttle_hold_of(&self, service: &str, operation: &str, region: &str) -> u64 {
        self.throttle_hold
            .get(&key(service, operation, region))
            .copied()
            .unwrap_or(0)
    }

    /// Whether the scope must be listed whole: its latest successful sweep was rate-limited, or
    /// it is still inside the hold that follows a throttled sweep. Splitting a rate-limited scope
    /// adds requests to the limit it already hits.
    pub fn throttled(&self, service: &str, operation: &str, region: &str) -> bool {
        let k = key(service, operation, region);
        self.throttled.contains(&k) || self.throttle_hold.get(&k).is_some_and(|hold| *hold > 0)
    }

    /// The name heads of the scope's previous rows. Empty when they are not known.
    pub fn heads(&self, service: &str, operation: &str, region: &str) -> &[(String, u64)] {
        self.heads
            .get(&key(service, operation, region))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }
}

/// The registry entry of `operation` of `service`, when the registry has it.
fn entry_of(service: &str, operation: &str) -> Option<&'static fastpath::OpEntry> {
    fastpath::ops::ALL
        .iter()
        .copied()
        .find(|e| e.meta.operation == operation && crate::schedule::module_of(e) == service)
}

fn key(service: &str, operation: &str, region: &str) -> (String, String, String) {
    (service.to_owned(), operation.to_owned(), region.to_owned())
}

/// Whether `fastsweep.<table>` has a live column `column`. A layout written before the column
/// was added lacks it, and a load that runs beside the schema upgrade must not fail on that.
async fn column_exists(client: &Client, table: &str, column: &str) -> Result<bool> {
    let exists: bool = client
        .query_one(
            "SELECT EXISTS (SELECT 1 FROM pg_attribute a \
             WHERE a.attrelid = to_regclass($1) AND a.attname = $2 AND NOT a.attisdropped)",
            &[&format!("fastsweep.{table}"), &column],
        )
        .await
        .map_err(db)?
        .get(0);
    Ok(exists)
}

/// Reads the pages of each scope in the latest complete or partial sweep of `account`,
/// summed over its shards. For each scope of `names` that needed at least `shard_pages`
/// pages, it also reads the name heads of that sweep's rows. The result is empty when there is
/// no such sweep, or when the schema does not exist yet. Uses its own connection, so the
/// control connection is free.
pub async fn load(
    config: &Config,
    choice: SslChoice,
    tls: Option<Arc<ClientConfig>>,
    account: &str,
    shard_pages: u64,
    names: &[NameScope],
) -> Result<Learned> {
    let client = connect(config, choice, tls).await?;
    let present = client
        .query_one(
            concat!(
                "SELECT to_regclass('fastsweep.outcomes')::text, ",
                "to_regclass('fastsweep.accounts')::text, ",
                "to_regclass('fastsweep.scope_state')::text"
            ),
            &[],
        )
        .await
        .map_err(db)?;
    let (outcomes, accounts, scope_state): (Option<String>, Option<String>, Option<String>) =
        (present.get(0), present.get(1), present.get(2));
    if outcomes.is_none() || accounts.is_none() || scope_state.is_none() {
        return Ok(Learned::default());
    }
    let has_reconcile_count: bool = client
        .query_one(
            concat!(
                "SELECT EXISTS (SELECT 1 FROM pg_attribute a ",
                "WHERE a.attrelid = 'fastsweep.scope_state'::regclass ",
                "AND a.attname = 'reconcile_count' AND NOT a.attisdropped)"
            ),
            &[],
        )
        .await
        .map_err(db)?
        .get(0);
    if !has_reconcile_count {
        // A concurrent schema upgrade has not added the counter yet. Sharding is optional;
        // returning an empty plan makes this sweep safely unsharded.
        return Ok(Learned::default());
    }
    // Pick the newest successful measurement independently for every scope.  A filtered
    // sweep may omit operations from a service, so choosing one latest sweep globally would
    // erase their previous measurements.  Aggregate all shards of that selected sweep before
    // removing their mandatory (possibly empty) first responses.
    // Layout 4 has no throttles column yet: its scopes load their pages with no throttles.
    let throttles = if column_exists(&client, "outcomes", "throttles").await? {
        "sum(coalesce(o.throttles, 0))::int8"
    } else {
        "0::int8"
    };
    let sql = format!(
        "WITH successful AS ( \
             SELECT o.service, o.operation, o.region, o.sweep_id \
             FROM fastsweep.outcomes o \
             JOIN fastsweep.sweeps f ON f.id = o.sweep_id \
             WHERE f.account = $1 AND f.status IN ('complete', 'partial') \
             GROUP BY o.service, o.operation, o.region, o.sweep_id \
             HAVING bool_and(o.status = 'ok') \
         ), latest AS ( \
             SELECT service, operation, region, max(sweep_id) AS sweep_id \
             FROM successful \
             GROUP BY service, operation, region \
         ) \
         SELECT o.service, o.operation, o.region, o.sweep_id, \
                sum(o.pages)::int8, count(*)::int8, {throttles}, sum(o.rows)::int8 \
         FROM fastsweep.outcomes o \
         JOIN latest l ON l.service = o.service AND l.operation = o.operation \
                      AND l.region = o.region AND l.sweep_id = o.sweep_id \
         GROUP BY o.service, o.operation, o.region, o.sweep_id"
    );
    let rows = client.query(sql.as_str(), &[&account]).await.map_err(db)?;
    let mut learned = Learned::default();
    let sweeps: i64 = client
        .query_one(
            "SELECT coalesce((SELECT sweeps FROM fastsweep.accounts WHERE account = $1), 0)::int8",
            &[&account],
        )
        .await
        .map_err(db)?
        .get(0);
    learned.set_sweeps(u64::try_from(sweeps).unwrap_or(0));
    let mut scope_tables = Vec::new();
    let mut scope_regions = Vec::new();
    for row in &rows {
        let service: String = row.get(0);
        let operation: String = row.get(1);
        let region: String = row.get(2);
        if let Some(entry) = entry_of(&service, &operation) {
            scope_tables.push(entry.meta.table.to_owned());
            scope_regions.push(region);
        }
    }
    let mut observations = HashMap::new();
    let mut holds = HashMap::new();
    if !scope_tables.is_empty() {
        // A layout without the hold counter has no hold: every scope reads 0.
        let hold = if column_exists(&client, "scope_state", "throttle_hold").await? {
            "s.throttle_hold"
        } else {
            "0::int8"
        };
        let sql = format!(
            "SELECT s.table_name, s.region, s.reconcile_count, {hold} \
             FROM fastsweep.scope_state s \
             JOIN unnest($2::text[], $3::text[]) AS k(table_name, region) \
             ON k.table_name = s.table_name AND k.region = s.region \
             WHERE s.account = $1"
        );
        let counter_rows = client
            .query(sql.as_str(), &[&account, &scope_tables, &scope_regions])
            .await
            .map_err(db)?;
        for row in counter_rows {
            let table: String = row.get(0);
            let region: String = row.get(1);
            let count: i64 = row.get(2);
            let hold: i64 = row.get(3);
            observations.insert(
                (table.clone(), region.clone()),
                u64::try_from(count).unwrap_or(0),
            );
            holds.insert((table, region), u64::try_from(hold).unwrap_or(0));
        }
    }
    for row in rows {
        let service: String = row.get(0);
        let operation: String = row.get(1);
        let region: String = row.get(2);
        let sweep_id: i64 = row.get(3);
        let sum: i64 = row.get(4);
        let responses: i64 = row.get(5);
        let throttles: i64 = row.get(6);
        let scope_rows: i64 = row.get(7);
        let entry = entry_of(&service, &operation);
        let page_size = entry.and_then(|e| e.meta.max_page_size);
        let pages = learned_pages(sum, responses, scope_rows, page_size);
        learned.insert(&service, &operation, &region, pages);
        if throttles > 0 {
            learned.throttled.insert(key(&service, &operation, &region));
        }
        if let Some(scope) = names
            .iter()
            .find(|n| n.service == service && n.operation == operation)
        {
            learned.observations.insert(
                key(&service, &operation, &region),
                observations
                    .get(&(scope.table.clone(), region.clone()))
                    .copied()
                    .unwrap_or(0),
            );
        }
        if let Some(entry) = entry {
            let hold = holds
                .get(&(entry.meta.table.to_owned(), region.clone()))
                .copied()
                .unwrap_or(0);
            if hold > 0 {
                learned
                    .throttle_hold
                    .insert(key(&service, &operation, &region), hold);
            }
        }
        if shard_pages == 0 || pages < shard_pages {
            continue;
        }
        let Some(scope) = names
            .iter()
            .find(|n| n.service == service && n.operation == operation)
        else {
            continue;
        };
        let sql = format!(
            "SELECT left(t.\"{}\", {}), count(*)::int8 FROM fastsweep.\"{}\" t \
             WHERE t.sweep_id = $1 AND t.region = $2 AND t.\"{}\" IS NOT NULL GROUP BY 1",
            scope.column,
            fastpath::shard::NAME_DEPTH,
            scope.table,
            scope.column
        );
        let heads = client
            .query(sql.as_str(), &[&sweep_id, &region])
            .await
            .map_err(db)?;
        let heads: Vec<(String, u64)> = heads
            .iter()
            .map(|h| {
                let head: String = h.get(0);
                let count: i64 = h.get(1);
                (head, u64::try_from(count).unwrap_or(0))
            })
            .collect();
        learned.insert_heads(&service, &operation, &region, heads);
    }
    Ok(learned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_scope_has_no_learned_pages_or_heads() {
        assert_eq!(Learned::default().sweeps(), 0);
        let mut learned = Learned::default();
        learned.insert("ec2", "DescribeInstances", "us-east-1", 59);
        assert_eq!(learned.pages("ec2", "DescribeInstances", "us-east-1"), 59);
        assert_eq!(learned.pages("ec2", "DescribeInstances", "eu-west-1"), 0);
        assert_eq!(learned.pages("ec2", "DescribeVolumes", "us-east-1"), 0);
        assert!(
            learned
                .heads("logs", "DescribeLogGroups", "us-east-1")
                .is_empty()
        );
        learned.insert_heads(
            "logs",
            "DescribeLogGroups",
            "us-east-1",
            vec![("/aws/la".into(), 7)],
        );
        assert_eq!(
            learned.heads("logs", "DescribeLogGroups", "us-east-1"),
            &[("/aws/la".to_owned(), 7)]
        );
    }

    #[test]
    fn empty_shards_do_not_make_an_empty_scope_large() {
        assert_eq!(unsharded_pages(16, 16), 1);
        assert_eq!(unsharded_pages(32, 16), 17);
        assert_eq!(unsharded_pages(0, 16), 0);
    }

    #[test]
    fn one_page_shards_can_still_need_several_pages_whole() {
        assert_eq!(learned_pages(16, 16, 5_001, Some(1_000)), 6);
        assert_eq!(learned_pages(64, 16, 6_000, Some(100)), 60);
        assert_eq!(learned_pages(64, 16, 600, Some(100)), 49);
    }

    #[test]
    fn absent_size_or_rows_and_single_chains_keep_the_page_estimate() {
        assert_eq!(learned_pages(64, 16, 6_000, None), 49);
        assert_eq!(learned_pages(16, 16, 6_000, Some(0)), 1);
        assert_eq!(learned_pages(16, 16, 0, Some(1_000)), 1);
        assert_eq!(learned_pages(6, 1, 7_000, Some(1_000)), 6);
    }
}
