#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_fleet_core::{AccountOutcome, AccountReport, FleetPlan, FleetTotals, Outcome};

fn plan() -> Result<FleetPlan, inventory_fleet_core::Error> {
    FleetPlan::from_toml(
        br#"version = 1
targets = [{ account = "111111111111", home_region = "us-east-1" }, { account = "222222222222", home_region = "us-east-1" }]"#,
        &HOST,
    )
}

fn report(account: &str) -> AccountReport {
    AccountReport {
        account: account.to_owned(),
        outcome: Outcome::Complete,
        elapsed_ms: 0,
        counts_complete: true,
        rows: 1,
        resource_writes: 1,
        pages: 1,
        scopes_complete: 1,
        scopes_incomplete: 0,
        incomplete_scopes: None,
        work_remaining: 0,
        api_attempts: 1,
        api_retries: 0,
        api_throttles: 0,
        error_code: None,
    }
}

#[test]
fn duplicate_and_cross_account_results_are_rejected() -> Result<(), Box<dyn std::error::Error>> {
    let plan = plan()?;
    let id = plan.targets().first().ok_or("missing target")?.id();
    let outcome = AccountOutcome::new(&plan, id, report("111111111111"))?;
    assert!(
        serde_json::to_value(outcome.report())?
            .get("target_id")
            .is_none()
    );
    let mut totals = FleetTotals::new(&plan);
    totals.record(&outcome)?;
    assert!(totals.record(&outcome).is_err());
    assert_eq!(totals.reported_accounts(), 1);
    assert_eq!(totals.rows, 1);
    assert!(AccountOutcome::new(&plan, id, report("222222222222")).is_err());
    Ok(())
}

#[test]
fn overflow_does_not_partially_mutate_totals_or_consume_account()
-> Result<(), Box<dyn std::error::Error>> {
    let plan = plan()?;
    let id = plan.targets().first().ok_or("missing target")?.id();
    let outcome = AccountOutcome::new(&plan, id, report("111111111111"))?;
    let second = plan.targets().get(1).ok_or("missing second target")?.id();
    let mut full = report("222222222222");
    full.rows = u64::MAX;
    let initial = AccountOutcome::new(&plan, second, full)?;
    let mut empty = report("111111111111");
    empty.rows = 0;
    empty.resource_writes = 0;
    let retry = AccountOutcome::new(&plan, id, empty)?;
    for mut totals in [FleetTotals::new(&plan), FleetTotals::default()] {
        totals.record(&initial)?;
        assert!(totals.record(&outcome).is_err());
        assert_eq!(totals.rows, u64::MAX);
        assert_eq!(totals.accounts_complete, 1);
        assert_eq!(totals.reported_accounts(), 1);
        totals.record(&retry)?;
        assert!(totals.is_complete(2));
    }
    Ok(())
}

#[test]
fn unfinished_work_cannot_be_reported_as_complete() -> Result<(), Box<dyn std::error::Error>> {
    let plan = plan()?;
    let id = plan.targets().first().ok_or("missing target")?.id();
    let mut r = report("111111111111");
    r.work_remaining = 1;
    assert!(AccountOutcome::new(&plan, id, r).is_err());
    Ok(())
}

#[test]
fn only_complete_coverage_satisfies_completion() -> Result<(), Box<dyn std::error::Error>> {
    let plan = plan()?;
    let mut totals = FleetTotals::new(&plan);
    for t in plan.targets() {
        let outcome = AccountOutcome::new(&plan, t.id(), report(t.account()))?;
        totals.record(&outcome)?;
    }
    assert!(totals.is_complete(2));
    assert!(!totals.is_complete(3));
    Ok(())
}

