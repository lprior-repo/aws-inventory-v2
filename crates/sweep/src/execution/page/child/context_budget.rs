#[cfg(test)]
use super::Record;
use super::{DiscoveryContext, SweepError};

#[path = "charge_math.rs"]
mod charge_math;

pub(crate) const MAX_PAGE_CONTEXT_BYTES: usize = 32 * 1024 * 1024;

#[cfg(test)]
pub(crate) struct Rows<'a> {
    pub items: &'a [Record],
    pub offset: usize,
}

pub(crate) struct PageContextBudget {
    used: usize,
    skipped_requests: u64,
}

impl PageContextBudget {
    pub(crate) fn new(ancestry: &DiscoveryContext, total_rows: usize) -> Result<Self, SweepError> {
        let inherited = ancestry
            .encoded_len()
            .map_err(|_| SweepError::Operation("discovery ancestry exceeds bounds"))?;
        inherited
            .checked_mul(total_rows)
            .filter(|total| *total <= MAX_PAGE_CONTEXT_BYTES)
            .ok_or(SweepError::Operation(
                "page discovery contexts exceed the aggregate byte bound",
            ))?;
        Ok(Self {
            used: 0,
            skipped_requests: 0,
        })
    }

    pub(crate) fn charge(&mut self, bytes: usize) -> Result<(), SweepError> {
        let (next, accepted) = charge_math::charge_bytes(self.used, bytes, MAX_PAGE_CONTEXT_BYTES);
        if !accepted {
            return Err(SweepError::Operation(
                "page discovery contexts exceed the aggregate byte bound",
            ));
        }
        self.used = next;
        Ok(())
    }

    pub(crate) fn skip_request(&mut self) {
        self.skipped_requests = self.skipped_requests.saturating_add(1);
    }

    pub(crate) fn skipped_requests(&self) -> u64 {
        self.skipped_requests
    }
}

#[cfg(test)]
mod tests;
