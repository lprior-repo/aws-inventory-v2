use super::*;
use crate::QuerySpec;
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

#[tokio::test]
async fn checkpoint_validation_requires_the_cursor_to_match_completion()
-> Result<(), Box<dyn std::error::Error>> {
    let directory = tempfile::tempdir()?;
    let paths = Paths::new(&directory.path().join("inventory.cborseq")).await?;
    let query = Query::new(QuerySpec::default())?;
    let contract = "a".repeat(64);
    let cursor = Cursor::new(
        &query,
        &contract,
        None,
        &ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse("us-east-1")?,
            kind: Kind::parse("AWS::Example::Kind0")?,
            id: ResourceId::parse("r-1")?,
        },
    )?;
    let mut checkpoint = Checkpoint {
        version: 2,
        output: paths.identity.clone(),
        query: query.fingerprint().to_owned(),
        contract: contract.clone(),
        catalog_digest: "b".repeat(64),
        projection: ExportProjection::Headers,
        bytes: 1,
        rows: 0,
        sha256: "c".repeat(64),
        next: None,
        complete: false,
    };
    let validate =
        |value: &Checkpoint| value.validate(&paths, &query, &contract, ExportProjection::Headers);

    assert_eq!(validate(&checkpoint)?, None);
    checkpoint.next = Some(cursor.as_str().to_owned());
    assert!(matches!(validate(&checkpoint), Err(ReadError::Checkpoint)));
    checkpoint.next = None;

    checkpoint.rows = 1;
    assert!(matches!(validate(&checkpoint), Err(ReadError::Checkpoint)));

    checkpoint.next = Some(cursor.as_str().to_owned());
    assert_eq!(validate(&checkpoint)?, Some(cursor));
    checkpoint.complete = true;
    assert!(matches!(validate(&checkpoint), Err(ReadError::Checkpoint)));

    checkpoint.next = None;
    assert_eq!(validate(&checkpoint)?, None);
    checkpoint.rows = 0;
    assert_eq!(validate(&checkpoint)?, None);
    Ok(())
}
