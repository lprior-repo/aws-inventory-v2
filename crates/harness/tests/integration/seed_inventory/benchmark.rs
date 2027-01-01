use super::TestResult;
use serde_json::json;
use std::time::Duration;

pub(super) const BUDGET: Duration = Duration::from_secs(12);

pub(super) struct Report {
    pub elapsed_ns: u64,
    pub budget_ns: u64,
    pub fixture_count: usize,
    pub expected_resources: usize,
    pub expected_edges: usize,
    pub matched_scope_outcomes: usize,
    pub collector_complete: bool,
    pub passed: bool,
}

impl Report {
    pub(super) fn new(
        elapsed: Duration,
        budget: Duration,
        fixture_count: usize,
        expected_resources: usize,
        expected_edges: usize,
        matched_scope_outcomes: usize,
        collector_complete: bool,
    ) -> Self {
        let elapsed_ns = u64::try_from(elapsed.as_nanos()).unwrap_or(u64::MAX);
        let budget_ns = u64::try_from(budget.as_nanos()).unwrap_or(u64::MAX);
        Self {
            elapsed_ns,
            budget_ns,
            fixture_count,
            expected_resources,
            expected_edges,
            matched_scope_outcomes,
            collector_complete,
            passed: collector_complete
                && elapsed_ns > 0
                && elapsed_ns < budget_ns
                && fixture_count > 0
                && expected_resources > 0
                && expected_edges > 0
                && matched_scope_outcomes > 0,
        }
    }

    pub(super) fn to_json(&self) -> TestResult<String> {
        Ok(serde_json::to_string(&json!({
            "schema": "aws-inventory.emulator-sweep-benchmark.v1",
            "benchmark": "native-seeded-emulator-account-sweep",
            "scope": {
                "region": super::REGION,
                "seeded_fixtures": self.fixture_count,
                "exact_oracle_resources": self.expected_resources,
                "exact_oracle_edges": self.expected_edges,
                "matched_probe_scope_outcomes": self.matched_scope_outcomes
            },
            "elapsed_ns": self.elapsed_ns,
            "strict_budget_ns": self.budget_ns,
            "collector_complete": self.collector_complete,
            "passed": self.passed
        }))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_receipt_tracks_collector_time_and_exact_counts() -> TestResult {
        let report = Report::new(Duration::from_millis(321), BUDGET, 2, 11, 3, 8, true);
        let value: serde_json::Value = serde_json::from_str(&report.to_json()?)?;
        assert_eq!(
            value,
            json!({
                "schema": "aws-inventory.emulator-sweep-benchmark.v1",
                "benchmark": "native-seeded-emulator-account-sweep",
                "scope": {"region": "us-east-1", "seeded_fixtures": 2,
                    "exact_oracle_resources": 11, "exact_oracle_edges": 3,
                    "matched_probe_scope_outcomes": 8},
                "elapsed_ns": 321_000_000, "strict_budget_ns": 12_000_000_000_u64,
                "collector_complete": true, "passed": true
            })
        );
        Ok(())
    }

    #[test]
    fn a_fast_collector_with_incomplete_scopes_does_not_pass() -> TestResult {
        let report = Report::new(Duration::from_secs(1), BUDGET, 2, 11, 3, 8, false);
        let value: serde_json::Value = serde_json::from_str(&report.to_json()?)?;
        assert_eq!(value["collector_complete"], false);
        assert_eq!(value["passed"], false);
        Ok(())
    }

    #[test]
    fn strict_budget_rejects_equality_and_overrun() {
        let equal = Report::new(BUDGET, BUDGET, 1, 1, 1, 1, true);
        let over = Report::new(BUDGET + Duration::from_nanos(1), BUDGET, 1, 1, 1, 1, true);
        assert!(!Report::new(Duration::ZERO, BUDGET, 1, 1, 1, 1, true).passed);
        assert!(!equal.passed);
        assert!(!over.passed);
    }

    #[test]
    fn passing_time_requires_exact_oracle_and_coverage_evidence() -> TestResult {
        let elapsed = BUDGET.checked_sub(Duration::from_nanos(1)).ok_or_else(|| {
            std::io::Error::other("seed inventory benchmark budget underflow: cannot subtract 1 ns")
        })?;
        let valid = Report::new(elapsed, BUDGET, 1, 1, 1, 1, true);
        let no_oracles = Report::new(elapsed, BUDGET, 0, 1, 1, 1, true);
        let no_resources = Report::new(elapsed, BUDGET, 1, 0, 1, 1, true);
        let no_edges = Report::new(elapsed, BUDGET, 1, 1, 0, 1, true);
        let no_coverage = Report::new(elapsed, BUDGET, 1, 1, 1, 0, true);
        assert!(valid.passed);
        assert!(!no_oracles.passed);
        assert!(!no_resources.passed);
        assert!(!no_edges.passed);
        assert!(!no_coverage.passed);
        Ok(())
    }
}
