use crate::*;
use inventory_core::inventory::ScopeOutcome;
use inventory_read::model::{
    ScopeFreshnessQuery, ScopeFreshnessReport, ScopeOutcomeCounts, ScopeOutcomeSelection,
};

/// Fixture scopes (oldest first): global@10 complete, us-east-1@20 failed,
/// eu-west-1@30 inaccessible, us-west-2@40 partial.
async fn outcomes(fixture: &support::Fixture) -> TestResult {
    sqlx::query(
        "DELETE FROM inventory.scope_outcomes \
         WHERE (sweep_id,observed_at) NOT IN (('one',10),('two',20),('three',30),('four',40))",
    )
    .execute(&fixture.pool)
    .await?;
    sqlx::query(
        "UPDATE inventory.scope_outcomes SET outcome=CASE sweep_id \
         WHEN 'two' THEN 'failed' WHEN 'three' THEN 'inaccessible' WHEN 'four' THEN 'partial' \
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
            failed: 1,
            partial: 1,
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

    assert_page(
        &report(&fixture, 1, failed, "").await?,
        1,
        &[("us-east-1", ScopeOutcome::Failed)],
    );
    assert_page(
        &report(&fixture, 250, failed, "").await?,
        1,
        &[("us-east-1", ScopeOutcome::Failed)],
    );
    assert_page(
        &report(&fixture, 250, ScopeOutcomeSelection::FailedOrPartial, "").await?,
        2,
        &[
            ("us-east-1", ScopeOutcome::Failed),
            ("us-west-2", ScopeOutcome::Partial),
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

    assert_page(
        &report(&fixture, 1, all, "LISTTHINGS1").await?,
        1,
        &[("us-west-2", ScopeOutcome::Partial)],
    );
    assert_page(
        &report(&fixture, 250, all, "222222222222/eu").await?,
        1,
        &eu,
    );
    assert_page(&report(&fixture, 250, all, "three").await?, 1, &eu);
    assert_page(
        &report(&fixture, 1, failed, "us-").await?,
        1,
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

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn search_reports_a_malformed_scope_key_instead_of_hiding_it() -> TestResult {
    let fixture = support::Fixture::new().await?;
    outcomes(&fixture).await?;
    sqlx::query(
        "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at) \
         VALUES('corrupt','\\xffffffff'::bytea,'complete',5)",
    )
    .execute(&fixture.pool)
    .await?;
    for search in ["", "us-", "no-such-scope"] {
        let found = report(&fixture, 250, ScopeOutcomeSelection::All, search).await;
        assert!(found.is_err(), "search {search:?} hid the malformed row");
    }
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn observation_cutoff_is_exclusive_and_composes_before_paging() -> TestResult {
    let fixture = support::Fixture::new().await?;
    outcomes(&fixture).await?;
    let database = inventory_read::pg::Database::open(fixture.url()).await?;
    let mut snapshot = database.snapshot().await?;
    let all = ScopeFreshnessQuery::default();
    let stale = snapshot
        .scope_freshness_matching_before(100, 1, &all, Some(40))
        .await?;
    assert_page(&stale, 3, &[("global", ScopeOutcome::Complete)]);
    let query = ScopeFreshnessQuery {
        outcomes: ScopeOutcomeSelection::FailedOrPartial,
        search: "us-".to_owned(),
    };
    let boundary = snapshot
        .scope_freshness_matching_before(100, 1, &query, Some(20))
        .await?;
    assert_page(&boundary, 0, &[]);
    let older = snapshot
        .scope_freshness_matching_before(100, 1, &query, Some(21))
        .await?;
    assert_page(&older, 1, &[("us-east-1", ScopeOutcome::Failed)]);
    snapshot.finish().await?;
    drop(database);
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn recent_failure_keeps_last_success_visible_without_reviving_an_old_check() -> TestResult {
    let fixture = support::Fixture::new().await?;
    outcomes(&fixture).await?;
    sqlx::query(
        "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at) \
         SELECT 'prior',scope_key,'complete',1 FROM inventory.scope_outcomes WHERE sweep_id='two'",
    )
    .execute(&fixture.pool)
    .await?;
    let database = inventory_read::pg::Database::open(fixture.url()).await?;
    let mut snapshot = database.snapshot().await?;
    let query = ScopeFreshnessQuery {
        outcomes: ScopeOutcomeSelection::All,
        search: "us-east-1".to_owned(),
    };
    let old = snapshot
        .scope_freshness_matching_before(100, 1, &query, Some(15))
        .await?;
    assert_page(&old, 0, &[]);
    let current = snapshot.scope_freshness_matching(100, 1, &query).await?;
    assert_page(&current, 1, &[("us-east-1", ScopeOutcome::Failed)]);
    let row = current.scopes.first().ok_or("missing latest failure")?;
    assert_eq!(row.complete_age_ms, Some(99));
    snapshot.finish().await?;
    drop(database);
    fixture.finish().await
}
