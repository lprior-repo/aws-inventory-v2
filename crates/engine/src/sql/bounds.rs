#[derive(Debug, thiserror::Error)]
pub enum BoundsError {
    #[error("SQL bounds must be positive and no larger than the server defaults")]
    InvalidBounds,
    #[error("SQL result exceeds {bound} bound")]
    ResultTooLarge { bound: &'static str },
}

pub(crate) const MAX_QUERY_ROWS: usize = 10_000;
pub(crate) const MAX_QUERY_BYTES: usize = 8_388_608;
pub(crate) const MAX_QUERY_COLUMNS: usize = 256;
pub(crate) const MAX_QUERY_CELLS: usize = 100_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub rows: usize,
    pub bytes: usize,
    pub cells: usize,
    pub columns: usize,
    pub millis: u64,
}

impl Default for Bounds {
    fn default() -> Self {
        Self {
            rows: MAX_QUERY_ROWS,
            bytes: MAX_QUERY_BYTES,
            cells: MAX_QUERY_CELLS,
            columns: MAX_QUERY_COLUMNS,
            millis: 5_000,
        }
    }
}

impl Bounds {
    pub fn validate(self) -> Result<(), BoundsError> {
        let defaults = Self::default();
        if self.rows == 0
            || self.rows > defaults.rows
            || self.bytes == 0
            || self.bytes > defaults.bytes
            || self.cells == 0
            || self.cells > defaults.cells
            || self.columns == 0
            || self.columns > defaults.columns
            || self.millis == 0
            || self.millis > defaults.millis
        {
            return Err(BoundsError::InvalidBounds);
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct Budget {
    bounds: Bounds,
    rows: usize,
    bytes: usize,
    cells: usize,
}

impl Budget {
    pub fn new(bounds: Bounds) -> Result<Self, BoundsError> {
        bounds.validate()?;
        Ok(Self {
            bounds,
            rows: 0,
            bytes: 0,
            cells: 0,
        })
    }

    pub fn charge_columns<'a>(
        &mut self,
        names: impl IntoIterator<Item = &'a str>,
    ) -> Result<(), BoundsError> {
        names.into_iter().enumerate().try_for_each(|(index, name)| {
            charge(index, 1, self.bounds.columns, "columns")?;
            self.charge_bytes(name.len())
        })
    }

    pub fn charge_row(&mut self, columns: usize) -> Result<(), BoundsError> {
        let rows = charge(self.rows, 1, self.bounds.rows, "rows")?;
        let cells = charge(self.cells, columns, self.bounds.cells, "cells")?;
        self.rows = rows;
        self.cells = cells;
        Ok(())
    }

    pub fn charge_bytes(&mut self, bytes: usize) -> Result<(), BoundsError> {
        self.bytes = charge(self.bytes, bytes, self.bounds.bytes, "bytes")?;
        Ok(())
    }
}

fn charge(
    used: usize,
    amount: usize,
    limit: usize,
    bound: &'static str,
) -> Result<usize, BoundsError> {
    used.checked_add(amount)
        .filter(|total| *total <= limit)
        .ok_or(BoundsError::ResultTooLarge { bound })
}
