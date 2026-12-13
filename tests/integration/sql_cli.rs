use crate::read_support::catalog as postgres_support;
#[path = "../../crates/engine/tests/sql_support/mod.rs"]
mod sql_support;

use postgres_support::TestResult;
use sql_support::Fixture;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_reader_when_invoking_sql_then_table_and_row_limit_are_observable() -> TestResult {
    sql_support::run(cli_table).await
}

async fn cli_table(fixture: &Fixture) -> TestResult {
    sqlx::query("INSERT INTO inventory.resources VALUES('a','r','k','page-1',NULL,'\\x00',1,1)")
        .execute(&fixture.pool)
        .await?;
    check_eq!(
        inventory_engine::sql::run(
            &fixture.reader,
            "SELECT id FROM resources",
            inventory_engine::sql::Bounds::default(),
        )
        .await?
        .rows,
        vec![vec![inventory_engine::sql::SqlValue::Text("page-1".into())]]
    );
    let output = command(
        &fixture.reader_url,
        "SELECT 12::int8 AS n, true AS flag FROM resources",
        "2",
    )
    .await?;
    check!(
        output.status.code() == Some(0),
        "unexpected status: {:?}",
        output.status
    );
    check!(
        String::from_utf8(output.stdout)? == "n  | flag\n-- | ----\n12 | true\n",
        "unexpected table output"
    );
    let refused = command(
        &fixture.reader_url,
        "SELECT n FROM generate_series(1,2) n",
        "1",
    )
    .await?;
    check!(
        refused.status.code() == Some(1),
        "unexpected status: {:?}",
        refused.status
    );
    check!(
        String::from_utf8(refused.stderr)? == "aws-inventory: SQL result exceeds rows bound\n",
        "unexpected row-bound diagnostic"
    );
    let owner = command(&fixture.owner_url, "SELECT 1", "1").await?;
    check!(
        owner.status.code() == Some(1),
        "unexpected status: {:?}",
        owner.status
    );
    check!(
        String::from_utf8(owner.stderr)?
            == "aws-inventory: SQL requires a reader role with no inventory write or administrative privileges\n",
        "unexpected owner-role diagnostic"
    );
    Ok(())
}

