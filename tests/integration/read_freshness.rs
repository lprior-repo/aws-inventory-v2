use super::read_support::{Fixture, TestResult};
use serde_json::{Value, json};
use tokio::process::Command;

async fn report(fixture: &Fixture, limit: &str) -> TestResult<Value> {
    let result = Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
        .env("INVENTORY_READER_DATABASE_URL", fixture.url())
        .args(["read", "freshness", "--limit", limit])
        .output()
        .await?;
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    Ok(serde_json::from_slice(&result.stdout)?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn bounded_oldest_scopes_keep_global_counts_and_prior_completion() -> TestResult {
    let fixture = Fixture::empty().await?;
    let result = exercise(&fixture).await;
    fixture.finish().await?;
    result
}

async fn exercise(fixture: &Fixture) -> TestResult {
    let empty = report(fixture, "1000").await?;
    assert_eq!(empty["total_scopes"], 0);
    assert_eq!(empty["scopes"], json!([]));
    fixture
        .commit("first", "111111111111", "global", 0, &[], 10)
        .await?;
    fixture
        .commit("second", "111111111111", "us-east-1", 0, &[], 30)
        .await?;
    sqlx::query("INSERT INTO inventory.scope_outcomes SELECT 'retry',scope_key,'failed',20,NULL FROM inventory.scope_outcomes WHERE sweep_id='first' AND observed_at=10")
        .execute(&fixture.pool).await?;
    let bounded = report(fixture, "1").await?;
    let now = bounded["now_ms"]
        .as_i64()
        .ok_or("missing report timestamp")?;
    assert_eq!(bounded["total_scopes"], 2);
    assert_eq!(
        bounded["counts"],
        json!({"complete":1,"partial":0,"inaccessible":0,"unsupported":0,"failed":1,"unobserved":0})
    );
    assert_eq!(
        bounded["scopes"],
        json!([{
            "account":"111111111111", "region":"global", "service":"example", "operation":"ListThings0",
            "has_parent":false, "sweep_id":"retry", "outcome":"failed", "observed_at_ms":20,
            "last_complete_at_ms":10, "age_ms":now-20, "complete_age_ms":now-10
        }])
    );
    Ok(())
}

#[tokio::test]
async fn invalid_limits_fail_before_opening_database() -> TestResult {
    for limit in ["0", "1001"] {
        let result = Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
            .env_remove("INVENTORY_READER_DATABASE_URL")
            .args(["read", "freshness", "--limit", limit])
            .output()
            .await?;
        assert_eq!(result.status.code(), Some(2));
        assert!(result.stdout.is_empty());
        assert!(String::from_utf8(result.stderr)?.contains("--limit"));
    }
    Ok(())
}
