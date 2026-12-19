use crate::finance::cost_explorer_adapter::{
    CeDimension, CeError, CeMetric, CeObservation, CeResponse, MAX_CE_PERIODS, PeriodField,
    adapt_ce_response,
};
use crate::prices::p01::PriceDate;
use thiserror::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RequestedMonthRange {
    start: PriceDate,
    end: PriceDate,
    months: usize,
}

impl RequestedMonthRange {
    pub fn new(start: PriceDate, end: PriceDate) -> Result<Self, RequestedRangeError> {
        if start.day() != 1 || end.day() != 1 || start >= end {
            return Err(RequestedRangeError::InvalidRange);
        }
        let start_month = month_ordinal(start).ok_or(RequestedRangeError::InvalidRange)?;
        let end_month = month_ordinal(end).ok_or(RequestedRangeError::InvalidRange)?;
        let maximum =
            u32::try_from(MAX_CE_PERIODS).map_err(|_| RequestedRangeError::InvalidRange)?;
        let months = end_month
            .checked_sub(start_month)
            .filter(|count| *count > 0 && *count <= maximum)
            .ok_or(RequestedRangeError::InvalidRange)?;
        let months = usize::try_from(months).map_err(|_| RequestedRangeError::InvalidRange)?;
        Ok(Self { start, end, months })
    }
    pub const fn start(self) -> PriceDate {
        self.start
    }
    pub const fn end(self) -> PriceDate {
        self.end
    }
    pub const fn months(self) -> usize {
        self.months
    }
    fn expected_period(self, index: usize) -> Option<(PriceDate, PriceDate)> {
        if index >= self.months {
            return None;
        }
        let ordinal = month_ordinal(self.start)?;
        let start = month_date(ordinal.checked_add(u32::try_from(index).ok()?)?)?;
        let end = month_date(month_ordinal(start)?.checked_add(1)?)?;
        Some((start, end))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageCoverage {
    Complete,
    MorePages,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RangeCoverage {
    Complete,
    Incomplete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum RequestedRangeError {
    #[error("requested Cost Explorer monthly range is invalid or exceeds its period bound")]
    InvalidRange,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CostExplorerQuery<'a> {
    observation: CeObservation<'a>,
    requested_range: RequestedMonthRange,
    page_coverage: PageCoverage,
    range_coverage: RangeCoverage,
}
impl<'a> CostExplorerQuery<'a> {
    pub const fn observation(&self) -> &CeObservation<'a> {
        &self.observation
    }
    pub const fn requested_range(&self) -> RequestedMonthRange {
        self.requested_range
    }
    pub const fn page_coverage(&self) -> PageCoverage {
        self.page_coverage
    }
    pub const fn range_coverage(&self) -> RangeCoverage {
        self.range_coverage
    }
    pub const fn is_complete(&self) -> bool {
        matches!(self.page_coverage, PageCoverage::Complete)
            && matches!(self.range_coverage, RangeCoverage::Complete)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueryError<'a> {
    Adapter(CeError<'a>),
    PeriodOutsideRequestedRange { period_index: usize },
}
impl std::fmt::Display for QueryError<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Adapter(error) => write!(
                formatter,
                "Cost Explorer adapter rejected the response: {error}"
            ),
            Self::PeriodOutsideRequestedRange { period_index } => write!(
                formatter,
                "Cost Explorer response period {period_index} falls outside the requested range"
            ),
        }
    }
}
impl std::error::Error for QueryError<'_> {}

pub fn consume_cost_explorer_response<'a>(
    response: &CeResponse<'a>,
    dimensions: &'a [CeDimension<'a>],
    metric: CeMetric,
    requested: RequestedMonthRange,
) -> Result<CostExplorerQuery<'a>, QueryError<'a>> {
    let observation =
        adapt_ce_response(response, dimensions, metric).map_err(QueryError::Adapter)?;
    let range_coverage = range_coverage(response, requested)?;
    let page_coverage = if response.next_page_token.is_some() {
        PageCoverage::MorePages
    } else {
        PageCoverage::Complete
    };
    Ok(CostExplorerQuery {
        observation,
        requested_range: requested,
        page_coverage,
        range_coverage,
    })
}

fn range_coverage<'a>(
    response: &CeResponse<'a>,
    requested: RequestedMonthRange,
) -> Result<RangeCoverage, QueryError<'a>> {
    let mut complete = response.results_by_time.len() == requested.months();
    for (period_index, result) in response.results_by_time.iter().enumerate() {
        let start = result
            .period
            .start
            .and_then(|value| PriceDate::parse(value).ok());
        let end = result
            .period
            .end
            .and_then(|value| PriceDate::parse(value).ok());
        let (Some(start), Some(end)) = (start, end) else {
            let field = match (result.period.start, result.period.end) {
                (None, _) => PeriodField::Start,
                (Some(text), _) if PriceDate::parse(text).is_err() => PeriodField::Start,
                _ => PeriodField::End,
            };
            return Err(QueryError::Adapter(CeError::InvalidPeriod {
                source_id: response.source_id,
                period_index,
                field,
            }));
        };
        if start < requested.start || end > requested.end {
            return Err(QueryError::PeriodOutsideRequestedRange { period_index });
        }
        if start >= end {
            return Err(QueryError::Adapter(CeError::InvalidPeriod {
                source_id: response.source_id,
                period_index,
                field: PeriodField::Order,
            }));
        }
        if requested.expected_period(period_index) != Some((start, end)) {
            complete = false;
        }
    }
    Ok(if complete {
        RangeCoverage::Complete
    } else {
        RangeCoverage::Incomplete
    })
}

fn month_ordinal(date: PriceDate) -> Option<u32> {
    u32::from(date.year())
        .checked_mul(12)?
        .checked_add(u32::from(date.month()).checked_sub(1)?)
}
fn month_date(ordinal: u32) -> Option<PriceDate> {
    let year = u16::try_from(ordinal / 12).ok()?;
    let month = u8::try_from(ordinal % 12).ok()?.checked_add(1)?;
    PriceDate::new(year, month, 1).ok()
}