#[test]
fn dense_result_tracking_preserves_out_of_order_words_and_duplicate_fences()
-> Result<(), Box<dyn std::error::Error>> {
    let targets = (0..1000)
        .map(|value| format!(r#"{{ account = "{value:012}", home_region = "us-east-1" }}"#))
        .collect::<Vec<_>>()
        .join(", ");
    let input = format!("version = 1\ntargets = [{targets}]");
    let plan = FleetPlan::from_toml(input.as_bytes(), &HOST)?;
    let mut totals = FleetTotals::new(&plan);
    for target in plan.targets().iter().rev() {
        let outcome = AccountOutcome::new(&plan, target.id(), report(target.account()))?;
        totals.record(&outcome)?;
    }
    assert!(totals.is_complete(1000));
    for target in plan.targets() {
        assert!(
            totals
                .record(&AccountOutcome::new(
                    &plan,
                    target.id(),
                    report(target.account())
                )?)
                .is_err()
        );
    }
    assert_eq!(totals.rows, 1000);
    Ok(())
}

#[test]
fn unknown_counts_are_visible_and_cannot_claim_complete() -> Result<(), Box<dyn std::error::Error>>
{
    let plan = plan()?;
    let id = plan.targets().first().ok_or("missing target")?.id();
    let mut row = report("111111111111");
    row.counts_complete = false;
    assert!(AccountOutcome::new(&plan, id, row.clone()).is_err());
    row.outcome = Outcome::Cancelled;
    let mut totals = FleetTotals::new(&plan);
    totals.record(&AccountOutcome::new(&plan, id, row)?)?;
    assert_eq!(totals.accounts_counts_incomplete, 1);
    assert!(!totals.is_complete(1));
    Ok(())
}

#[test]
fn incomplete_scope_breakdown_cannot_mask_a_failure_or_wrap()
-> Result<(), Box<dyn std::error::Error>> {
    let plan = plan()?;
    let target = plan.targets().first().ok_or("missing target")?;
    let mut row = report(target.account());
    row.outcome = Outcome::Partial;
    row.scopes_incomplete = 1;
    row.incomplete_scopes = Some(inventory_fleet_core::IncompleteScopes {
        failed: 1,
        ..Default::default()
    });
    let accepted = AccountOutcome::new(&plan, target.id(), row.clone())?;
    let serialized = serde_json::to_value(accepted.report())?;
    assert_eq!(serialized["incomplete_scopes"]["failed"], 1);
    row.scopes_incomplete = 0;
    assert!(AccountOutcome::new(&plan, target.id(), row.clone()).is_err());
    row.incomplete_scopes = Some(inventory_fleet_core::IncompleteScopes {
        failed: u64::MAX,
        inaccessible: 1,
        ..Default::default()
    });
    assert!(AccountOutcome::new(&plan, target.id(), row).is_err());
    Ok(())
}

#[test]
fn totals_bound_to_one_plan_reject_outcomes_created_for_another()
-> Result<(), Box<dyn std::error::Error>> {
    let first = FleetPlan::from_toml(
        br#"version = 1
targets = [{ account = "111111111111", home_region = "us-east-1" }, { account = "222222222222", home_region = "us-east-1" }, { account = "333333333333", home_region = "us-east-1" }]"#,
        &HOST,
    )?;
    let second = FleetPlan::from_toml(
        br#"version = 1
targets = [{ account = "444444444444", home_region = "us-east-1" }, { account = "555555555555", home_region = "us-east-1" }]"#,
        &HOST,
    )?;
    let first_target = first.targets().first().ok_or("missing target")?;
    let own = AccountOutcome::new(&first, first_target.id(), report(first_target.account()))?;

    let foreign_target = second.targets().get(1).ok_or("missing target")?;
    let foreign = AccountOutcome::new(
        &second,
        foreign_target.id(),
        report(foreign_target.account()),
    )?;
    let mut bound = FleetTotals::new(&first);
    bound.record(&own)?;
    assert!(bound.record(&foreign).is_err());
    assert_eq!(bound.reported_accounts(), 1);

    assert!(!bound.is_complete(2));
    let mut loose = FleetTotals::default();
    loose.record(&own)?;
    assert!(loose.record(&foreign).is_err());

    for target in first.targets().iter().skip(1) {
        bound.record(&AccountOutcome::new(
            &first,
            target.id(),
            report(target.account()),
        )?)?;
    }
    assert!(bound.is_complete(3));
    assert!(!bound.is_complete(2));
    Ok(())
}

fn outcome_counter(totals: &FleetTotals, outcome: Outcome) -> u64 {
    match outcome {
        Outcome::Complete => totals.accounts_complete,
        Outcome::Partial => totals.accounts_partial,
        Outcome::Failed => totals.accounts_failed,
        Outcome::Cancelled => totals.accounts_cancelled,
        Outcome::TimedOut => totals.accounts_timed_out,
        Outcome::Busy => totals.accounts_busy,
        Outcome::ContractMismatch => totals.accounts_contract_mismatch,
    }
}

#[test]
fn each_outcome_increments_exactly_its_own_account_counter()
-> Result<(), Box<dyn std::error::Error>> {
    let plan = plan()?;
    let target = plan.targets().first().ok_or("missing target")?;
    let outcomes = [
        Outcome::Complete,
        Outcome::Partial,
        Outcome::Failed,
        Outcome::Cancelled,
        Outcome::TimedOut,
        Outcome::Busy,
        Outcome::ContractMismatch,
    ];
    for outcome in outcomes {
        let mut totals = FleetTotals::new(&plan);
        let mut row = report(target.account());
        row.outcome = outcome;
        totals.record(&AccountOutcome::new(&plan, target.id(), row)?)?;
        assert_eq!(
            outcome_counter(&totals, outcome),
            1,
            "{outcome:?} must increment its own counter"
        );
        for other in outcomes.iter().filter(|value| **value != outcome) {
            assert_eq!(
                outcome_counter(&totals, *other),
                0,
                "{other:?} must stay untouched by {outcome:?}"
            );
        }
        assert_eq!(totals.accounts_counts_incomplete, 0);
        assert_eq!(totals.reported_accounts(), 1);
    }
    Ok(())
}

const HOST: inventory_fleet_core::Host = inventory_fleet_core::Host {
    memory: inventory_fleet_core::HostMemory {
        bytes: inventory_fleet_core::FALLBACK_PAGE_MEMORY,
        source: inventory_fleet_core::MemorySource::Fallback,
    },
    parallelism: inventory_fleet_core::Parallelism::Unavailable,
};
