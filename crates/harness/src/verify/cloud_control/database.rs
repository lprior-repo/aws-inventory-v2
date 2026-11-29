use crate::HarnessError;
use sqlx::{Connection, PgConnection, postgres::PgConnectOptions};
use std::{collections::BTreeSet, str::FromStr};

const MAX_IDENTITIES: usize = 100_000;
const SELECT_IDENTITIES: &str = "SELECT id FROM inventory.resources WHERE kind = $1 AND (region = $2 OR region = 'global') AND (account = $3 OR $3 IS NULL) LIMIT 100001";
const SELECT_ACCOUNTS: &str = "SELECT DISTINCT account FROM inventory.resources WHERE kind = $1 AND (region = $2 OR region = 'global') ORDER BY account LIMIT 100001";

pub(super) struct Reader {
    connection: PgConnection,
}

impl Reader {
    pub(super) async fn connect(database: &str) -> Result<Self, HarnessError> {
        if !database.starts_with("postgres:") && !database.starts_with("postgresql:") {
            return Err(HarnessError::invalid(
                "Cloud Control database must be a PostgreSQL URL",
            ));
        }
        let options = PgConnectOptions::from_str(database)?.options([
            ("default_transaction_read_only", "on"),
            ("statement_timeout", "30000"),
        ]);
        Ok(Self {
            connection: PgConnection::connect_with(&options).await?,
        })
    }

    pub(super) async fn identities(
        &mut self,
        kind: &str,
        region: &str,
        account: Option<&str>,
    ) -> Result<BTreeSet<String>, HarnessError> {
        if account.is_none() {
            let accounts = self.accounts(kind, region).await?;
            if accounts.len() > 1 {
                return Err(HarnessError::invalid(format!(
                    "Cloud Control kind {kind} has multiple inventory accounts: {accounts:?}; specify --account"
                )));
            }
        }
        let rows: Vec<String> = sqlx::query_scalar(SELECT_IDENTITIES)
            .bind(kind)
            .bind(region)
            .bind(account)
            .fetch_all(&mut self.connection)
            .await?;
        if rows.len() > MAX_IDENTITIES {
            return Err(HarnessError::invalid(
                "Cloud Control inventory identity bound exceeded",
            ));
        }
        Ok(rows.into_iter().collect())
    }

    async fn accounts(&mut self, kind: &str, region: &str) -> Result<Vec<String>, HarnessError> {
        Ok(sqlx::query_scalar(SELECT_ACCOUNTS)
            .bind(kind)
            .bind(region)
            .fetch_all(&mut self.connection)
            .await?)
    }

    pub(super) async fn close(self) -> Result<(), HarnessError> {
        self.connection.close().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod scoping_tests;
