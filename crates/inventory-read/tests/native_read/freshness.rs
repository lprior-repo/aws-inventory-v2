use crate::*;
use inventory_core::inventory::ScopeOutcome;
use inventory_read::model::{
    ScopeFreshnessQuery, ScopeFreshnessReport, ScopeOutcomeCounts, ScopeOutcomeSelection,
};

/// Fixture scopes (oldest first): global@10 complete, us-east-1@20 failed,
/// eu-west-1@30 inaccessible, us-west-2@40 failed.
async fn outcomes(fixture: &support::Fixture) -> TestResult {
    sqlx::query(
        "DELETE FROM inventory.scope_outcomes \
         WHERE (sweep_id,observed_at) NOT IN (('one',10),('two',20),('three',30),('four',40))",
    )
    .execute(&fixture.pool)
    .await?;
    sqlx::query(
        "UPDATE inventory.scope_outcomes SET outcome=CASE sweep_id \
         WHEN 'two' THEN 'failed' WHEN 'three' THEN 'inaccessible' WHEN 'four' THEN 'failed' \
         ELSE outcome END",
    )
    .execute(&fixture.pool)
    .await?;
    Ok(())
}

async fn report(
    fixture: &support::Fixture,
    limit: usize,
    outcomes: ScopeOutcomeSelection,
    search: &str,
) -> TestResult<ScopeFreshnessReport> {
    let database = inventory_read::pg::Database::open(fixture.url()).await?;
    let mut snapshot = database.snapshot().await?;
    let query = ScopeFreshnessQuery {
        outcomes,
        search: search.to_owned(),
    };
    Ok(snapshot
        .scope_freshness_matching(100, limit, &query)
        .await?)
}

/// Global counts never depend on the filter; `matching` counts every match
/// while `listed` holds only the page.
fn assert_page(report: &ScopeFreshnessReport, matching: u64, expected: &[(&str, ScopeOutcome)]) {
    assert_eq!(report.total_scopes, 4);
    assert_eq!(
        report.counts,
        ScopeOutcomeCounts {
            complete: 1,
            inaccessible: 1,
            failed: 2,
            ..ScopeOutcomeCounts::default()
        }
    );
    assert_eq!(report.matching_scopes, matching);
    let listed = report
        .scopes
        .iter()
        .map(|scope| (scope.region.as_str(), scope.outcome))
        .collect::<Vec<_>>();
    assert_eq!(listed, expected);
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn outcome_filter_lists_matches_beyond_the_oldest_page() -> TestResult {
    let fixture = support::Fixture::new().await?;
    outcomes(&fixture).await?;
    let failed = ScopeOutcomeSelection::Only(ScopeOutcome::Failed);

    // A one-row page of the unfiltered queue would only hold the complete
    // global scope; the filter must run before the page is cut.
    assert_page(
        &report(&fixture, 1, failed, "").await?,
        2,
        &[("us-east-1", ScopeOutcome::Failed)],
    );
    assert_page(
        &report(&fixture, 250, failed, "").await?,
        2,
        &[
            ("us-east-1", ScopeOutcome::Failed),
            ("us-west-2", ScopeOutcome::Failed),
        ],
    );
    assert_page(
        &report(&fixture, 250, ScopeOutcomeSelection::Actionable, "").await?,
        3,
        &[
            ("us-east-1", ScopeOutcome::Failed),
            ("eu-west-1", ScopeOutcome::Inaccessible),
            ("us-west-2", ScopeOutcome::Failed),
        ],
    );
    let unobserved = ScopeOutcomeSelection::Only(ScopeOutcome::Unobserved);
    assert_page(&report(&fixture, 250, unobserved, "").await?, 0, &[]);
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn search_filters_every_scope_case_insensitively_before_the_page_cut() -> TestResult {
    let fixture = support::Fixture::new().await?;
    outcomes(&fixture).await?;
    let all = ScopeOutcomeSelection::All;
    let failed = ScopeOutcomeSelection::Only(ScopeOutcome::Failed);
    let eu = [("eu-west-1", ScopeOutcome::Inaccessible)];

    // Operation names match case-insensitively, beyond a one-row page.
    assert_page(
        &report(&fixture, 1, all, "LISTTHINGS1").await?,
        1,
        &[("us-west-2", ScopeOutcome::Failed)],
    );
    // `account/region` and the sweep id are part of the searched text.
    assert_page(
        &report(&fixture, 250, all, "222222222222/eu").await?,
        1,
        &eu,
    );
    assert_page(&report(&fixture, 250, all, "three").await?, 1, &eu);
    // Search and outcome compose.
    assert_page(
        &report(&fixture, 1, failed, "us-").await?,
        2,
        &[("us-east-1", ScopeOutcome::Failed)],
    );
    assert_page(
        &report(&fixture, 250, failed, "east").await?,
        1,
        &[("us-east-1", ScopeOutcome::Failed)],
    );
    assert_page(&report(&fixture, 250, failed, "eu-west").await?, 0, &[]);
    fixture.finish().await
}
