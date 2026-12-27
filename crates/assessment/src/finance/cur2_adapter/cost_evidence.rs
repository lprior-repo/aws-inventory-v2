use crate::prices::p01::Money;

const MAX_COST_EVIDENCE_ROWS: usize = super::MAX_CUR2_ROWS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cur2CostColumn {
    NetUnblendedCost,
    UnblendedCost,
}

impl Cur2CostColumn {
    pub(crate) const fn preferred(
        has_net_unblended_cost: bool,
        has_unblended_cost: bool,
    ) -> Option<Self> {
        if has_net_unblended_cost {
            Some(Self::NetUnblendedCost)
        } else if has_unblended_cost {
            Some(Self::UnblendedCost)
        } else {
            None
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cur2CostShardEvidence {
    partition: String,
    source_checksum: [u8; 32],
    row_count: usize,
    selected_cost_column: Cur2CostColumn,
    has_net_unblended_cost: bool,
    has_unblended_cost: bool,
}

impl Cur2CostShardEvidence {
    read_fields! {
        borrow partition: &str;
        const_value source_checksum: [u8; 32];
        const_value row_count: usize;
        const_value selected_cost_column: Cur2CostColumn;
        const_value has_net_unblended_cost: bool;
        const_value has_unblended_cost: bool;
    }

    pub(crate) fn from_verified_schema(
        partition: String,
        source_checksum: [u8; 32],
        row_count: usize,
        selected_cost_column: Cur2CostColumn,
        has_net_unblended_cost: bool,
        has_unblended_cost: bool,
    ) -> Self {
        Self {
            partition,
            source_checksum,
            row_count,
            selected_cost_column,
            has_net_unblended_cost,
            has_unblended_cost,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cur2CostRowEvidence {
    shard_index: usize,
    source_row_number: usize,
    selected_cost_column: Cur2CostColumn,
    amount: Money,
}

impl Cur2CostRowEvidence {
    read_fields! {
        const_take shard_index: usize;
        const_take source_row_number: usize;
        const_take selected_cost_column: Cur2CostColumn;
        const_take amount: Money;
    }

    pub(crate) const fn from_verified_row(
        shard_index: usize,
        source_row_number: usize,
        selected_cost_column: Cur2CostColumn,
        amount: Money,
    ) -> Self {
        Self {
            shard_index,
            source_row_number,
            selected_cost_column,
            amount,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cur2CostEvidence {
    shards: Vec<Cur2CostShardEvidence>,
    rows: Vec<Cur2CostRowEvidence>,
}

impl Cur2CostEvidence {
    pub fn shards(&self) -> &[Cur2CostShardEvidence] {
        &self.shards
    }
    pub fn rows(&self) -> &[Cur2CostRowEvidence] {
        &self.rows
    }

    pub fn selected_cost_column(&self) -> Option<Cur2CostColumn> {
        let first = self.shards.first()?.selected_cost_column;
        self.shards
            .iter()
            .all(|shard| shard.selected_cost_column == first)
            .then_some(first)
    }

    pub fn metric(&self) -> Option<Cur2CostColumn> {
        let Some(first) = self.rows.first() else {
            return self.selected_cost_column();
        };
        self.rows
            .iter()
            .all(|row| row.selected_cost_column == first.selected_cost_column)
            .then_some(first.selected_cost_column)
    }

    pub(crate) fn from_verified_ingestion(
        shards: Vec<Cur2CostShardEvidence>,
        rows: Vec<Cur2CostRowEvidence>,
    ) -> Option<Self> {
        if shards.is_empty() {
            return None;
        }
        for shard in &shards {
            let preferred =
                Cur2CostColumn::preferred(shard.has_net_unblended_cost, shard.has_unblended_cost)?;
            if shard.selected_cost_column != preferred || shard.partition.is_empty() {
                return None;
            }
        }
        if rows.len() > MAX_COST_EVIDENCE_ROWS {
            return None;
        }
        let mut row_cursor = 0usize;
        for (shard_index, shard) in shards.iter().enumerate() {
            let row_end = row_cursor.checked_add(shard.row_count)?;
            let shard_rows = rows.get(row_cursor..row_end)?;
            for (row_offset, row) in shard_rows.iter().enumerate() {
                let expected_row_number = row_offset.checked_add(1)?;
                let selected_column_present = match row.selected_cost_column {
                    Cur2CostColumn::NetUnblendedCost => shard.has_net_unblended_cost,
                    Cur2CostColumn::UnblendedCost => shard.has_unblended_cost,
                };
                if row.shard_index != shard_index
                    || !selected_column_present
                    || row.source_row_number != expected_row_number
                {
                    return None;
                }
            }
            row_cursor = row_end;
        }
        if row_cursor != rows.len() {
            return None;
        }
        Some(Self { shards, rows })
    }
}
