use std::borrow::Cow;

use super::{
    FrameSeriesEvidence, MAX_SERIES, MeterError, MeterFrame, SeriesEvidence, SeriesProvenance,
    SeriesStatus, TimestampUnit, Window, classify_frame, decode_meter,
};

#[derive(Debug, thiserror::Error)]
pub enum PublicationError {
    #[error(transparent)]
    Meter(#[from] MeterError),
    #[error("watermark {attempted_ms} ms precedes the committed watermark {committed_ms} ms")]
    WatermarkRegression {
        committed_ms: i64,
        attempted_ms: i64,
    },
    #[error("watermark {watermark_ms} ms is already committed with different idle evidence")]
    WatermarkConflict { watermark_ms: i64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublishedIdleRow<'frame> {
    pub series_index: usize,
    pub timestamp_unit: TimestampUnit,
    pub provenance: Cow<'frame, SeriesProvenance>,
    pub evidence: SeriesEvidence,
}

#[derive(Debug, PartialEq, Eq)]
pub struct PublicationPeriod {
    pub window: Window,
    pub watermark_ms: i64,
    pub lag_bound_ms: i64,
}

#[derive(Default)]
pub struct IdlePublication<'frame> {
    committed_rows: Vec<PublishedIdleRow<'frame>>,
    period: Option<PublicationPeriod>,
    current_valid: bool,
}

impl<'frame> IdlePublication<'frame> {
    pub fn replace(
        &mut self,
        frame: &'frame MeterFrame,
    ) -> Result<&[PublishedIdleRow<'frame>], PublicationError> {
        self.current_valid = false;
        let Some(classified) = self.classify_replacement(frame)? else {
            return Ok(self.publish_committed());
        };
        let mut next = reserve_idle_rows(&classified)?;
        next.extend(
            classified
                .into_iter()
                .enumerate()
                .filter(|(_, row)| is_idle(row))
                .map(|(series_index, row)| PublishedIdleRow {
                    series_index,
                    timestamp_unit: row.timestamp_unit,
                    provenance: Cow::Borrowed(row.provenance),
                    evidence: row.evidence,
                }),
        );
        Ok(self.commit(
            frame.window.clone(),
            frame.watermark_ms,
            frame.lag_bound_ms,
            next,
        ))
    }

    pub fn replace_bytes(
        &mut self,
        bytes: &[u8],
    ) -> Result<&[PublishedIdleRow<'frame>], PublicationError> {
        self.current_valid = false;
        let frame = decode_meter(bytes)?;
        let Some(classified) = self.classify_replacement(&frame)? else {
            return Ok(self.publish_committed());
        };
        let mut next = reserve_idle_rows(&classified)?;
        if next.capacity() == 0 {
            return Ok(self.commit(frame.window, frame.watermark_ms, frame.lag_bound_ms, next));
        }
        let mut by_series = [None; MAX_SERIES];
        for (slot, row) in by_series.iter_mut().zip(classified) {
            *slot = is_idle(&row).then_some(row.evidence);
        }
        next.extend(
            frame
                .series
                .into_iter()
                .zip(by_series)
                .enumerate()
                .filter_map(|(series_index, (series, evidence))| {
                    evidence.map(|item_evidence| PublishedIdleRow {
                        series_index,
                        timestamp_unit: series.unit,
                        provenance: Cow::Owned(series.provenance),
                        evidence: item_evidence,
                    })
                }),
        );
        Ok(self.commit(frame.window, frame.watermark_ms, frame.lag_bound_ms, next))
    }

    fn classify_replacement<'input>(
        &self,
        frame: &'input MeterFrame,
    ) -> Result<Option<Vec<FrameSeriesEvidence<'input>>>, PublicationError> {
        let mut rows = classify_frame(frame)?;
        let watermark_ms = frame.watermark_ms;
        if watermark_ms < frame.window.end_ms() {
            rows.clear();
        }
        let Some(period) = &self.period else {
            return Ok(Some(rows));
        };
        let committed_ms = period.watermark_ms;
        if watermark_ms < committed_ms {
            return Err(PublicationError::WatermarkRegression {
                committed_ms,
                attempted_ms: watermark_ms,
            });
        }
        if watermark_ms > committed_ms {
            return Ok(Some(rows));
        }
        if committed_period_matches(frame, period, &rows, &self.committed_rows) {
            return Ok(None);
        }
        Err(PublicationError::WatermarkConflict { watermark_ms })
    }

    fn commit(
        &mut self,
        window: Window,
        watermark_ms: i64,
        lag_bound_ms: i64,
        rows: Vec<PublishedIdleRow<'frame>>,
    ) -> &[PublishedIdleRow<'frame>] {
        self.committed_rows = rows;
        self.period = Some(PublicationPeriod {
            window,
            watermark_ms,
            lag_bound_ms,
        });
        self.publish_committed()
    }

    fn publish_committed(&mut self) -> &[PublishedIdleRow<'frame>] {
        self.current_valid = true;
        &self.committed_rows
    }

    #[must_use]
    pub fn current_rows(&self) -> &[PublishedIdleRow<'frame>] {
        if self.current_valid {
            &self.committed_rows
        } else {
            &[]
        }
    }

    #[must_use]
    pub fn committed_period(&self) -> Option<&PublicationPeriod> {
        self.period.as_ref()
    }

    #[must_use]
    pub fn committed_rows(&self) -> &[PublishedIdleRow<'frame>] {
        &self.committed_rows
    }
}

fn is_idle(row: &FrameSeriesEvidence<'_>) -> bool {
    row.evidence.status == SeriesStatus::IdleZero
}

fn committed_period_matches(
    frame: &MeterFrame,
    period: &PublicationPeriod,
    classified: &[FrameSeriesEvidence<'_>],
    committed: &[PublishedIdleRow<'_>],
) -> bool {
    frame.window == period.window
        && frame.lag_bound_ms == period.lag_bound_ms
        && idle_rows_match(classified, committed)
}

fn idle_rows_match(
    classified: &[FrameSeriesEvidence<'_>],
    committed: &[PublishedIdleRow<'_>],
) -> bool {
    classified
        .iter()
        .enumerate()
        .filter(|(_, row)| is_idle(row))
        .map(|(index, row)| (index, row.timestamp_unit, row.provenance, row.evidence))
        .eq(committed.iter().map(|row| {
            (
                row.series_index,
                row.timestamp_unit,
                row.provenance.as_ref(),
                row.evidence,
            )
        }))
}

fn reserve_idle_rows<'frame>(
    classified: &[FrameSeriesEvidence<'_>],
) -> Result<Vec<PublishedIdleRow<'frame>>, MeterError> {
    let rows = crate::try_vec_exact(
        classified.iter().filter(|row| is_idle(row)).count(),
        MeterError::Allocation,
    )?;
    Ok(rows)
}
