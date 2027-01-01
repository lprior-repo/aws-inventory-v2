use super::{Checkpoint, ExportProjection, encode_checkpoint};
use crate::ReadError;

fn sample_checkpoint() -> Checkpoint {
    Checkpoint {
        version: 2,
        output: "out.cbor".into(),
        query: "query".into(),
        contract: "contract".into(),
        catalog_digest: "a".repeat(64),
        projection: ExportProjection::Headers,
        bytes: 4096,
        rows: 17,
        sha256: "b".repeat(64),
        next: Some("cursor".into()),
        complete: false,
    }
}

#[test]
fn encode_roundtrip_preserves_checkpoint_exactly() -> Result<(), ReadError> {
    let finished = Checkpoint {
        projection: ExportProjection::Records,
        complete: true,
        next: None,
        ..sample_checkpoint()
    };
    for original in [sample_checkpoint(), finished] {
        let bytes = encode_checkpoint(&original)?;
        let mut remaining = bytes.as_slice();
        let decoded: Checkpoint =
            ciborium::de::from_reader(&mut remaining).map_err(|_| ReadError::Checkpoint)?;
        assert!(remaining.is_empty());
        assert_eq!(decoded.version, original.version);
        assert_eq!(decoded.output, original.output);
        assert_eq!(decoded.query, original.query);
        assert_eq!(decoded.contract, original.contract);
        assert_eq!(decoded.catalog_digest, original.catalog_digest);
        assert_eq!(decoded.projection, original.projection);
        assert_eq!(decoded.bytes, original.bytes);
        assert_eq!(decoded.rows, original.rows);
        assert_eq!(decoded.sha256, original.sha256);
        assert_eq!(decoded.next, original.next);
        assert_eq!(decoded.complete, original.complete);
        assert_eq!(encode_checkpoint(&decoded)?, bytes);
    }
    Ok(())
}

#[test]
fn identical_checkpoints_encode_deterministically() -> Result<(), ReadError> {
    let mut checkpoint = sample_checkpoint();
    let bytes = encode_checkpoint(&checkpoint)?;
    assert_eq!(encode_checkpoint(&sample_checkpoint())?, bytes);
    checkpoint.rows = 18;
    assert_ne!(encode_checkpoint(&checkpoint)?, bytes);
    Ok(())
}

#[test]
fn encoded_budget_includes_cbor_overhead() -> Result<(), ReadError> {
    let mut checkpoint = Checkpoint {
        output: "x".repeat(1024),
        ..sample_checkpoint()
    };
    let initial = encode_checkpoint(&checkpoint)?;
    let padding = 65_536usize
        .checked_sub(initial.len())
        .ok_or(ReadError::Checkpoint)?;
    checkpoint.output.push_str(&"x".repeat(padding));
    assert_eq!(encode_checkpoint(&checkpoint)?.len(), 65_536);
    checkpoint.output.push('x');
    assert!(matches!(
        encode_checkpoint(&checkpoint),
        Err(ReadError::Checkpoint)
    ));
    checkpoint.output = "x".repeat(65_536);
    assert!(matches!(
        encode_checkpoint(&checkpoint),
        Err(ReadError::Checkpoint)
    ));
    Ok(())
}
