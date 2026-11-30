use super::verify::{metric_value, zero};
use crate::HarnessError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CollectorExit {
    Complete,
    CompletedWithOutcomes,
    Fatal,
    DrainPending,
    WorkRemaining,
    GraphPending,
    Unknown(i32),
    Terminated,
}

impl CollectorExit {
    fn parse(code: Option<i32>) -> Self {
        match code {
            Some(0) => Self::Complete,
            Some(1) => Self::Fatal,
            Some(2) => Self::CompletedWithOutcomes,
            Some(3) => Self::DrainPending,
            Some(4) => Self::WorkRemaining,
            Some(5) => Self::GraphPending,
            Some(other) => Self::Unknown(other),
            None => Self::Terminated,
        }
    }

    fn verify(self, summary: &str) -> Result<(), HarnessError> {
        match self {
            Self::Complete => completed(summary, false),
            Self::CompletedWithOutcomes => completed(summary, true),
            other => Err(HarnessError::invalid(format!(
                "collector exit {other:?}; see stage log"
            ))),
        }
    }
}

/// Checks that the collector exit and completed scope evidence agree.
pub fn accept(code: Option<i32>, summary: &str) -> Result<(), HarnessError> {
    CollectorExit::parse(code).verify(summary)
}

fn completed(summary: &str, has_outcomes: bool) -> Result<(), HarnessError> {
    for field in ["resource_writes", "rows"] {
        metric_value(summary, field)?;
    }
    for field in ["partial", "work_remaining", "graph_pending"] {
        zero(summary, field)?;
    }
    let complete = metric_value(summary, "complete")?;
    if complete == 0 {
        return Err(HarnessError::invalid("collector completed no scopes"));
    }
    let incomplete = ["inaccessible", "unsupported", "failed", "unobserved"]
        .into_iter()
        .try_fold(0_u64, |count, field| {
            checked_add(count, metric_value(summary, field)?)
        })?;
    let scopes = metric_value(summary, "scopes")?;
    if scopes != checked_add(complete, incomplete)? {
        return Err(HarnessError::invalid(
            "collector scope total disagrees with outcomes",
        ));
    }
    if has_outcomes != (incomplete != 0) {
        return Err(HarnessError::invalid(
            "collector exit disagrees with incomplete scope count",
        ));
    }
    Ok(())
}

fn checked_add(left: u64, right: u64) -> Result<u64, HarnessError> {
    left.checked_add(right)
        .ok_or_else(|| HarnessError::invalid("collector scope total overflow"))
}

#[cfg(test)]
mod tests;
