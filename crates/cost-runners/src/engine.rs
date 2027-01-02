use crate::model::{
    QuestionResult, RunReport, RunStatus, outcome_columns_and_rows, outcome_status,
};
use inventory_assessment::query::library::projection::{BoundProjection, CapturedInventory};
use inventory_assessment::query::library::{
    InventoryLibrary, InventoryRunOptions, LibraryRunError, Question, Subject,
    inventory_snapshot_schema,
};
use inventory_assessment::query::q03::QueryBudget;
use std::time::Instant;
use thiserror::Error;
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug)]
pub struct RunOptions {
    pub account: Option<String>,
    pub region: Option<String>,
    pub budget: QueryBudget,
    pub cancel: CancellationToken,
}

impl Default for RunOptions {
    fn default() -> Self {
        Self {
            account: None,
            region: None,
            budget: QueryBudget::default(),
            cancel: CancellationToken::new(),
        }
    }
}

#[derive(Debug, Error)]
pub enum EngineError {
    #[error("inventory snapshot schema was rejected: {0}")]
    Schema(#[from] inventory_assessment::query::q03::SchemaError),
    #[error("inventory library failed to build: {0}")]
    Library(#[from] inventory_assessment::query::library::LibraryBuildError),
    #[error("inventory projection failed: {0}")]
    Projection(#[from] inventory_assessment::query::library::projection::ProjectionError),
}

pub struct CostRunner {
    schema: inventory_assessment::query::q03::SnapshotSchema,
}

impl CostRunner {
    pub fn new() -> Result<Self, EngineError> {
        Ok(Self {
            schema: inventory_snapshot_schema()?,
        })
    }

    pub async fn run_all(
        &self,
        dataset: &CapturedInventory,
        mut options: RunOptions,
    ) -> Result<RunReport, EngineError> {
        let library = InventoryLibrary::new(&self.schema)?;
        let mut results =
            Vec::with_capacity(Subject::ALL.len().saturating_mul(Question::ALL.len()));
        for subject in Subject::ALL {
            let projection =
                inventory_assessment::query::library::projection::CapturedProjection::project(
                    dataset, subject,
                )?
                .into_parts();
            for question in Question::ALL {
                results.push(
                    Self::run_one(&library, subject, question, &projection, &mut options).await,
                );
            }
        }
        Ok(RunReport {
            dataset: String::from("fixture"),
            results,
        })
    }

    pub async fn run_subject(
        &self,
        subject: Subject,
        dataset: &CapturedInventory,
        mut options: RunOptions,
    ) -> Result<RunReport, EngineError> {
        let library = InventoryLibrary::new(&self.schema)?;
        let projection =
            inventory_assessment::query::library::projection::CapturedProjection::project(
                dataset, subject,
            )?
            .into_parts();
        let mut results = Vec::with_capacity(Question::ALL.len());
        for question in Question::ALL {
            results
                .push(Self::run_one(&library, subject, question, &projection, &mut options).await);
        }
        Ok(RunReport {
            dataset: String::from("fixture"),
            results,
        })
    }

    async fn run_one(
        library: &InventoryLibrary<'_>,
        subject: Subject,
        question: Question,
        projection: &BoundProjection,
        options: &mut RunOptions,
    ) -> QuestionResult {
        let documentation = question.documentation_for(subject);
        let started = Instant::now();
        let budget = std::mem::take(&mut options.budget);
        let run_options = InventoryRunOptions::new(
            options.account.as_deref(),
            options.region.as_deref(),
            budget,
            &options.cancel,
        );
        let (columns, rows, status, error) = match library
            .run(subject, question, projection, &run_options)
            .await
        {
            Ok(outcome) => {
                let (columns, rows) = outcome_columns_and_rows(&outcome);
                (columns, rows, outcome_status(&outcome), None)
            }
            Err(LibraryRunError::CoverageIncomplete) => (
                Vec::new(),
                Vec::new(),
                RunStatus::CoverageIncomplete,
                Some(String::from("coverage incomplete")),
            ),
            Err(error) => (
                Vec::new(),
                Vec::new(),
                RunStatus::QueryError,
                Some(format!("{error}")),
            ),
        };
        QuestionResult {
            subject,
            question,
            stable_name: String::from(documentation.stable_name),
            input_units: String::from(documentation.input_units),
            eligibility: String::from(documentation.eligibility),
            columns,
            rows,
            status,
            elapsed: started.elapsed(),
            error,
        }
    }
}
