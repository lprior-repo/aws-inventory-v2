#![cfg(target_os = "linux")]

#[path = "../../inventory-read/tests/postgres_support/mod.rs"]
#[allow(dead_code)]
mod pg;

use pg::{Fixture, TestResult};
use sqlx::{Postgres, Transaction};
use std::{fs, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::Command,
};

const NO_CATALOG: &str = r#"
wait_frame
expect_text path=table_status "Can't tell which resources are deployed · This database has no AWS service catalog."
click path=estate_tab
expect_text path=estate_status "Deployment unavailable"
"#;

const TIMEOUT: &str = r#"
wait_frame
click path=estate_tab
expect_text path=estate_status "Couldn't load estate"
click path=table_tab
expect_text path=table_status "Database error · inventory query timed out after 10 seconds"
click path=estate_tab
click path=refresh_button
expect_text path=estate_status "1 resource · 0 connections · 0 groups"
click path=table_tab
expect_text path=table_status "1 deployed"
expect_text path=detail_id "checkout-fixture"
click path=estate_tab
click path=estate_open
expect_text path=inventory_workspace_title "Relationships"
expect_text path=detail_id "checkout-fixture"
"#;

async fn seed_deployed_bucket(fixture: &Fixture) -> TestResult {
    sqlx::raw_sql(
        "CREATE TABLE inventory.estate_fixture (
            account text, region text, id text, record bytea, content_hash bytea,
            PRIMARY KEY (account, region, id)
         );
         INSERT INTO inventory.kinds (kind, table_name) VALUES ('AWS::S3::Bucket', 'estate_fixture');
         INSERT INTO inventory.resources (account, region, kind, id, name, content_hash, first_seen, last_changed)
         VALUES ('111111111111', 'us-east-1', 'AWS::S3::Bucket', 'checkout-fixture', 'Checkout fixture', sha256(decode('a0', 'hex')), 1, 1);
         INSERT INTO inventory.estate_fixture
         SELECT account, region, id, decode('a0', 'hex'), content_hash FROM inventory.resources
         WHERE kind = 'AWS::S3::Bucket' AND id = 'checkout-fixture';",
    )
    .execute(&fixture.pool)
    .await?;
    Ok(())
}

async fn run_offscreen(
    fixture: &Fixture,
    scenario: &str,
    mut blocked: Option<Transaction<'_, Postgres>>,
) -> TestResult {
    let temp = tempfile::tempdir()?;
    let steps = temp.path().join("estate.makepad");
    let errors = temp.path().join("stderr.log");
    fs::write(&steps, scenario)?;
    let mut child = Command::new(env!("CARGO_BIN_EXE_cmdb-ui"))
        .args(["--database-env", "INVENTORY_POSTGRES_URL"])
        .env("INVENTORY_POSTGRES_URL", fixture.url())
        .env("XDG_STATE_HOME", temp.path())
        .env("MAKEPAD_HAL_BACKEND", "offscreen")
        .env("MAKEPAD_HAL_SCRIPT", &steps)
        .env("MAKEPAD_HAL_FIRST_FRAME_S", "30")
        .env("MAKEPAD_HAL_STEP_TIMEOUT_MS", "15000")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(fs::File::create(&errors)?)
        .kill_on_drop(true)
        .spawn()?;
    let stdout = child.stdout.take().ok_or("missing Makepad stdout")?;
    let mut lines = BufReader::new(stdout).lines();
    let mut report = String::new();
    let result = tokio::time::timeout(Duration::from_secs(45), async {
        while let Some(line) = lines.next_line().await? {
            // Release the lock only after the real UI has rendered the timeout.
            // Refresh can then succeed whether it starts before or after rollback.
            if line.contains("inventory query timed out after 10 seconds")
                && line.contains("\"ok\":true")
                && let Some(lock) = blocked.take()
            {
                lock.rollback().await?;
            }
            report.push_str(&line);
            report.push('\n');
        }
        Ok::<_, Box<dyn std::error::Error>>(child.wait().await?)
    })
    .await;
    let stderr = fs::read_to_string(errors)?;
    let passed = matches!(&result, Ok(Ok(status)) if status.success())
        && report.contains(r#""summary":true,"ok":true"#)
        && !stderr.lines().any(|line| line.starts_with("[E]"));
    assert!(
        passed,
        "Makepad did not pass: {result:?}\n{report}\n{stderr}"
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and the Linux Makepad offscreen backend"]
async fn given_no_catalog_when_estate_opens_then_it_explains_why_nothing_is_available() -> TestResult
{
    let fixture = Fixture::empty().await?;
    seed_deployed_bucket(&fixture).await?;
    sqlx::query(
        "DELETE FROM inventory.metadata WHERE key IN ('reviewed_catalog', 'catalog_digest')",
    )
    .execute(&fixture.pool)
    .await?;
    run_offscreen(&fixture, NO_CATALOG, None).await?;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and the Linux Makepad offscreen backend"]
async fn given_a_startup_read_timeout_when_estate_refreshes_then_the_deployed_map_recovers()
-> TestResult {
    let fixture = Fixture::empty().await?;
    seed_deployed_bucket(&fixture).await?;
    let mut blocked = fixture.pool.begin().await?;
    sqlx::query("LOCK TABLE inventory.resource_parents IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *blocked)
        .await?;
    run_offscreen(&fixture, TIMEOUT, Some(blocked)).await?;
    fixture.finish().await
}
