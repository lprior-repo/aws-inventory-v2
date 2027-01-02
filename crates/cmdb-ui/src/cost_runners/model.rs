use inventory_cost_runners::model::{QuestionResult, RunReport, RunStatus};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Filter {
    pub subject: Option<u8>,
    pub question: Option<u32>,
    pub status: Option<RunStatus>,
}

impl Filter {
    #[must_use]
    pub fn matches(&self, result: &QuestionResult) -> bool {
        self.subject
            .is_none_or(|pack| pack == result.subject.pack_number())
            && self
                .question
                .is_none_or(|ordinal| ordinal == result.question.ordinal())
            && self.status.is_none_or(|status| status == result.status)
    }
}

#[derive(Clone, Debug, Default)]
pub struct CostRunnersReport {
    pub report: Option<Result<RunReport, String>>,
    pub filter: Filter,
}

impl CostRunnersReport {
    #[must_use]
    pub fn visible(&self) -> Vec<&QuestionResult> {
        match self.report.as_ref() {
            Some(Ok(report)) => report
                .results
                .iter()
                .filter(|result| self.filter.matches(result))
                .collect(),
            _ => Vec::new(),
        }
    }
}
