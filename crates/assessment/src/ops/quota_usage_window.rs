use thiserror::Error;

use time::{OffsetDateTime, UtcOffset};

use super::quota_value::{QuotaQuantity, QuotaUnit};

mod decision;
#[cfg(kani)]
mod proofs;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UtcWindow {
    start: OffsetDateTime,
    end: OffsetDateTime,
}

impl UtcWindow {
    pub fn new(start: OffsetDateTime, end: OffsetDateTime) -> Result<Self, QuotaUsageWindowError> {
        if start > end {
            return Err(QuotaUsageWindowError::InvalidWindow);
        }
        let start = start
            .checked_to_offset(UtcOffset::UTC)
            .ok_or(QuotaUsageWindowError::UtcConversionOutOfRange)?;
        let end = end
            .checked_to_offset(UtcOffset::UTC)
            .ok_or(QuotaUsageWindowError::UtcConversionOutOfRange)?;
        Ok(Self { start, end })
    }

    pub fn start(&self) -> OffsetDateTime {
        self.start
    }

    pub fn end(&self) -> OffsetDateTime {
        self.end
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuotaUsagePoint {
    timestamp: OffsetDateTime,
    usage: Option<QuotaQuantity>,
}

impl QuotaUsagePoint {
    pub const fn new(timestamp: OffsetDateTime, usage: Option<QuotaQuantity>) -> Self {
        Self { timestamp, usage }
    }

    pub const fn timestamp(&self) -> OffsetDateTime {
        self.timestamp
    }

    pub const fn usage(&self) -> Option<QuotaQuantity> {
        self.usage
    }
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum QuotaUsageWindowError {
    #[error("quota usage window start is after its end")]
    InvalidWindow,
    #[error("quota usage window endpoint cannot be represented in UTC")]
    UtcConversionOutOfRange,
    #[error("quota usage window selection allocation failed")]
    Allocation,
}

#[derive(Debug)]
pub struct QuotaUsageWindow<'a> {
    window: UtcWindow,
    unit: &'a QuotaUnit,
    selected: Vec<decision::IndexedRow<'a, QuotaUsagePoint>>,
}

impl<'a> QuotaUsageWindow<'a> {
    pub const fn window(&self) -> &UtcWindow {
        &self.window
    }

    pub const fn unit(&self) -> &'a QuotaUnit {
        self.unit
    }

    pub fn observation_count(&self) -> usize {
        self.selected.len()
    }

    pub fn observations(&self) -> impl Iterator<Item = &'a QuotaUsagePoint> + '_ {
        self.selected.iter().map(|selected| selected.point)
    }
}

pub fn select_quota_usage_window<'a>(
    unit: &'a QuotaUnit,
    points: &'a [QuotaUsagePoint],
    window: UtcWindow,
) -> Result<QuotaUsageWindow<'a>, QuotaUsageWindowError> {
    let selected = decision::project_rows(
        points,
        window.start.unix_timestamp_nanos(),
        window.end.unix_timestamp_nanos(),
        |point| point.timestamp.unix_timestamp_nanos(),
    )
    .map_err(|()| QuotaUsageWindowError::Allocation)?;

    Ok(QuotaUsageWindow {
        window,
        unit,
        selected,
    })
}
