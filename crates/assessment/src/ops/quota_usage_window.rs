use thiserror::Error;
#[cfg(inventory_verus)]
use vstd::prelude::*;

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

#[cfg_attr(inventory_verus, verus_verify)]
struct ObservationIter<'rows, 'points> {
    rows: &'rows [decision::IndexedRow<'points, QuotaUsagePoint>],
    next_index: usize,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl<'rows, 'points> Iterator for ObservationIter<'rows, 'points> {
    type Item = &'points QuotaUsagePoint;

    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        self.rows@ == old(self).rows@,
        match result {
            Some(point) => old(self).next_index as int < old(self).rows@.len()
                && self.next_index as int == old(self).next_index as int + 1
                && point == old(self).rows@[old(self).next_index as int].point
                && (old(self).rows@[old(self).next_index as int].key.timestamp_ns
                    == point_timestamp_ns(
                        old(self).rows@[old(self).next_index as int].point,
                    ) ==> point_timestamp_ns(point)
                        == old(self).rows@[old(self).next_index as int].key.timestamp_ns),
            None => self.next_index == old(self).next_index
                && old(self).next_index as int >= old(self).rows@.len(),
        },
    ))]
    fn next(&mut self) -> Option<Self::Item> {
        let row = self.rows.get(self.next_index)?;
        #[cfg(inventory_verus)]
        proof! {
            assert(self.next_index as int < self.rows@.len());
            assert(self.rows@.len() <= usize::MAX as int);
            assert(self.next_index < usize::MAX);
        }
        let point = row.point;
        self.next_index = self.next_index.checked_add(1)?;
        Some(point)
    }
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

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.rows@ == self.selected@ && result.next_index == 0
            && (decision::timestamp_ordered(self.selected@)
                ==> decision::timestamp_ordered(result.rows@))
            && forall|i: int| #![trigger result.rows@[i]]
                0 <= i < result.rows@.len()
                    && self.selected@[i].key.timestamp_ns
                        == point_timestamp_ns(self.selected@[i].point)
                    ==> result.rows@[i].key.timestamp_ns
                        == point_timestamp_ns(result.rows@[i].point),
    ))]
    pub fn observations(&self) -> impl Iterator<Item = &'a QuotaUsagePoint> + '_ {
        self.observation_iter()
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.rows@ == self.selected@ && result.next_index == 0
            && (decision::timestamp_ordered(self.selected@)
                ==> decision::timestamp_ordered(result.rows@))
            && forall|i: int| #![trigger result.rows@[i]]
                0 <= i < result.rows@.len()
                    && self.selected@[i].key.timestamp_ns
                        == point_timestamp_ns(self.selected@[i].point)
                    ==> result.rows@[i].key.timestamp_ns
                        == point_timestamp_ns(result.rows@[i].point),
    ))]
    fn observation_iter(&self) -> ObservationIter<'_, 'a> {
        ObservationIter {
            rows: &self.selected,
            next_index: 0,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == point.timestamp.unix_timestamp_nanos(),
))]
fn point_timestamp_ns(point: &QuotaUsagePoint) -> i128 {
    point.timestamp.unix_timestamp_nanos()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    ensures
        match result {
            Ok(rows) => decision::sorted_suffix(rows@, 0)
                && decision::timestamp_ordered(rows@)
                && rows@.to_multiset() == decision::projection(
                    point_timestamp_ns,
                    points@.as_ref(),
                    start,
                    end,
                    points@.len(),
                ).to_multiset()
                && (decision::no_matches(
                    point_timestamp_ns,
                    points@.as_ref(),
                    start,
                    end,
                ) ==> rows@.len() == 0)
                && forall|i: int| #![trigger rows@[i]] 0 <= i < rows@.len() ==> {
                    let row = rows@[i];
                    let source = row.key.source_index as int;
                    &&& source < points@.as_ref().len()
                    &&& row.point == points@.as_ref()[source]
                    &&& row.key.timestamp_ns == point_timestamp_ns(row.point)
                    &&& decision::in_window(row.key.timestamp_ns, start, end)
                },
            Err(()) => !decision::no_matches(
                point_timestamp_ns,
                points@.as_ref(),
                start,
                end,
            ),
        },
))]
fn project_quota_usage_points<'a>(
    points: &'a [QuotaUsagePoint],
    start: i128,
    end: i128,
) -> Result<Vec<decision::IndexedRow<'a, QuotaUsagePoint>>, ()> {
    #[cfg(inventory_verus)]
    proof! {
        assert forall|i: int| 0 <= i < points@.len() implies
            #[trigger] call_requires(
                point_timestamp_ns,
                (points@.as_ref()[i],),
            ) by {};
        assert forall|point: &'a QuotaUsagePoint, ns: i128, other: i128|
            #![trigger
                call_ensures(point_timestamp_ns, (point,), ns),
                call_ensures(point_timestamp_ns, (point,), other)
            ]
            call_ensures(point_timestamp_ns, (point,), ns)
                && call_ensures(point_timestamp_ns, (point,), other)
                ==> ns == other by {
            assert(ns == point.timestamp.unix_timestamp_nanos());
            assert(other == point.timestamp.unix_timestamp_nanos());
        }
    }
    decision::project_rows(points, start, end, point_timestamp_ns)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Ok(selection) =>
            selection.selected@.to_multiset() == decision::projection(
                point_timestamp_ns,
                points@.as_ref(),
                window.start.unix_timestamp_nanos(),
                window.end.unix_timestamp_nanos(),
                points@.len(),
            ).to_multiset()
            && (decision::no_matches(
                point_timestamp_ns,
                points@.as_ref(),
                window.start.unix_timestamp_nanos(),
                window.end.unix_timestamp_nanos(),
            ) ==> selection.selected@.len() == 0)
            && decision::timestamp_ordered(selection.selected@)
            && decision::sorted_suffix(selection.selected@, 0)
            && forall|i: int| #![trigger selection.selected@[i]]
                0 <= i < selection.selected@.len() ==> {
                    let row = selection.selected@[i];
                    let source = row.key.source_index as int;
                    &&& source < points@.as_ref().len()
                    &&& row.point == points@.as_ref()[source]
                    &&& row.key.timestamp_ns == point_timestamp_ns(row.point)
                    &&& window.start.unix_timestamp_nanos() <= row.key.timestamp_ns
                    &&& row.key.timestamp_ns <= window.end.unix_timestamp_nanos()
                },
        Err(_) => true,
    },
))]
pub fn select_quota_usage_window<'a>(
    unit: &'a QuotaUnit,
    points: &'a [QuotaUsagePoint],
    window: UtcWindow,
) -> Result<QuotaUsageWindow<'a>, QuotaUsageWindowError> {
    let selected = project_quota_usage_points(
        points,
        window.start.unix_timestamp_nanos(),
        window.end.unix_timestamp_nanos(),
    )
    .map_err(|()| QuotaUsageWindowError::Allocation)?;

    Ok(QuotaUsageWindow {
        window,
        unit,
        selected,
    })
}
