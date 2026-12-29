use super::{PendingProjection, ProjectionAck, StoreError, decode_resource, resource_bytes};

pub(super) struct AckBatch {
    pub(super) keys: Vec<Vec<u8>>,
    pub(super) revisions: Vec<i64>,
}

pub(super) fn ack_batch(acks: &[ProjectionAck]) -> Result<AckBatch, StoreError> {
    if acks.len() > usize::from(crate::inventory::MAX_PROJECTION_BATCH) {
        return Err(StoreError::Invalid("projection ack batch exceeds bounds"));
    }
    let mut keys = Vec::with_capacity(acks.len());
    let mut revisions = Vec::with_capacity(acks.len());
    for ack in acks {
        let key = ack.key.as_ref().ok_or(StoreError::Invalid(
            "rebuild requires a separate acknowledgement",
        ))?;
        if ack.revision < 1 {
            return Err(StoreError::Invalid("projection revision must be positive"));
        }
        keys.push(resource_bytes(key)?);
        revisions.push(ack.revision);
    }
    Ok(AckBatch { keys, revisions })
}

pub(super) fn acknowledged(affected: i64, accounting_writes: i64) -> Result<u64, StoreError> {
    if accounting_writes != 0 && accounting_writes != 1 {
        return Err(StoreError::Invalid("invalid outbox accounting result"));
    }
    u64::try_from(affected).map_err(|_| StoreError::Invalid("negative outbox acknowledgment count"))
}

pub(super) fn pending(
    key: Option<&[u8]>,
    revision: i64,
    deleted: bool,
) -> Result<PendingProjection, StoreError> {
    Ok(PendingProjection {
        key: key.map(decode_resource).transpose()?,
        revision,
        deleted,
        full_rebuild: key.is_none(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

    #[test]
    fn batch_preserves_key_revision_pairs_and_rejects_rebuilds() {
        let key = ResourceKey {
            account: AccountId::parse("123456789012").unwrap_or_else(|_| unreachable!()),
            region: Region::Global,
            kind: Kind::parse("AWS::Example::Thing").unwrap_or_else(|_| unreachable!()),
            id: ResourceId::parse("item").unwrap_or_else(|_| unreachable!()),
        };
        let ack = ProjectionAck {
            key: Some(key),
            revision: 7,
        };
        let batch = ack_batch(std::slice::from_ref(&ack)).unwrap_or_else(|_| unreachable!());
        assert_eq!(batch.revisions, [7]);
        let mapped = pending(batch.keys.first().map(Vec::as_slice), 7, true);
        assert!(
            matches!(mapped, Ok(item) if item.key == ack.key && item.deleted && !item.full_rebuild)
        );
        assert!(ack_batch(&[ProjectionAck { revision: 0, ..ack }]).is_err());
        assert!(
            ack_batch(&[ProjectionAck {
                key: None,
                revision: 7
            }])
            .is_err()
        );
        assert!(
            matches!(pending(None, 7, false), Ok(item) if item.full_rebuild && item.key.is_none())
        );
        assert!(pending(Some(&[]), 7, false).is_err());
    }

    #[test]
    fn only_valid_accounting_updates_allow_acknowledgement() {
        assert!(matches!(acknowledged(1, 1), Ok(1)));
        assert!(matches!(acknowledged(0, 0), Ok(0)));
        assert!(acknowledged(-1, 1).is_err());
        assert!(acknowledged(1, 2).is_err());
    }
}
