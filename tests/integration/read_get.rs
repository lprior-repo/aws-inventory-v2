#[path = "../../crates/inventory-read/tests/postgres_support/mod.rs"]
mod support;

use std::process::Output;
use support::{Fixture, TestResult};

async fn get(fixture: &Fixture, id: &str, budget: &str) -> TestResult<Output> {
    let target = support::root();
    Ok(
        tokio::process::Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
            .env("INVENTORY_READER_DATABASE_URL", fixture.url())
            .args([
                "read",
                "get",
                "--account",
                &target.account,
                "--region",
                &target.region,
                "--kind",
                &target.kind,
                "--id",
                id,
                "--max-record-bytes",
                budget,
            ])
            .output()
            .await?,
    )
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn exact_identity_returns_stored_bytes_without_partial_or_near_matches() -> TestResult {
    let fixture = Fixture::new().await?;
    let result = exercise(&fixture).await;
    fixture.finish().await?;
    result
}

async fn exercise(fixture: &Fixture) -> TestResult {
    // The same ID exists in other Regions and accounts, but with different records.
    let found = get(fixture, "shared", "1024").await?;
    assert!(
        found.status.success(),
        "{}",
        String::from_utf8_lossy(&found.stderr)
    );
    let row: serde_json::Value = serde_json::from_slice(&found.stdout)?;
    assert_eq!(row["region"], "global");
    assert_eq!(
        row["record_cbor_hex"],
        base16ct::lower::encode_string(support::record("shared", 10)?.as_bytes())
    );
    let missing = get(fixture, "share", "1024").await?;
    assert_eq!(missing.status.code(), Some(1));
    assert!(missing.stdout.is_empty());
    assert!(String::from_utf8(missing.stderr)?.contains("resource not found"));

    sqlx::query("INSERT INTO inventory.tags(account,region,kind,id,tag_key,tag_value) VALUES('111111111111','global','AWS::Example::Kind0','shared','large',repeat('a',2048))")
        .execute(&fixture.pool).await?;
    let oversized = get(fixture, "shared", "1024").await?;
    assert_eq!(oversized.status.code(), Some(1));
    assert!(oversized.stdout.is_empty());
    assert!(String::from_utf8(oversized.stderr)?.contains("retained-byte budget"));
    let tagged = get(fixture, "shared", "4096").await?;
    assert!(tagged.status.success());
    let row: serde_json::Value = serde_json::from_slice(&tagged.stdout)?;
    assert_eq!(
        row["tags"],
        serde_json::json!([["large", "a".repeat(2048)]])
    );
    Ok(())
}
