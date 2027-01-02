use inventory_assessment::query::library::{Question, Subject};
use inventory_assessment::query::q03::{ColumnSchema, EvalRow, QueryOutcome, Scalar};
use std::fmt;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunStatus {
    Complete,
    Truncated,
    Cancelled,
    Rejected,
    Unavailable,
    CoverageIncomplete,
    QueryError,
    BuildError,
}

impl RunStatus {
    #[must_use]
    pub const fn is_success(self) -> bool {
        matches!(self, Self::Complete | Self::Truncated)
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::Truncated => "truncated",
            Self::Cancelled => "cancelled",
            Self::Rejected => "rejected",
            Self::Unavailable => "unavailable",
            Self::CoverageIncomplete => "coverage incomplete",
            Self::QueryError => "query error",
            Self::BuildError => "build error",
        }
    }
}

impl fmt::Display for RunStatus {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.label())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CellValue {
    Null,
    Boolean(bool),
    Integer(i64),
    Text(String),
    TimestampMillis(i64),
}

impl CellValue {
    #[must_use]
    pub fn from_scalar(scalar: &Scalar) -> Self {
        match scalar {
            Scalar::Null => Self::Null,
            Scalar::Boolean(value) => Self::Boolean(*value),
            Scalar::Integer(value) => Self::Integer(*value),
            Scalar::Text(value) => Self::Text(String::from(value.as_ref())),
            Scalar::TimestampMillis(value) => Self::TimestampMillis(*value),
        }
    }

    #[must_use]
    pub fn display(&self) -> String {
        match self {
            Self::Null => String::from("NULL"),
            Self::Boolean(value) => format!("{value}"),
            Self::Integer(value) => format!("{value}"),
            Self::Text(value) => String::from(value.as_str()),
            Self::TimestampMillis(value) => format!("{value}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResultRow {
    pub cells: Vec<CellValue>,
}

impl ResultRow {
    #[must_use]
    pub fn from_eval_row(row: &EvalRow) -> Self {
        Self {
            cells: row.0.iter().map(CellValue::from_scalar).collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResultColumn {
    pub name: String,
    pub scalar_type: String,
    pub nullable: bool,
}

impl ResultColumn {
    #[must_use]
    pub fn from_schema(column: &ColumnSchema) -> Self {
        Self {
            name: String::from(column.name.as_str()),
            scalar_type: format!("{:?}", column.scalar_type),
            nullable: column.nullable,
        }
    }
}

#[derive(Clone, Debug)]
pub struct QuestionResult {
    pub subject: Subject,
    pub question: Question,
    pub stable_name: String,
    pub input_units: String,
    pub eligibility: String,
    pub columns: Vec<ResultColumn>,
    pub rows: Vec<ResultRow>,
    pub status: RunStatus,
    pub elapsed: Duration,
    pub error: Option<String>,
}

impl QuestionResult {
    #[must_use]
    pub fn question_id(&self) -> u32 {
        self.question.id_value(self.subject)
    }

    #[must_use]
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    #[must_use]
    pub fn title(&self) -> String {
        format!(
            "ailib{:02}.{}",
            self.subject.pack_number(),
            self.stable_name
        )
    }
}

#[derive(Clone, Debug)]
pub struct RunReport {
    pub dataset: String,
    pub results: Vec<QuestionResult>,
}

impl RunReport {
    #[must_use]
    pub fn summary(&self) -> RunSummary {
        let mut summary = RunSummary::default();
        for result in &self.results {
            summary.total = summary.total.saturating_add(1);
            summary.rows = summary.rows.saturating_add(result.row_count());
            match result.status {
                RunStatus::Complete => summary.complete = summary.complete.saturating_add(1),
                RunStatus::Truncated => summary.truncated = summary.truncated.saturating_add(1),
                RunStatus::Cancelled => summary.cancelled = summary.cancelled.saturating_add(1),
                RunStatus::Rejected => summary.rejected = summary.rejected.saturating_add(1),
                RunStatus::Unavailable => {
                    summary.unavailable = summary.unavailable.saturating_add(1)
                }
                RunStatus::CoverageIncomplete => {
                    summary.coverage_incomplete = summary.coverage_incomplete.saturating_add(1)
                }
                RunStatus::QueryError => {
                    summary.query_error = summary.query_error.saturating_add(1)
                }
                RunStatus::BuildError => {
                    summary.build_error = summary.build_error.saturating_add(1)
                }
            }
        }
        summary
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RunSummary {
    pub total: usize,
    pub rows: usize,
    pub complete: usize,
    pub truncated: usize,
    pub cancelled: usize,
    pub rejected: usize,
    pub unavailable: usize,
    pub coverage_incomplete: usize,
    pub query_error: usize,
    pub build_error: usize,
}

impl RunSummary {
    #[must_use]
    pub const fn successes(&self) -> usize {
        self.complete.saturating_add(self.truncated)
    }
}

pub fn outcome_columns_and_rows(outcome: &QueryOutcome) -> (Vec<ResultColumn>, Vec<ResultRow>) {
    match outcome {
        QueryOutcome::Complete { columns, rows, .. } => (
            columns.iter().map(ResultColumn::from_schema).collect(),
            rows.iter().map(ResultRow::from_eval_row).collect(),
        ),
        QueryOutcome::Truncated { columns, rows, .. } => (
            columns.iter().map(ResultColumn::from_schema).collect(),
            rows.iter().map(ResultRow::from_eval_row).collect(),
        ),
        QueryOutcome::Cancelled | QueryOutcome::Rejected(_) | QueryOutcome::Unavailable(_) => {
            (Vec::new(), Vec::new())
        }
    }
}

#[must_use]
pub fn outcome_status(outcome: &QueryOutcome) -> RunStatus {
    match outcome {
        QueryOutcome::Complete { .. } => RunStatus::Complete,
        QueryOutcome::Truncated { .. } => RunStatus::Truncated,
        QueryOutcome::Cancelled => RunStatus::Cancelled,
        QueryOutcome::Rejected(_) => RunStatus::Rejected,
        QueryOutcome::Unavailable(_) => RunStatus::Unavailable,
    }
}
