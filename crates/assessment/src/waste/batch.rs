pub const MAX_BATCH_ROWS: usize = crate::evidence::view::MAX_FINDINGS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum BatchError {
    #[error("assessment input has {actual} rows, maximum is {MAX_BATCH_ROWS}")]
    TooManyRows { actual: usize },
    #[error("assessment batch allocation failed")]
    Allocation,
}

pub(super) fn validate(rows: usize) -> Result<(), BatchError> {
    if rows > MAX_BATCH_ROWS {
        return Err(BatchError::TooManyRows { actual: rows });
    }
    Ok(())
}

pub(super) fn output<T>(rows: usize, per_row: usize) -> Result<Vec<T>, BatchError> {
    validate(rows)?;
    let capacity = rows.checked_mul(per_row).ok_or(BatchError::Allocation)?;
    crate::try_vec_exact(capacity, BatchError::Allocation)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oversized_batches_and_output_overflow_are_rejected_before_reservation() {
        assert_eq!(
            output::<u8>(MAX_BATCH_ROWS + 1, 1),
            Err(BatchError::TooManyRows {
                actual: MAX_BATCH_ROWS + 1
            })
        );
        assert_eq!(output::<u8>(2, usize::MAX), Err(BatchError::Allocation));
        assert!(output::<u8>(MAX_BATCH_ROWS, 2).is_ok());
    }
}
