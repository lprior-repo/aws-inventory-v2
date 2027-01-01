use crate::finance::cost_explorer_adapter::{
    CeDimension, CeError, CeMetric, CeObservation, CeResponse, MAX_CE_PERIODS, PeriodField,
    adapt_ce_response,
};
use crate::finance::cur_line::{month_from_ordinal, month_ordinal};
use crate::prices::p01::PriceDate;
use thiserror::Error;

record! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct RequestedMonthRange {
        start: PriceDate => const_take,
        end: PriceDate => const_take,
        months: usize => const_take,
    }
}

impl RequestedMonthRange {
    pub fn new(start: PriceDate, end: PriceDate) -> Result<Self, RequestedRangeError> {
        if start.day() != 1 || end.day() != 1 || start >= end {
            return Err(RequestedRangeError::InvalidRange);
        }
        let start_month =
            month_ordinal(start.year(), start.month()).ok_or(RequestedRangeError::InvalidRange)?;
        let end_month =
            month_ordinal(end.year(), end.month()).ok_or(RequestedRangeError::InvalidRange)?;
        let maximum =
            u32::try_from(MAX_CE_PERIODS).map_err(|_| RequestedRangeError::InvalidRange)?;
        let months = end_month
            .checked_sub(start_month)
            .filter(|count| *count > 0 && *count <= maximum)
            .ok_or(RequestedRangeError::InvalidRange)?;
        let converted_months =
            usize::try_from(months).map_err(|_| RequestedRangeError::InvalidRange)?;
        Ok(Self {
            start,
            end,
            months: converted_months,
        })
    }
    fn expected_period(self, index: usize) -> Option<(PriceDate, PriceDate)> {
        if index >= self.months {
            return None;
        }
        let ordinal = month_ordinal(self.start.year(), self.start.month())?;
        let start = month_date(ordinal.checked_add(u32::try_from(index).ok()?)?)?;
        let end = month_date(month_ordinal(start.year(), start.month())?.checked_add(1)?)?;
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

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct CostExplorerQuery<'a> {
        observation: CeObservation<'a> => const_borrow &CeObservation<'a>,
        requested_range: RequestedMonthRange => const_value,
        page_coverage: PageCoverage => const_value,
        range_coverage: RangeCoverage => const_value,
    }
}
impl<'a> CostExplorerQuery<'a> {
    #[must_use]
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
        let (Some(present_start), Some(present_end)) = (start, end) else {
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
        if present_start < requested.start || present_end > requested.end {
            return Err(QueryError::PeriodOutsideRequestedRange { period_index });
        }
        if present_start >= present_end {
            return Err(QueryError::Adapter(CeError::InvalidPeriod {
                source_id: response.source_id,
                period_index,
                field: PeriodField::Order,
            }));
        }
        if requested.expected_period(period_index) != Some((present_start, present_end)) {
            complete = false;
        }
    }
    Ok(if complete {
        RangeCoverage::Complete
    } else {
        RangeCoverage::Incomplete
    })
}

fn month_date(ordinal: u32) -> Option<PriceDate> {
    let (year, month) = month_from_ordinal(ordinal)?;
    PriceDate::new(year, month, 1).ok()
}
