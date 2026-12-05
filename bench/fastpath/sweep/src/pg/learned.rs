//! Pages of each scope in the previous sweep of an account. A sweep reads them before it
//! starts its chains, so a scope that needed many pages then is split into shards.

use super::conn::{SslChoice, connect, db};
use crate::Result;
use rustls::ClientConfig;
use std::collections::HashMap;
use std::sync::Arc;
use tokio_postgres::Config;

/// Pages by (service, operation, region). Missing scopes have no learned count.
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Learned(HashMap<(String, String, String), u64>);

/// A sharded listing pays one successful response even when its slice is empty.  Remove
/// those mandatory responses before comparing with the unsharded threshold, then add back
/// the one response an unsharded chain would need.
fn unsharded_pages(sum: i64, responses: i64) -> u64 {
    if sum <= 0 || responses <= 0 {
        return 0;
    }
    u64::try_from(sum.saturating_sub(responses).saturating_add(1)).unwrap_or(0)
}

impl Learned {
    pub fn insert(&mut self, service: &str, operation: &str, region: &str, pages: u64) {
        self.0.insert(
            (service.to_owned(), operation.to_owned(), region.to_owned()),
            pages,
        );
    }

    /// Pages the scope needed last time, or 0 when it is not known.
    pub fn pages(&self, service: &str, operation: &str, region: &str) -> u64 {
        self.0
            .get(&(service.to_owned(), operation.to_owned(), region.to_owned()))
            .copied()
            .unwrap_or(0)
    }
}

/// Reads the pages of each scope in the latest complete or partial sweep of `account`,
/// summed over its shards. The result is empty when there is no such sweep, or when the
/// schema does not exist yet. Uses its own connection, so the control connection is free.
pub async fn load(
    config: &Config,
    choice: SslChoice,
    tls: Option<Arc<ClientConfig>>,
    account: &str,
) -> Result<Learned> {
    let client = connect(config, choice, tls).await?;
    let present: Option<String> = client
        .query_one("SELECT to_regclass('fastsweep.outcomes')::text", &[])
        .await
        .map_err(db)?
        .get(0);
    if present.is_none() {
        return Ok(Learned::default());
    }
    // Pick the newest successful measurement independently for every scope.  A filtered
    // sweep may omit operations from a service, so choosing one latest sweep globally would
    // erase their previous measurements.  Aggregate all shards of that selected sweep before
    // removing their mandatory (possibly empty) first responses.
    let rows = client
        .query(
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
             SELECT o.service, o.operation, o.region, \
                    sum(o.pages)::int8, count(*)::int8 \
             FROM fastsweep.outcomes o \
             JOIN latest l ON l.service = o.service AND l.operation = o.operation \
                          AND l.region = o.region AND l.sweep_id = o.sweep_id \
             GROUP BY o.service, o.operation, o.region",
            &[&account],
        )
        .await
        .map_err(db)?;
    let mut learned = Learned::default();
    for row in rows {
        let service: String = row.get(0);
        let operation: String = row.get(1);
        let region: String = row.get(2);
        let sum: i64 = row.get(3);
        let responses: i64 = row.get(4);
        learned.insert(
            &service,
            &operation,
            &region,
            unsharded_pages(sum, responses),
        );
    }
    Ok(learned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_scope_has_no_learned_pages() {
        let mut learned = Learned::default();
        learned.insert("ec2", "DescribeInstances", "us-east-1", 59);
        assert_eq!(learned.pages("ec2", "DescribeInstances", "us-east-1"), 59);
        assert_eq!(learned.pages("ec2", "DescribeInstances", "eu-west-1"), 0);
        assert_eq!(learned.pages("ec2", "DescribeVolumes", "us-east-1"), 0);
    }

    #[test]
    fn empty_shards_do_not_make_an_empty_scope_large() {
        assert_eq!(unsharded_pages(16, 16), 1);
        assert_eq!(unsharded_pages(32, 16), 17);
        assert_eq!(unsharded_pages(0, 16), 0);
    }
}
