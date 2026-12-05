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
    let rows = client
        .query(
            "SELECT o.service, o.operation, o.region, sum(o.pages)::int8 \
             FROM fastsweep.outcomes o \
             WHERE o.sweep_id = (SELECT max(f.id) FROM fastsweep.sweeps f \
             WHERE f.account = $1 AND f.status IN ('complete', 'partial')) \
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
        let pages: i64 = row.get(3);
        learned.insert(
            &service,
            &operation,
            &region,
            u64::try_from(pages).unwrap_or(0),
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
}
