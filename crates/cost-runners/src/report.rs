use crate::model::{QuestionResult, RunReport};

#[must_use]
pub fn render(report: &RunReport) -> String {
    let summary = report.summary();
    let mut out = String::new();
    out.push_str(&format!(
        "cost-runners report: dataset {}\n",
        report.dataset
    ));
    out.push_str(&format!(
        "{} questions, {} rows, {} complete, {} truncated, {} coverage incomplete, {} query errors\n",
        summary.total,
        summary.rows,
        summary.complete,
        summary.truncated,
        summary.coverage_incomplete,
        summary.query_error
    ));
    for result in &report.results {
        out.push_str(&render_result(result));
    }
    out
}

fn render_result(result: &QuestionResult) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "\n{} ({}): {} rows in {:?}\n",
        result.title(),
        result.status,
        result.row_count(),
        result.elapsed
    ));
    if let Some(error) = &result.error {
        out.push_str(&format!("  error: {error}\n"));
    }
    if !result.columns.is_empty() {
        out.push_str(&format!(
            "  columns: {}\n",
            result
                .columns
                .iter()
                .map(|column| String::from(column.name.as_str()))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    for row in &result.rows {
        out.push_str(&format!(
            "  {}\n",
            row.cells
                .iter()
                .map(|cell| cell.display())
                .collect::<Vec<_>>()
                .join(" | ")
        ));
    }
    out
}
