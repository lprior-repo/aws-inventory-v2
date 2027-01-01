use super::BillError;
use crate::finance::cur2_adapter::Cur2Line;
use sha2::{Digest, Sha256};

pub(super) fn source_rows<'rows, 'data>(
    file_id: &'rows str,
    lines: &[Cur2Line<'data>],
) -> Result<Vec<usize>, BillError<'rows>> {
    let mut row_numbers = crate::try_vec_exact(lines.len(), BillError::AllocationFailure)?;
    row_numbers.extend(lines.iter().map(|line| line.row_number()));
    row_numbers.sort_unstable();
    reject_duplicate_rows(file_id, &row_numbers, |row_number| *row_number)?;
    Ok(row_numbers)
}

pub(super) fn fingerprints<'rows, 'data>(
    file_id: &'rows str,
    lines: &[Cur2Line<'data>],
) -> Result<([u8; 32], Vec<usize>), BillError<'rows>> {
    let mut identified_rows = crate::try_vec_exact(lines.len(), BillError::AllocationFailure)?;
    for line in lines {
        identified_rows.push((line.row_number(), row_digest(line)?));
    }
    identified_rows.sort_unstable_by_key(|(row_number, _)| *row_number);
    reject_duplicate_rows(file_id, &identified_rows, |(row_number, _)| *row_number)?;
    let mut hasher = Sha256::new();
    hasher.update(b"inventory-assessment-bill-source-v1");
    update_length(&mut hasher, identified_rows.len())?;
    for (row_number, identity) in &identified_rows {
        update_number(&mut hasher, *row_number)?;
        hasher.update(identity);
    }
    let row_numbers = identified_rows
        .into_iter()
        .map(|(row_number, _)| row_number)
        .collect();
    Ok((hasher.finalize().into(), row_numbers))
}

fn row_digest<'rows>(line: &Cur2Line<'_>) -> Result<[u8; 32], BillError<'rows>> {
    let mut hasher = Sha256::new();
    hasher.update(b"inventory-assessment-bill-row-v1");
    update_text(&mut hasher, line.line_item_type())?;
    update_optional_text(&mut hasher, line.reservation_arn())?;
    update_text(&mut hasher, line.usage_interval().start())?;
    update_text(&mut hasher, line.usage_interval().end())?;
    update_signed(&mut hasher, line.usage_amount().scaled_units());
    let normalized = line.normalized();
    update_text(&mut hasher, normalized.payer_account())?;
    update_optional_text(&mut hasher, normalized.usage_account())?;
    update_text(&mut hasher, normalized.region())?;
    update_text(&mut hasher, normalized.service())?;
    update_text(&mut hasher, normalized.usage())?;
    update_text(&mut hasher, normalized.period())?;
    hasher.update(line.currency().code());
    update_signed(&mut hasher, line.amount().scaled_units());
    update_optional_text(&mut hasher, line.resource_id())?;
    Ok(hasher.finalize().into())
}

fn update_optional_text<'rows>(
    hasher: &mut Sha256,
    value: Option<&str>,
) -> Result<(), BillError<'rows>> {
    match value {
        Some(present_value) => {
            hasher.update([1]);
            update_text(hasher, present_value)
        }
        None => {
            hasher.update([0]);
            Ok(())
        }
    }
}

fn reject_duplicate_rows<'rows, T>(
    file_id: &'rows str,
    rows: &[T],
    row_number: impl Fn(&T) -> usize,
) -> Result<(), BillError<'rows>> {
    for pair in rows.windows(2) {
        if let [left, right] = pair {
            let right_number = row_number(right);
            if row_number(left) == right_number {
                return Err(BillError::DuplicateSourceRow {
                    file_id,
                    row_number: right_number,
                });
            }
        }
    }
    Ok(())
}

fn update_text<'rows>(hasher: &mut Sha256, value: &str) -> Result<(), BillError<'rows>> {
    update_length(hasher, value.len())?;
    hasher.update(value.as_bytes());
    Ok(())
}

fn update_number<'rows>(hasher: &mut Sha256, value: usize) -> Result<(), BillError<'rows>> {
    let converted_value = u128::try_from(value).map_err(|_| BillError::SourceIdentityOverflow)?;
    hasher.update(converted_value.to_le_bytes());
    Ok(())
}

fn update_length<'rows>(hasher: &mut Sha256, length: usize) -> Result<(), BillError<'rows>> {
    update_number(hasher, length)
}

fn update_signed(hasher: &mut Sha256, value: i128) {
    hasher.update(value.to_le_bytes());
}
