use super::ExecutionIndexError;
use std::ops::Range;

pub(super) struct Adjacency<T> {
    ranges: Vec<Range<usize>>,
    entries: Vec<T>,
}

impl<T: Copy + Ord> Adjacency<T> {
    pub(super) fn from_rows(
        count: usize,
        mut rows: Vec<(usize, T)>,
    ) -> Result<Self, ExecutionIndexError> {
        rows.sort_unstable();
        rows.dedup();
        if rows.last().is_some_and(|row| row.0 >= count) {
            return Err(ExecutionIndexError::Inconsistent);
        }
        let mut ranges = Vec::new();
        ranges.try_reserve_exact(count)?;
        let mut entries = Vec::new();
        entries.try_reserve_exact(rows.len())?;
        let mut rows_iter = rows.into_iter().peekable();
        for key in 0..count {
            let start = entries.len();
            while rows_iter.peek().is_some_and(|row| row.0 == key) {
                if let Some((_, entry)) = rows_iter.next() {
                    entries.push(entry);
                }
            }
            ranges.push(start..entries.len());
        }
        Ok(Self { ranges, entries })
    }

    pub(super) fn get(&self, key: Option<usize>) -> &[T] {
        key.and_then(|item_key| self.ranges.get(item_key))
            .and_then(|range| self.entries.get(range.clone()))
            .unwrap_or(&[])
    }

    pub(super) const fn len(&self) -> usize {
        self.entries.len()
    }
}

pub(super) fn push<T>(
    values: &mut Vec<T>,
    value: T,
    limit: usize,
    name: &'static str,
) -> Result<(), ExecutionIndexError> {
    if values.len() >= limit {
        return Err(ExecutionIndexError::Bounds(name));
    }
    values.try_reserve(1)?;
    values.push(value);
    Ok(())
}
