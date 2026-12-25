use serde::{Deserialize, Serialize};

use crate::{Error, FleetPlan, Result, TargetId};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Complete,
    Partial,
    Failed,
    Cancelled,
    TimedOut,
    Busy,
    ContractMismatch,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IncompleteScopes {
    pub partial: u64,
    pub inaccessible: u64,
    pub unsupported: u64,
    pub failed: u64,
    pub unobserved: u64,
}

impl IncompleteScopes {
    fn count(self) -> Option<u64> {
        [
            self.partial,
            self.inaccessible,
            self.unsupported,
            self.failed,
            self.unobserved,
        ]
        .into_iter()
        .try_fold(0, u64::checked_add)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccountReport {
    pub account: String,
    pub outcome: Outcome,
    pub elapsed_ms: u64,

    pub counts_complete: bool,
    pub rows: u64,
    pub resource_writes: u64,
    pub pages: u64,
    pub scopes_complete: u64,
    pub scopes_incomplete: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub incomplete_scopes: Option<IncompleteScopes>,
    pub work_remaining: u64,
    pub api_attempts: u64,
    pub api_retries: u64,
    pub api_throttles: u64,
    pub error_code: Option<String>,
}

#[derive(Clone, Debug)]
pub struct AccountOutcome {
    target: TargetId,
    plan: [u8; 32],
    report: AccountReport,
}

impl AccountOutcome {
    pub fn new(plan: &FleetPlan, target: TargetId, report: AccountReport) -> Result<Self> {
        if plan
            .target(target)
            .is_none_or(|value| value.account() != report.account)
        {
            return Err(Error::UnknownTarget);
        }
        if report.outcome == Outcome::Complete
            && (report.scopes_incomplete != 0
                || report.work_remaining != 0
                || !report.counts_complete
                || report.error_code.is_some())
        {
            return Err(Error::Setting(
                "complete account report contains unfinished work or an error",
            ));
        }
        if report
            .incomplete_scopes
            .is_some_and(|scopes| scopes.count() != Some(report.scopes_incomplete))
        {
            return Err(Error::Setting("incomplete scope totals disagree"));
        }
        if report
            .error_code
            .as_ref()
            .is_some_and(|code| !crate::bounds::text(code, 128))
        {
            return Err(Error::Setting("error code exceeds bounds"));
        }
        Ok(Self {
            target,
            plan: *plan.fingerprint(),
            report,
        })
    }
    pub fn target(&self) -> TargetId {
        self.target
    }
    pub fn report(&self) -> &AccountReport {
        &self.report
    }
    pub fn into_report(self) -> AccountReport {
        self.report
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct FleetTotals {
    pub accounts_complete: u64,
    pub accounts_partial: u64,
    pub accounts_failed: u64,
    pub accounts_cancelled: u64,
    pub accounts_timed_out: u64,
    pub accounts_busy: u64,
    pub accounts_contract_mismatch: u64,
    pub accounts_counts_incomplete: u64,
    pub rows: u64,
    pub resource_writes: u64,
    pub pages: u64,
    pub scopes_complete: u64,
    pub scopes_incomplete: u64,
    pub incomplete_scopes: IncompleteScopes,
    /// Incomplete scopes whose account report carried no reason breakdown.
    pub scopes_incomplete_unclassified: u64,
    pub work_remaining: u64,
    pub api_attempts: u64,
    pub api_retries: u64,
    pub api_throttles: u64,
    #[serde(skip)]
    plan: Option<[u8; 32]>,
    #[serde(skip)]
    recorded: Vec<u64>,
    #[serde(skip)]
    reported: usize,
}

impl FleetTotals {
    pub fn new(plan: &FleetPlan) -> Self {
        Self {
            plan: Some(*plan.fingerprint()),
            ..Self::default()
        }
    }

    pub fn record(&mut self, outcome: &AccountOutcome) -> Result<()> {
        if let Some(plan) = self.plan
            && plan != outcome.plan
        {
            return Err(Error::PlanMismatch);
        }

        self.plan.get_or_insert(outcome.plan);
        let ordinal = outcome.target.ordinal();
        let word = usize::try_from(ordinal / 64).map_err(|_| Error::Overflow("result bitset"))?;
        let mask = 1_u64
            .checked_shl(ordinal % 64)
            .ok_or(Error::Overflow("result bitset"))?;
        if self
            .recorded
            .get(word)
            .is_some_and(|value| value & mask != 0)
        {
            return Err(Error::DuplicateResult);
        }

        let mut next = self.counters();
        next.accumulate(&outcome.report)?;
        next.reported = self
            .reported
            .checked_add(1)
            .ok_or(Error::Overflow("reported accounts"))?;
        let words = word
            .checked_add(1)
            .ok_or(Error::Overflow("result bitset"))?;
        if words > self.recorded.len() {
            self.recorded
                .try_reserve(words.saturating_sub(self.recorded.len()))?;
            self.recorded.resize(words, 0);
        }
        let value = self
            .recorded
            .get_mut(word)
            .ok_or(Error::Overflow("result bitset"))?;
        *value |= mask;
        next.recorded = std::mem::take(&mut self.recorded);
        *self = next;
        Ok(())
    }

    pub fn reported_accounts(&self) -> usize {
        self.reported
    }

    fn counters(&self) -> Self {
        Self {
            accounts_complete: self.accounts_complete,
            accounts_partial: self.accounts_partial,
            accounts_failed: self.accounts_failed,
            accounts_cancelled: self.accounts_cancelled,
            accounts_timed_out: self.accounts_timed_out,
            accounts_busy: self.accounts_busy,
            accounts_contract_mismatch: self.accounts_contract_mismatch,
            accounts_counts_incomplete: self.accounts_counts_incomplete,
            rows: self.rows,
            resource_writes: self.resource_writes,
            pages: self.pages,
            scopes_complete: self.scopes_complete,
            scopes_incomplete: self.scopes_incomplete,
            incomplete_scopes: self.incomplete_scopes,
            scopes_incomplete_unclassified: self.scopes_incomplete_unclassified,
            work_remaining: self.work_remaining,
            api_attempts: self.api_attempts,
            api_retries: self.api_retries,
            api_throttles: self.api_throttles,
            plan: self.plan,
            recorded: Vec::new(),
            reported: 0,
        }
    }

    /// Operators see this as the fleet's `complete` flag and the command's exit
    /// code, so one incomplete scope keeps the whole fleet incomplete even when
    /// every selected account has already reported. A report without a reason
    /// breakdown still counts through `scopes_incomplete_unclassified`.
    pub fn is_complete(&self, expected: usize) -> bool {
        self.reported == expected
            && self.accounts_complete == u64::try_from(expected).unwrap_or(u64::MAX)
            && self.scopes_incomplete == 0
            && self.work_remaining == 0
    }

    fn accumulate(&mut self, report: &AccountReport) -> Result<()> {
        let counter = match report.outcome {
            Outcome::Complete => &mut self.accounts_complete,
            Outcome::Partial => &mut self.accounts_partial,
            Outcome::Failed => &mut self.accounts_failed,
            Outcome::Cancelled => &mut self.accounts_cancelled,
            Outcome::TimedOut => &mut self.accounts_timed_out,
            Outcome::Busy => &mut self.accounts_busy,
            Outcome::ContractMismatch => &mut self.accounts_contract_mismatch,
        };
        add(counter, 1)?;
        add(
            &mut self.accounts_counts_incomplete,
            u64::from(!report.counts_complete),
        )?;
        for (target, value) in [
            (&mut self.rows, report.rows),
            (&mut self.resource_writes, report.resource_writes),
            (&mut self.pages, report.pages),
            (&mut self.scopes_complete, report.scopes_complete),
            (&mut self.scopes_incomplete, report.scopes_incomplete),
            (&mut self.work_remaining, report.work_remaining),
            (&mut self.api_attempts, report.api_attempts),
            (&mut self.api_retries, report.api_retries),
            (&mut self.api_throttles, report.api_throttles),
        ] {
            add(target, value)?;
        }
        match report.incomplete_scopes {
            Some(scopes) => {
                add(&mut self.incomplete_scopes.partial, scopes.partial)?;
                add(
                    &mut self.incomplete_scopes.inaccessible,
                    scopes.inaccessible,
                )?;
                add(&mut self.incomplete_scopes.unsupported, scopes.unsupported)?;
                add(&mut self.incomplete_scopes.failed, scopes.failed)?;
                add(&mut self.incomplete_scopes.unobserved, scopes.unobserved)?;
            }
            None => add(
                &mut self.scopes_incomplete_unclassified,
                report.scopes_incomplete,
            )?,
        }
        Ok(())
    }
}

fn add(target: &mut u64, value: u64) -> Result<()> {
    *target = target
        .checked_add(value)
        .ok_or(Error::Overflow("fleet totals"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Host;

    fn plan() -> Result<FleetPlan> {
        FleetPlan::from_toml(
            br#"version = 1
targets = [
    { account = "111111111111", home_region = "us-east-1" },
    { account = "222222222222", home_region = "us-east-1" },
]"#,
            &Host {
                memory: crate::HostMemory {
                    bytes: crate::FALLBACK_PAGE_MEMORY,
                    source: crate::MemorySource::Fallback,
                },
                parallelism: crate::Parallelism::Unavailable,
            },
        )
    }

    fn report(
        account: &str,
        scopes_incomplete: u64,
        incomplete_scopes: Option<IncompleteScopes>,
    ) -> AccountReport {
        AccountReport {
            account: account.to_owned(),
            outcome: Outcome::Partial,
            elapsed_ms: 0,
            counts_complete: true,
            rows: 0,
            resource_writes: 0,
            pages: 0,
            scopes_complete: 0,
            scopes_incomplete,
            incomplete_scopes,
            work_remaining: 1,
            api_attempts: 0,
            api_retries: 0,
            api_throttles: 0,
            error_code: None,
        }
    }

    fn breakdown(
        partial: u64,
        inaccessible: u64,
        unsupported: u64,
        failed: u64,
        unobserved: u64,
    ) -> IncompleteScopes {
        IncompleteScopes {
            partial,
            inaccessible,
            unsupported,
            failed,
            unobserved,
        }
    }

    fn failed(error_code: Option<String>) -> AccountReport {
        AccountReport {
            outcome: Outcome::Failed,
            error_code,
            ..report("111111111111", 0, None)
        }
    }

    fn complete_with_code(code: &str) -> AccountReport {
        AccountReport {
            outcome: Outcome::Complete,
            work_remaining: 0,
            error_code: Some(code.to_owned()),
            ..report("111111111111", 0, None)
        }
    }

    fn exceeds_bounds(result: Result<AccountOutcome>) -> bool {
        matches!(result, Err(Error::Setting("error code exceeds bounds")))
    }

    fn setting_message(result: Result<AccountOutcome>) -> Option<&'static str> {
        match result {
            Err(Error::Setting(message)) => Some(message),
            _ => None,
        }
    }

    #[test]
    fn breakdowns_sum_per_field_across_reports() -> Result<()> {
        let plan = plan()?;
        let mut totals = FleetTotals::default();
        for (index, (scopes_incomplete, scopes)) in
            [(3, breakdown(1, 2, 0, 0, 0)), (9, breakdown(0, 0, 4, 0, 5))]
                .into_iter()
                .enumerate()
        {
            let target = plan
                .targets()
                .get(index)
                .ok_or_else(|| Error::Setting("missing test target"))?;
            let outcome = AccountOutcome::new(
                &plan,
                target.id(),
                report(target.account(), scopes_incomplete, Some(scopes)),
            )?;
            totals.record(&outcome)?;
        }
        assert_eq!(totals.incomplete_scopes, breakdown(1, 2, 4, 0, 5),);
        assert_eq!(totals.scopes_incomplete, 12);
        assert_eq!(totals.scopes_incomplete_unclassified, 0);
        Ok(())
    }

    #[test]
    fn report_without_breakdown_counts_as_unclassified() -> Result<()> {
        let plan = plan()?;
        let target = plan
            .targets()
            .first()
            .ok_or_else(|| Error::Setting("missing test target"))?;
        let mut totals = FleetTotals::default();
        let outcome = AccountOutcome::new(&plan, target.id(), report(target.account(), 3, None))?;
        totals.record(&outcome)?;
        assert_eq!(totals.scopes_incomplete, 3);
        assert_eq!(totals.scopes_incomplete_unclassified, 3);
        assert_eq!(totals.incomplete_scopes, IncompleteScopes::default());
        Ok(())
    }

    #[test]
    fn settled_fleet_with_incomplete_scopes_never_reports_complete() -> Result<()> {
        let plan = plan()?;
        for breakdown_of_second in [None, Some(breakdown(0, 0, 0, 1, 2))] {
            let mut totals = FleetTotals::new(&plan);
            for (index, target) in plan.targets().iter().enumerate() {
                let row = if index == 0 {
                    AccountReport {
                        outcome: Outcome::Complete,
                        work_remaining: 0,
                        ..report(target.account(), 0, None)
                    }
                } else {
                    // The scope work itself has settled; only the counts remain.
                    AccountReport {
                        work_remaining: 0,
                        ..report(target.account(), 3, breakdown_of_second)
                    }
                };
                totals.record(&AccountOutcome::new(&plan, target.id(), row)?)?;
            }
            assert_eq!(totals.reported_accounts(), 2);
            assert_eq!(totals.accounts_complete, 1);
            assert_eq!(totals.accounts_partial, 1);
            assert_eq!(totals.work_remaining, 0);
            assert_eq!(totals.scopes_incomplete, 3);
            assert!(!totals.is_complete(2));
            let classified = totals
                .incomplete_scopes
                .count()
                .ok_or(Error::Overflow("incomplete scope totals"))?;
            assert_eq!(
                classified
                    .checked_add(totals.scopes_incomplete_unclassified)
                    .ok_or(Error::Overflow("incomplete scope totals"))?,
                3
            );
        }
        Ok(())
    }

    #[test]
    fn overflow_in_breakdown_returns_error_and_leaves_totals_unchanged() -> Result<()> {
        let plan = plan()?;
        let target = plan
            .targets()
            .first()
            .ok_or_else(|| Error::Setting("missing test target"))?;
        let mut totals = FleetTotals::default();
        totals.incomplete_scopes.partial = u64::MAX;
        let before = totals.clone();
        let outcome = AccountOutcome::new(
            &plan,
            target.id(),
            report(target.account(), 3, Some(breakdown(1, 0, 1, 1, 0))),
        )?;
        assert!(totals.record(&outcome).is_err());
        assert_eq!(totals.incomplete_scopes.partial, u64::MAX);
        assert_eq!(totals.scopes_incomplete, before.scopes_incomplete);
        assert_eq!(
            totals.scopes_incomplete_unclassified,
            before.scopes_incomplete_unclassified,
        );
        assert_eq!(totals.reported_accounts(), before.reported_accounts());
        Ok(())
    }

    #[test]
    fn error_code_at_size_limit_is_accepted() -> Result<()> {
        let plan = plan()?;
        let target = plan
            .targets()
            .first()
            .ok_or_else(|| Error::Setting("missing test target"))?;
        let code = "e".repeat(128);
        let outcome = AccountOutcome::new(&plan, target.id(), failed(Some(code.clone())))?;
        assert_eq!(outcome.report().error_code.as_deref(), Some(code.as_str()));
        Ok(())
    }

    #[test]
    fn error_codes_outside_bounds_are_refused() -> Result<()> {
        let plan = plan()?;
        let target = plan
            .targets()
            .first()
            .ok_or_else(|| Error::Setting("missing test target"))?;
        let long = "x".repeat(129);
        for code in [long.as_str(), "", "boom\u{7}"] {
            let row = failed(Some(code.to_owned()));
            let result = AccountOutcome::new(&plan, target.id(), row);
            assert!(exceeds_bounds(result));
        }
        Ok(())
    }

    #[test]
    fn failed_report_without_error_code_is_accepted() -> Result<()> {
        let plan = plan()?;
        let target = plan
            .targets()
            .first()
            .ok_or_else(|| Error::Setting("missing test target"))?;
        let outcome = AccountOutcome::new(&plan, target.id(), failed(None))?;
        assert!(outcome.report().error_code.is_none());
        Ok(())
    }

    #[test]
    fn complete_report_with_error_code_is_refused() -> Result<()> {
        let plan = plan()?;
        let target = plan
            .targets()
            .first()
            .ok_or_else(|| Error::Setting("missing test target"))?;
        let result = AccountOutcome::new(&plan, target.id(), complete_with_code("short"));
        assert_eq!(
            setting_message(result),
            Some("complete account report contains unfinished work or an error"),
        );
        Ok(())
    }
}
