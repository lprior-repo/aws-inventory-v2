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
        ranges.resize(count, 0..0);
        for (key, entry) in rows {
            append_entry(&mut ranges, &mut entries, key, entry)?;
        }
        Ok(Self { ranges, entries })
    }

    pub(super) fn get(&self, key: Option<usize>) -> &[T] {
        let Some(range) = key.and_then(|item_key| self.ranges.get(item_key)) else {
            return &[];
        };
        let Some(entries) = self.entries.get(range.start..range.end) else {
            return &[];
        };
        entries
    }

    pub(super) const fn len(&self) -> usize {
        self.entries.len()
    }
}

fn append_entry<T>(
    ranges: &mut [Range<usize>],
    entries: &mut Vec<T>,
    key: usize,
    entry: T,
) -> Result<(), ExecutionIndexError> {
    let range = ranges
        .get_mut(key)
        .ok_or(ExecutionIndexError::Inconsistent)?;
    if range.start == range.end {
        range.start = entries.len();
    }
    entries.push(entry);
    range.end = entries.len();
    Ok(())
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