async fn command(url: &str, sql: &str, limit: &str) -> TestResult<std::process::Output> {
    Ok(
        tokio::process::Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
            .args(["sql", "--database", url, "--limit", limit, sql])
            .env("RUST_LOG", "off")
            .output()
            .await?,
    )
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_a_reader_url_in_the_environment_when_searching_then_sql_finds_the_named_resource()
-> TestResult {
    sql_support::run(cli_environment_lookup).await
}

async fn cli_environment_lookup(fixture: &Fixture) -> TestResult {
    sqlx::query(
        "INSERT INTO inventory.resources (account,region,kind,id,name,content_hash,first_seen,last_changed)
         VALUES ('111111111111','us-east-1','AWS::EC2::Instance','i-example','Checkout API','\\x00',1,1),
                ('111111111111','us-east-1','AWS::EC2::Instance','i-other','Billing API','\\x01',1,1)",
    )
    .execute(&fixture.pool)
    .await?;
    let browse = tokio::process::Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
        .args(["sql"])
        .env("INVENTORY_READER_DATABASE_URL", &fixture.reader_url)
        .env("RUST_LOG", "off")
        .output()
        .await?;
    check!(
        browse.status.success(),
        "{}",
        String::from_utf8_lossy(&browse.stderr)
    );
    let rows = String::from_utf8(browse.stdout)?;
    check!(
        rows.contains("i-example") && rows.contains("i-other"),
        "both inserted resources must be shown: {rows}"
    );

    let started = std::time::Instant::now();
    let found = tokio::process::Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
        .args([
            "sql",
            "--database-env",
            "TEST_SQL_READER",
            "SELECT id FROM inventory.resources WHERE name ILIKE '%checkout%'",
        ])
        .env("TEST_SQL_READER", &fixture.reader_url)
        .env_remove("INVENTORY_READER_DATABASE_URL")
        .env("RUST_LOG", "off")
        .output()
        .await?;
    let elapsed = started.elapsed();
    check!(
        found.status.success(),
        "{}",
        String::from_utf8_lossy(&found.stderr)
    );
    check!(
        String::from_utf8(found.stdout)? == "id       \n---------\ni-example\n",
        "unexpected lookup output"
    );
    eprintln!("SQL name lookup (CLI process plus local PostgreSQL): {elapsed:?}");
    Ok(())
}

#[test]
fn given_missing_reader_environment_when_invoking_sql_then_the_cli_names_the_required_setting()
-> TestResult {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
        .args(["sql", "--database-env", "MISSING_SQL_READER", "SELECT 1"])
        .env_remove("MISSING_SQL_READER")
        .env("RUST_LOG", "off")
        .output()?;
    check!(
        output.status.code() == Some(1),
        "unexpected status: {:?}",
        output.status
    );
    check!(
        output.stdout.is_empty(),
        "unexpected stdout: {:?}",
        output.stdout
    );
    check!(
        String::from_utf8(output.stderr)?
            .contains("set MISSING_SQL_READER to a PostgreSQL reader URL"),
        "missing SQL reader configuration was not explained"
    );
    Ok(())
}

#[test]
fn given_disallowed_statement_when_invoking_sql_then_validation_precedes_connection() -> TestResult
{
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
        .args([
            "sql",
            "--database",
            "postgres://unreachable.invalid/inventory",
            "DELETE FROM resources",
        ])
        .env("RUST_LOG", "off")
        .output()?;
    check!(
        output.status.code() == Some(1),
        "unexpected status: {:?}",
        output.status
    );
    check!(
        String::from_utf8(output.stderr)?
            == "aws-inventory: SQL denied: only SELECT, WITH, VALUES, EXPLAIN, TABLE or SHOW queries are permitted\n",
        "unexpected SQL policy diagnostic"
    );
    Ok(())
}

#[tokio::test]
async fn given_invalid_row_limits_when_invoking_sql_then_bounds_precede_connection() -> TestResult {
    for limit in ["0", "10001"] {
        let output = command(
            "postgres://unreachable.invalid/inventory",
            "SELECT 1",
            limit,
        )
        .await?;
        check!(
            output.status.code() == Some(1),
            "unexpected status: {:?}",
            output.status
        );
        check!(
            String::from_utf8(output.stdout)?.is_empty(),
            "unexpected stdout"
        );
        check!(
            String::from_utf8(output.stderr)?
                == "aws-inventory: SQL bounds must be positive and no greater than the defaults\n",
            "unexpected bounds diagnostic"
        );
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_float4_when_invoking_sql_then_the_table_shows_its_shortest_decimal() -> TestResult {
    sql_support::run(cli_float4).await
}

async fn cli_float4(fixture: &Fixture) -> TestResult {
    for (sql, expected) in [
        ("SELECT 1.1::float4 AS n", "n  \n---\n1.1\n"),
        ("SELECT 'NaN'::float4 AS n", "n  \n---\nNaN\n"),
    ] {
        let output = command(&fixture.reader_url, sql, "1").await?;
        check!(
            output.status.code() == Some(0),
            "unexpected status: {:?}",
            output.status
        );
        check!(
            String::from_utf8(output.stdout)? == expected,
            "unexpected float output"
        );
        check!(
            String::from_utf8(output.stderr)?.is_empty(),
            "unexpected stderr"
        );
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_expanding_text_when_invoking_sql_then_escaped_output_stays_byte_bounded()
-> TestResult {
    sql_support::run(cli_expanding_text).await
}

async fn cli_expanding_text(fixture: &Fixture) -> TestResult {
    for sql in [
        "SELECT repeat(chr(8203), 1048576) AS n",
        "SELECT repeat(chr(1), 1677722) AS n",
    ] {
        let output = command(&fixture.reader_url, sql, "1").await?;
        check!(
            output.status.code() == Some(1),
            "unexpected status: {:?}",
            output.status
        );
        check!(
            String::from_utf8(output.stdout)?.is_empty(),
            "unexpected stdout"
        );
        check!(
            String::from_utf8(output.stderr)? == "aws-inventory: SQL result exceeds bytes bound\n",
            "unexpected bytes-bound diagnostic"
        );
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_advisory_named_columns_when_invoking_sql_then_harmless_reads_succeed() -> TestResult
{
    sql_support::run(cli_advisory_columns).await
}

async fn cli_advisory_columns(fixture: &Fixture) -> TestResult {
    for sql in [
        "SELECT pg_advisory_note AS n FROM (VALUES (1)) AS r(pg_advisory_note)",
        "SELECT \"pg_advisory_note\" AS n FROM (VALUES (1)) AS r(\"pg_advisory_note\")",
    ] {
        let output = command(&fixture.reader_url, sql, "1").await?;
        check!(
            output.status.code() == Some(0),
            "unexpected status: {:?}",
            output.status
        );
        check!(
            String::from_utf8(output.stdout)? == "n\n-\n1\n",
            "unexpected advisory query output"
        );
        check!(
            String::from_utf8(output.stderr)?.is_empty(),
            "unexpected stderr"
        );
    }
    Ok(())
}

#[tokio::test]
async fn given_non_postgres_path_when_invoking_sql_then_no_database_file_is_created() -> TestResult
{
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("inventory.db");
    check!(!path.exists(), "database file existed before invocation");
    let database = path.to_str().ok_or("non-UTF-8 fixture path")?;
    let output = command(database, "SELECT 1", "1").await?;
    check!(
        output.status.code() == Some(1),
        "unexpected status: {:?}",
        output.status
    );
    check!(
        String::from_utf8(output.stdout)?.is_empty(),
        "unexpected stdout"
    );
    check!(
        String::from_utf8(output.stderr)? == "aws-inventory: invalid PostgreSQL reader URL\n",
        "unexpected URL diagnostic"
    );
    check!(!path.exists(), "invalid URL created a database file");
    Ok(())
}

#[tokio::test]
async fn given_postgres_connection_failure_when_invoking_sql_then_credentials_are_redacted()
-> TestResult {
    let output = command(
        "postgres://sql_user:credential-marker@127.0.0.1:1/inventory",
        "SELECT 1",
        "1",
    )
    .await?;
    check!(
        output.status.code() == Some(1),
        "unexpected status: {:?}",
        output.status
    );
    check!(
        String::from_utf8(output.stderr)? == "aws-inventory: PostgreSQL operation failed\n",
        "unexpected redacted database diagnostic"
    );
    Ok(())
}
