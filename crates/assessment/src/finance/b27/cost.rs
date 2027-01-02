use super::{
    BillFile, BillSourceIdentity, Cur2CostColumn, Cur2CostEvidence, Cur2CostRowEvidence,
    Cur2CostShardEvidence, LoadedShard, OwnedCur2Row, ReadPlanError, copy_text, record_text,
};
use crate::finance::cur2_adapter::Cur2Line;
use parquet::basic::{ConvertedType, Type as PhysicalType};
use parquet::file::metadata::ParquetMetaData;
use parquet::record::Row;

#[derive(Clone, Copy)]
pub(super) struct CostSchema {
    pub(super) selected_cost_column: Cur2CostColumn,
    pub(super) has_net_unblended_cost: bool,
    pub(super) has_unblended_cost: bool,
}

pub(super) struct SelectedRowCost {
    pub(super) selected_cost_column: Cur2CostColumn,
    pub(super) text: String,
}

pub(super) fn validate_schema(
    metadata: &ParquetMetaData,
    maximum: usize,
) -> Result<CostSchema, ReadPlanError> {
    let fields = metadata.file_metadata().schema().get_fields();
    let mut all_columns_supported = true;
    let mut duplicate_column = false;
    for (index, field) in fields.iter().enumerate() {
        all_columns_supported &= super::decision::supported_column(field.name());
        duplicate_column |= fields
            .iter()
            .skip(index.saturating_add(1))
            .any(|other| other.name() == field.name());
    }
    let required_columns_present = super::CUR2_REQUIRED_COLUMNS
        .iter()
        .all(|required| fields.iter().any(|field| field.name() == *required));
    let has_net_unblended_cost = fields
        .iter()
        .any(|field| field.name() == "line_item_net_unblended_cost");
    let has_unblended_cost = fields
        .iter()
        .any(|field| field.name() == "line_item_unblended_cost");
    if !super::decision::schema_admitted(
        fields.len(),
        maximum,
        super::MAX_CUR2_COLUMNS,
        all_columns_supported,
        required_columns_present,
        has_net_unblended_cost || has_unblended_cost,
    ) || duplicate_column
    {
        return Err(ReadPlanError::SchemaMismatch);
    }
    for field in fields {
        if field.is_group()
            || field.get_physical_type() != PhysicalType::BYTE_ARRAY
            || field.get_basic_info().converted_type() != ConvertedType::UTF8
            || !matches!(
                field.get_basic_info().repetition(),
                parquet::basic::Repetition::REQUIRED | parquet::basic::Repetition::OPTIONAL
            )
            || field.name().len() > super::MAX_CUR2_FIELD_BYTES
        {
            return Err(ReadPlanError::SchemaMismatch);
        }
    }
    Ok(CostSchema {
        selected_cost_column: Cur2CostColumn::preferred(has_net_unblended_cost, has_unblended_cost)
            .ok_or(ReadPlanError::SchemaMismatch)?,
        has_net_unblended_cost,
        has_unblended_cost,
    })
}

pub(super) fn selected_row_cost(record: &Row) -> Result<SelectedRowCost, ReadPlanError> {
    let net = record_text(record, "line_item_net_unblended_cost")?;
    let unblended = record_text(record, "line_item_unblended_cost")?;
    let (selected_cost_column, text) = if let Some(value) = net {
        (Cur2CostColumn::NetUnblendedCost, value)
    } else {
        (
            Cur2CostColumn::UnblendedCost,
            unblended.ok_or(ReadPlanError::InvalidRecord)?,
        )
    };
    Ok(SelectedRowCost {
        selected_cost_column,
        text,
    })
}

pub(super) fn build_evidence(
    loaded: &[LoadedShard],
    ranges: &[(usize, usize)],
    rows: &[OwnedCur2Row],
    files: &[BillFile<'_, '_>],
) -> Result<Cur2CostEvidence, ReadPlanError> {
    if loaded.len() != ranges.len() || loaded.len() != files.len() {
        return Err(ReadPlanError::InvalidRecord);
    }
    let mut shards = crate::try_vec_exact(loaded.len(), ReadPlanError::AllocationFailure)?;
    let mut row_evidence = Vec::new();
    let total_rows = files
        .iter()
        .try_fold(0usize, |total, file| {
            total
                .checked_add(file.lines().len())
                .filter(|count| *count <= super::MAX_CUR2_ROWS)
        })
        .ok_or(ReadPlanError::RowLimit)?;
    if total_rows != rows.len() {
        return Err(ReadPlanError::InvalidRecord);
    }
    row_evidence
        .try_reserve_exact(total_rows)
        .map_err(|_| ReadPlanError::AllocationFailure)?;
    for (shard_index, ((shard, (start, end)), file)) in
        loaded.iter().zip(ranges).zip(files).enumerate()
    {
        let source_rows = rows.get(*start..*end).ok_or(ReadPlanError::InvalidRecord)?;
        let normalized_rows = file.lines();
        let source_row_numbers = file.source_row_numbers();
        if source_rows.len() != shard.row_count
            || normalized_rows.len() != shard.row_count
            || source_row_numbers.len() != shard.row_count
            || file.file_id() != shard.partition
            || file.content_checksum() != shard.sha256
            || file.source_identity() != BillSourceIdentity::ManifestContentChecksum(shard.sha256)
        {
            return Err(ReadPlanError::InvalidRecord);
        }
        shards.push(Cur2CostShardEvidence::from_verified_schema(
            copy_text(&shard.partition)?,
            shard.sha256,
            shard.row_count,
            shard.selected_cost_column,
            shard.has_net_unblended_cost,
            shard.has_unblended_cost,
        ));
        for ((row, source_row_number), normalized) in source_rows
            .iter()
            .zip(source_row_numbers)
            .zip(normalized_rows)
        {
            append_row_evidence(
                &mut row_evidence,
                shard_index,
                row,
                *source_row_number,
                normalized,
            )?;
        }
    }
    Cur2CostEvidence::from_verified_ingestion(shards, row_evidence)
        .ok_or(ReadPlanError::InvalidRecord)
}

fn append_row_evidence(
    row_evidence: &mut Vec<Cur2CostRowEvidence>,
    shard_index: usize,
    row: &OwnedCur2Row,
    source_row_number: usize,
    normalized: &Cur2Line<'_>,
) -> Result<(), ReadPlanError> {
    let selected_amount = row.amount.as_deref().ok_or(ReadPlanError::InvalidRecord)?;
    let selected_currency = row
        .currency
        .as_deref()
        .ok_or(ReadPlanError::InvalidRecord)?;
    let expected_amount = crate::prices::p01::parse_decimal(selected_amount)
        .map_err(|_| ReadPlanError::InvalidRecord)?;
    let expected_currency = crate::prices::p01::Currency::parse(selected_currency)
        .map_err(|_| ReadPlanError::InvalidRecord)?;
    if row.row_number != normalized.row_number()
        || row.row_number != source_row_number
        || normalized.amount().scaled_units() != expected_amount.scaled_units()
        || normalized.amount().currency() != expected_currency
    {
        return Err(ReadPlanError::InvalidRecord);
    }
    row_evidence.push(Cur2CostRowEvidence::from_verified_row(
        shard_index,
        row.row_number,
        row.selected_cost_column,
        normalized.amount(),
    ));
    Ok(())
}
