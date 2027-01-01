use super::{Key, KeyRef, MAX_DEPTH, Record, RecordError, ValueKind, ValueRef};
use std::collections::TryReserveError;

const MAP_INDEX_THRESHOLD: usize = 32;
const _: () = assert!(MAP_INDEX_THRESHOLD.is_power_of_two());

mod bounds;
mod encoding;
use bounds::{key_size_ref, owned_key, validate_limits};

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, thiserror::Error)]
pub enum BuildError {
    #[error(transparent)]
    Record(#[from] RecordError),
    #[error("record builder allocation failed")]
    Allocation(#[from] TryReserveError),
    #[error("record builder limit exceeded: {0}")]
    Limit(&'static str),
    #[error("record builder state error: {0}")]
    State(&'static str),
}

struct Entry {
    key: Option<Key>,
    range: std::ops::Range<usize>,
}

struct Frame {
    map: bool,
    parent_key: Option<Key>,
    entries: Vec<Entry>,
    arena: Vec<u8>,
    initial_buffered: usize,
    dense_fields: bool,
    #[cfg(test)]
    comparisons: usize,
}

pub struct RecordBuilder {
    max_bytes: usize,
    max_nodes: usize,
    max_depth: usize,
    buffer_limit: usize,
    buffered: usize,
    nodes: usize,
    frames: Vec<Frame>,
    root: Option<Vec<u8>>,
    failed: bool,
}

impl RecordBuilder {
    pub fn new(max_bytes: usize, max_nodes: usize, max_depth: usize) -> Result<Self, BuildError> {
        validate_limits(max_bytes, max_nodes, max_depth)?;
        let buffer_limit = max_bytes
            .checked_mul(2)
            .ok_or(BuildError::Limit("buffer"))?;
        Ok(Self {
            max_bytes,
            max_nodes,
            max_depth,
            buffer_limit,
            buffered: 0,
            nodes: 0,
            frames: Vec::new(),
            root: None,
            failed: false,
        })
    }

    pub fn begin_map(&mut self, key: Option<KeyRef<'_>>) -> Result<(), BuildError> {
        let result = self.begin_container(key, true);
        self.terminal(result)
    }

    pub fn begin_list(&mut self, key: Option<KeyRef<'_>>) -> Result<(), BuildError> {
        let result = self.begin_container(key, false);
        self.terminal(result)
    }

    pub fn scalar(
        &mut self,
        key: Option<KeyRef<'_>>,
        value: ValueRef<'_>,
    ) -> Result<(), BuildError> {
        let result = self.add_scalar(key, value);
        self.terminal(result)
    }

    pub fn end(&mut self) -> Result<(), BuildError> {
        let result = self.close_container();
        self.terminal(result)
    }

    pub fn finish(self) -> Result<Record, BuildError> {
        if self.failed {
            return Err(BuildError::State("builder is terminally failed"));
        }
        if !self.frames.is_empty() {
            return Err(BuildError::State("containers remain open"));
        }
        let bytes = self.root.ok_or(BuildError::State("root map is missing"))?;
        Ok(Record::from_bytes(bytes)?)
    }

    fn terminal<T>(&mut self, result: Result<T, BuildError>) -> Result<T, BuildError> {
        if result.is_err() {
            self.failed = true;
        }
        result
    }

    fn begin_container(&mut self, key: Option<KeyRef<'_>>, map: bool) -> Result<(), BuildError> {
        self.ensure_active()?;
        self.validate_position(key, map)?;
        self.check_depth()?;
        let key_bytes = key_size_ref(key)?;
        let next_buffered = self.check_buffer(key_bytes)?;
        let parent_key = owned_key(key)?;
        self.count_node()?;
        self.frames.try_reserve(1)?;
        self.buffered = next_buffered;
        let mut entries = Vec::new();
        entries.try_reserve_exact(self.max_nodes.min(16))?;
        let mut arena = Vec::new();
        arena.try_reserve_exact(self.max_bytes.min(192))?;
        self.frames.push(Frame {
            map,
            parent_key,
            entries,
            arena,
            initial_buffered: next_buffered,
            dense_fields: map,
            #[cfg(test)]
            comparisons: 0,
        });
        Ok(())
    }

    fn add_scalar(
        &mut self,
        key: Option<KeyRef<'_>>,
        value: ValueRef<'_>,
    ) -> Result<(), BuildError> {
        self.ensure_active()?;
        if matches!(value.kind(), ValueKind::Map | ValueKind::List) {
            return Err(BuildError::State("container passed as scalar"));
        }
        self.validate_position(key, false)?;
        self.check_value_depth(value)?;
        let key_bytes = key_size_ref(key)?;
        let existing = self.check_buffer(key_bytes)?;
        self.count_node()?;
        let owned = owned_key(key)?;
        let frame = self
            .frames
            .last_mut()
            .ok_or(BuildError::State("missing frame"))?;
        let start = frame.arena.len();
        encoding::scalar(
            &mut frame.arena,
            value,
            self.max_bytes,
            self.buffer_limit,
            existing,
        )?;
        self.buffered = frame.attach(owned, start, existing)?;
        Ok(())
    }

    fn close_container(&mut self) -> Result<(), BuildError> {
        self.ensure_active()?;
        let mut frame = self
            .frames
            .pop()
            .ok_or(BuildError::State("no container to close"))?;
        if frame.map && !frame.dense_fields {
            frame
                .entries
                .sort_unstable_by(|left, right| left.key.cmp(&right.key));
        }
        let payload = self
            .buffered
            .checked_sub(frame.initial_buffered)
            .ok_or(BuildError::State("buffer accounting"))?;
        let mut root = Vec::new();
        let mut parent = self.frames.last_mut();
        let output = match parent {
            Some(ref mut p) => &mut p.arena,
            None => &mut root,
        };
        let start = output.len();
        encoding::container(
            output,
            &frame,
            payload,
            self.max_bytes,
            self.buffer_limit,
            self.buffered,
        )?;
        if let Some(parent) = parent {
            self.buffered = parent.attach(frame.parent_key, start, frame.initial_buffered)?;
        } else {
            self.root = Some(root);
        }
        Ok(())
    }

    fn ensure_active(&self) -> Result<(), BuildError> {
        if self.failed {
            return Err(BuildError::State("builder is terminally failed"));
        }
        Ok(())
    }

    fn validate_position(&self, key: Option<KeyRef<'_>>, root_map: bool) -> Result<(), BuildError> {
        match self.frames.last() {
            Some(frame) if frame.map && key.is_none() => {
                Err(BuildError::State("map child requires a key"))
            }
            Some(frame) if !frame.map && key.is_some() => {
                Err(BuildError::State("list child cannot have a key"))
            }
            Some(_) => Ok(()),
            None if self.root.is_some() => Err(BuildError::State("root already completed")),
            None if key.is_some() => Err(BuildError::State("root cannot have a key")),
            None if !root_map => Err(BuildError::State("root must be a map")),
            None => Ok(()),
        }
    }

    fn check_depth(&self) -> Result<(), BuildError> {
        self.frames
            .len()
            .checked_add(1)
            .filter(|depth| *depth <= self.max_depth && *depth <= MAX_DEPTH)
            .ok_or(BuildError::Limit("depth"))?;
        Ok(())
    }

    fn check_value_depth(&self, value: ValueRef<'_>) -> Result<(), BuildError> {
        if matches!(value, ValueRef::Time(_)) {
            self.check_depth()?;
        }
        Ok(())
    }

    fn check_buffer(&self, added: usize) -> Result<usize, BuildError> {
        self.buffered
            .checked_add(added)
            .filter(|size| *size <= self.buffer_limit)
            .ok_or(BuildError::Limit("buffer"))
    }

    fn count_node(&mut self) -> Result<(), BuildError> {
        let next = self
            .nodes
            .checked_add(1)
            .ok_or(BuildError::Limit("nodes"))?;
        if next > self.max_nodes {
            return Err(BuildError::Limit("nodes"));
        }
        self.nodes = next;
        Ok(())
    }
}

impl Frame {
    #[inline]
    fn attach(
        &mut self,
        key: Option<Key>,
        start: usize,
        existing: usize,
    ) -> Result<usize, BuildError> {
        let end = self.arena.len();
        let length = end
            .checked_sub(start)
            .ok_or(BuildError::State("buffer accounting"))?;
        let entry = Entry {
            key,
            range: start..end,
        };
        Self::validate_entry(self, &entry)?;
        self.entries.try_reserve(1)?;
        self.entries.push(entry);
        self.index_last_entry()?;
        existing
            .checked_add(length)
            .ok_or(BuildError::Limit("buffer"))
    }

    fn validate_entry(frame: &mut Frame, entry: &Entry) -> Result<(), BuildError> {
        if frame.map != entry.key.is_some() {
            return Err(BuildError::State("child key does not match container"));
        }
        let Some(key) = entry.key.as_ref() else {
            return Ok(());
        };
        if frame.dense_fields {
            let field = match key {
                Key::Field(id) => usize::try_from(id.value()).ok(),
                Key::Name(_) => None,
            };
            if field.is_some_and(|id| id <= frame.entries.len()) {
                return Err(BuildError::State("duplicate map key"));
            }
            frame.dense_fields = field.is_some() && field == frame.entries.len().checked_add(1);
            return Ok(());
        }
        if frame.contains_key(key)? {
            return Err(BuildError::State("duplicate map key"));
        }
        Ok(())
    }

    fn index_last_entry(&mut self) -> Result<(), BuildError> {
        let count = self.entries.len();
        if !self.map || self.dense_fields || count < MAP_INDEX_THRESHOLD || !count.is_multiple_of(2)
        {
            return Ok(());
        }
        let (_, merged) = split_last_run(&mut self.entries)?;
        merged.sort_unstable_by(|left, right| left.key.cmp(&right.key));
        Ok(())
    }

    fn contains_key(&mut self, key: &Key) -> Result<bool, BuildError> {
        let mut compare = |entry: &Entry| {
            #[cfg(test)]
            {
                self.comparisons += 1;
            }
            entry.key.as_ref().cmp(&Some(key))
        };
        if self.entries.len() < MAP_INDEX_THRESHOLD {
            return Ok(self.entries.iter().any(|entry| compare(entry).is_eq()));
        }
        let mut pending = self.entries.as_mut_slice();
        for _ in 0..pending.len().count_ones() {
            let (rest, run) = split_last_run(pending)?;
            if run.binary_search_by(&mut compare).is_ok() {
                return Ok(true);
            }
            pending = rest;
        }
        Ok(false)
    }
}

fn split_last_run(entries: &mut [Entry]) -> Result<(&mut [Entry], &mut [Entry]), BuildError> {
    let count = entries.len();
    let width = 1_usize
        .checked_shl(count.trailing_zeros())
        .ok_or(BuildError::State("empty key run"))?;
    let start = count
        .checked_sub(width)
        .ok_or(BuildError::State("invalid key run"))?;
    entries
        .split_at_mut_checked(start)
        .ok_or(BuildError::State("invalid key boundary"))
}
