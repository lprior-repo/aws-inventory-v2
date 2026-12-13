use std::time::Duration;

use inventory_engine::inventory::{MAX_COMMIT_BATCH_BYTES, MAX_COMMIT_BATCH_PAGES};
use serde::{Deserialize, Serialize};

use crate::WriterError;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WriterOptions {
    pub lanes: u8,
    pub queue_pages_per_lane: u16,
    pub max_batch_pages: u16,
    pub max_batch_bytes: u64,
    pub max_pending_bytes: u64,
    pub flush_interval_us: u64,
    pub enqueue_timeout_ms: u64,
}

impl Default for WriterOptions {
    fn default() -> Self {
        Self {
            lanes: 2,
            queue_pages_per_lane: 128,
            max_batch_pages: 32,
            max_batch_bytes: 67_108_864,
            max_pending_bytes: 268_435_456,
            flush_interval_us: 5_000,
            enqueue_timeout_ms: 30_000,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Options {
    pub spec: WriterOptions,
    pub lanes: usize,
    pub isolated: &'static [(&'static str, &'static str)],
    pub queue_pages: usize,
    pub max_batch_pages: usize,
    pub max_batch_bytes: usize,
    pub max_pending_bytes: usize,
    pub flush_interval: Duration,
    pub enqueue_timeout: Duration,
}

impl Options {
    pub(crate) fn standalone(
        isolated: &'static [(&'static str, &'static str)],
    ) -> Result<Self, WriterError> {
        let mut spec = WriterOptions::standalone();
        if !isolated.is_empty() {
            spec.lanes = spec
                .lanes
                .checked_add(1)
                .ok_or(WriterError::Options("lane count"))?;
        }
        Ok(Self {
            isolated,
            ..spec.checked()?
        })
    }
}

impl WriterOptions {
    /// A standalone account can drain one full lane per transaction. Keep the
    /// same byte ceilings, flush deadline and lane count as the fleet writer.
    pub fn standalone() -> Self {
        let options = Self::default();
        Self {
            max_batch_pages: options.queue_pages_per_lane,
            ..options
        }
    }

    pub fn validate(self) -> Result<Self, WriterError> {
        self.checked()?;
        Ok(self)
    }

    pub(crate) fn checked(self) -> Result<Options, WriterError> {
        if !(1..=4).contains(&self.lanes)
            || !(1..=4_096).contains(&self.queue_pages_per_lane)
            || !(1..=MAX_COMMIT_BATCH_PAGES).contains(&usize::from(self.max_batch_pages))
        {
            return Err(WriterError::Options("lane, queue, or batch-page bound"));
        }
        let max_batch_bytes = usize::try_from(self.max_batch_bytes)
            .map_err(|_| WriterError::Options("batch bytes do not fit this platform"))?;
        let max_pending_bytes = usize::try_from(self.max_pending_bytes)
            .map_err(|_| WriterError::Options("pending bytes do not fit this platform"))?;
        if !(1_024..=MAX_COMMIT_BATCH_BYTES).contains(&max_batch_bytes)
            || !(max_batch_bytes..=1_073_741_824).contains(&max_pending_bytes)
            || max_pending_bytes > tokio::sync::Semaphore::MAX_PERMITS
            || self.flush_interval_us > 1_000_000
            || !(1..=300_000).contains(&self.enqueue_timeout_ms)
        {
            return Err(WriterError::Options("payload-byte or wait-time bound"));
        }
        Ok(Options {
            spec: self,
            lanes: usize::from(self.lanes),
            isolated: &[],
            queue_pages: usize::from(self.queue_pages_per_lane),
            max_batch_pages: usize::from(self.max_batch_pages),
            max_batch_bytes,
            max_pending_bytes,
            flush_interval: Duration::from_micros(self.flush_interval_us),
            enqueue_timeout: Duration::from_millis(self.enqueue_timeout_ms),
        })
    }
}
