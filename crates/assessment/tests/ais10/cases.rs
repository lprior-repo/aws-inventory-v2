use crate::fixture::{Fixture, Item, TestResult, bare, key, plain, record_with_padding, tagged};
use inventory_assessment::snapshot::s10::{NativePageError, NativeResourcePage, read_page};
use inventory_core::inventory::{
    AccountId, Kind, MAX_RESOURCE_TAGS, Region, ResourceKey, TagCoverage,
};
use inventory_read::StoreError;
use inventory_read::model::{ResourceTag, StoredResource};
use inventory_read::native::{
    NativeFilter, NativeReadError, NativeReadOptions, NativeReader, NativeSnapshot,
};

const AT: i64 = 10;
const BUDGET: usize = 8 * 1024 * 1024;
const PADDING: usize = 4096;
const MAX_PAGES: usize = 64;

async fn open(fixture: &Fixture) -> TestResult<NativeReader> {
    Ok(NativeReader::open(fixture.url(), NativeReadOptions::default()).await?)
}

async fn page(
    snapshot: &mut NativeSnapshot,
    after: Option<&ResourceKey>,
    limit: usize,
    budget: usize,
) -> Result<NativeResourcePage, NativePageError> {
    read_page(snapshot, &NativeFilter::default(), after, limit, budget).await
}

async fn walk(
    snapshot: &mut NativeSnapshot,
    limit: usize,
    budget: usize,
) -> Result<Vec<NativeResourcePage>, NativePageError> {
    walk_scoped(snapshot, &NativeFilter::default(), limit, budget).await
}

async fn walk_scoped(
    snapshot: &mut NativeSnapshot,
    filter: &NativeFilter,
    limit: usize,
    budget: usize,
) -> Result<Vec<NativeResourcePage>, NativePageError> {
    let mut pages = Vec::new();
    let mut cursor: Option<ResourceKey> = None;
    for _ in 0..MAX_PAGES {
        let current = read_page(snapshot, filter, cursor.as_ref(), limit, budget).await?;
        cursor = current.next.clone();
        let done = cursor.is_none();
        pages.push(current);
        if done {
            return Ok(pages);
        }
    }
    Err(NativePageError::Incomplete)
}

fn keys(pages: &[NativeResourcePage]) -> Vec<ResourceKey> {
    pages
        .iter()
        .flat_map(|page| page.rows.iter().map(|row| row.key.clone()))
        .collect()
}

fn rows(pages: &[NativeResourcePage]) -> Vec<&StoredResource> {
    pages.iter().flat_map(|page| page.rows.iter()).collect()
}

fn find<'a>(rows: &[&'a StoredResource], key: &ResourceKey) -> TestResult<&'a StoredResource> {
    rows.iter()
        .copied()
        .find(|row| row.key == *key)
        .ok_or_else(|| format!("missing row {key:?}").into())
}

fn pairs(tags: &[ResourceTag]) -> Vec<(&str, &str)> {
    tags.iter()
        .map(|tag| (tag.key.as_str(), tag.value.as_str()))
        .collect()
}

async fn expect_incomplete(items: &[Item<'_>], sql: Option<&'static str>) -> TestResult {
    let fixture = Fixture::empty().await?;
    fixture
        .commit("alpha", "111111111111", "global", 0, items, AT)
        .await?;
    if let Some(present_sql) = sql {
        sqlx::query(present_sql).execute(&fixture.pool).await?;
    }
    let reader = open(&fixture).await?;
    let mut snapshot = reader.snapshot().await?;
    let result = page(&mut snapshot, None, 10, BUDGET).await;
    assert!(
        matches!(result, Err(NativePageError::Incomplete)),
        "expected incomplete evidence: {result:?}"
    );
    snapshot.finish().await?;
    reader.close().await;
    fixture.finish().await
}

async fn add_tags(fixture: &Fixture, id: &str, first: i64, count: i64) -> TestResult {
    sqlx::query(
        "INSERT INTO inventory.tags (account,region,kind,id,tag_key,tag_value) \
         SELECT r.account,r.region,r.kind,r.id,'drift-'||n::text,'' \
         FROM inventory.resources r CROSS JOIN generate_series($2::bigint,$2::bigint+$3::bigint-1) AS g(n) \
         WHERE r.id=$1",
    )
    .bind(id)
    .bind(first)
    .bind(count)
    .execute(&fixture.pool)
    .await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL via inventory-harness postgres fixture"]
async fn keyset_pages_visit_each_resource_once_for_every_limit() -> TestResult {
    let fixture = Fixture::empty().await?;
    fixture
        .commit(
            "alpha",
            "111111111111",
            "global",
            0,
            &[plain("a", 0), plain("b", 0), plain("c", 0)],
            AT,
        )
        .await?;
    fixture
        .commit(
            "beta",
            "222222222222",
            "us-east-1",
            1,
            &[plain("a", 0), plain("d", 0)],
            AT,
        )
        .await?;
    let mut expected = vec![
        key("111111111111", "global", 0, "a")?,
        key("111111111111", "global", 0, "b")?,
        key("111111111111", "global", 0, "c")?,
        key("222222222222", "us-east-1", 1, "a")?,
        key("222222222222", "us-east-1", 1, "d")?,
    ];
    expected.sort();
    let reader = open(&fixture).await?;
    let mut snapshot = reader.snapshot().await?;
    for limit in 1..=5 {
        let pages = walk(&mut snapshot, limit, BUDGET).await?;
        let mut actual = keys(&pages);
        actual.sort();
        assert_eq!(actual, expected, "limit {limit}");
        for page in &pages {
            assert!(page.rows.len() <= limit, "limit {limit}");
            assert!(page.retained_bytes <= BUDGET, "limit {limit}");
        }
    }
    snapshot.finish().await?;
    reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL via inventory-harness postgres fixture"]
async fn cross_account_same_id_keeps_record_and_tags_separate() -> TestResult {
    let fixture = Fixture::empty().await?;
    fixture
        .commit(
            "alpha",
            "111111111111",
            "global",
            0,
            &[tagged(
                "shared",
                0,
                TagCoverage::Complete,
                &[("owner", "alpha")],
            )],
            AT,
        )
        .await?;
    fixture
        .commit(
            "beta",
            "222222222222",
            "global",
            0,
            &[tagged(
                "shared",
                8,
                TagCoverage::Complete,
                &[("owner", "beta")],
            )],
            AT,
        )
        .await?;
    let reader = open(&fixture).await?;
    let mut snapshot = reader.snapshot().await?;
    let pages = walk(&mut snapshot, 10, BUDGET).await?;
    let rows = rows(&pages);
    assert_eq!(rows.len(), 2);

    let alpha = find(&rows, &key("111111111111", "global", 0, "shared")?)?;
    assert_eq!(alpha.record, record_with_padding("shared", AT, 0)?);
    assert_eq!(pairs(&alpha.tags), [("owner", "alpha")]);
    assert_eq!(
        alpha
            .tag_observation
            .as_ref()
            .map(|observation| observation.coverage),
        Some(TagCoverage::Complete)
    );

    let beta = find(&rows, &key("222222222222", "global", 0, "shared")?)?;
    assert_eq!(beta.record, record_with_padding("shared", AT, 8)?);
    assert_eq!(pairs(&beta.tags), [("owner", "beta")]);
    assert_eq!(
        beta.tag_observation
            .as_ref()
            .map(|observation| observation.coverage),
        Some(TagCoverage::Complete)
    );
    snapshot.finish().await?;
    reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL via inventory-harness postgres fixture"]
async fn complete_rows_preserve_record_and_tags_per_resource() -> TestResult {
    let fixture = Fixture::empty().await?;
    fixture
        .commit(
            "alpha",
            "111111111111",
            "global",
            0,
            &[
                plain("untagged", 0),
                tagged(
                    "complete",
                    4,
                    TagCoverage::Complete,
                    &[("env", "prod"), ("team", "core")],
                ),
                tagged("empty-complete", 0, TagCoverage::Complete, &[]),
            ],
            AT,
        )
        .await?;
    let expected: [(&str, usize, &[(&str, &str)]); 3] = [
        ("untagged", 0, &[]),
        ("complete", 4, &[("env", "prod"), ("team", "core")]),
        ("empty-complete", 0, &[]),
    ];
    let reader = open(&fixture).await?;
    let mut snapshot = reader.snapshot().await?;
    let pages = walk(&mut snapshot, 10, BUDGET).await?;
    let rows = rows(&pages);
    assert_eq!(rows.len(), expected.len());
    for (id, padding, tags) in expected {
        let row = find(&rows, &key("111111111111", "global", 0, id)?)?;
        assert!(!row.tags_truncated, "{id}");
        assert_eq!(row.record, record_with_padding(id, AT, padding)?, "{id}");
        assert_eq!(
            row.tag_observation
                .as_ref()
                .map(|observation| observation.coverage),
            Some(TagCoverage::Complete),
            "{id}"
        );
        assert_eq!(pairs(&row.tags), tags, "{id}");
    }
    snapshot.finish().await?;
    reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL via inventory-harness postgres fixture"]
async fn bare_partial_failed_and_unobserved_tag_coverage_is_incomplete() -> TestResult {
    let cases = [
        bare("bare", 0),
        tagged("partial", 0, TagCoverage::Partial, &[("env", "dev")]),
        tagged("failed", 0, TagCoverage::Failed, &[]),
        tagged("unobserved", 0, TagCoverage::Unobserved, &[]),
    ];
    for item in &cases {
        expect_incomplete(std::slice::from_ref(item), None).await?;
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL via inventory-harness postgres fixture"]
async fn oversized_partial_row_rejects_budget_before_tag_evidence() -> TestResult {
    let fixture = Fixture::empty().await?;
    let item = tagged(
        "oversized",
        PADDING,
        TagCoverage::Partial,
        &[("env", "dev")],
    );
    fixture
        .commit("alpha", "111111111111", "global", 0, &[item], AT)
        .await?;
    let reader = open(&fixture).await?;
    let mut snapshot = reader.snapshot().await?;
    let small = page(&mut snapshot, None, 1, 1024).await;
    assert!(
        matches!(small, Err(NativePageError::Budget { budget: 1024 })),
        "{small:?}"
    );
    let large = page(&mut snapshot, None, 1, BUDGET).await;
    assert!(
        matches!(large, Err(NativePageError::Incomplete)),
        "{large:?}"
    );
    snapshot.finish().await?;
    reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL via inventory-harness postgres fixture"]
async fn invalid_tag_provenance_is_incomplete() -> TestResult {
    let mutations = [
        "UPDATE inventory.tag_observations SET last_complete_at=observed_at+1",
        "UPDATE inventory.tag_observations SET last_complete_at=observed_at-1",
        "UPDATE inventory.tag_observations SET last_complete_at=NULL",
        "UPDATE inventory.tags SET tag_key=''",
        "UPDATE inventory.tags SET tag_key=chr(1)||'k'",
        "UPDATE inventory.tags SET tag_key=repeat('k',129)",
        "UPDATE inventory.tags SET tag_value=repeat('v',257)",
    ];
    for sql in mutations {
        let item = tagged("provenance", 0, TagCoverage::Complete, &[("env", "prod")]);
        expect_incomplete(std::slice::from_ref(&item), Some(sql)).await?;
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL via inventory-harness postgres fixture"]
async fn tag_count_limit_admits_100_and_rejects_101() -> TestResult {
    let fixture = Fixture::empty().await?;
    fixture
        .commit(
            "alpha",
            "111111111111",
            "global",
            0,
            &[tagged(
                "counted",
                0,
                TagCoverage::Complete,
                &[("seed", "value")],
            )],
            AT,
        )
        .await?;
    add_tags(
        &fixture,
        "counted",
        1,
        i64::try_from(MAX_RESOURCE_TAGS)? - 1,
    )
    .await?;
    let reader = open(&fixture).await?;
    let mut snapshot = reader.snapshot().await?;
    let at_limit = page(&mut snapshot, None, 10, BUDGET).await?;
    assert_eq!(at_limit.rows.len(), 1);
    assert_eq!(at_limit.rows[0].tags.len(), MAX_RESOURCE_TAGS);
    snapshot.finish().await?;
    reader.close().await;

    add_tags(&fixture, "counted", i64::try_from(MAX_RESOURCE_TAGS)?, 1).await?;
    let resolved_reader = open(&fixture).await?;
    let mut resolved_snapshot = resolved_reader.snapshot().await?;
    let over = page(&mut resolved_snapshot, None, 10, BUDGET).await;
    assert!(
        matches!(over, Err(NativePageError::Budget { budget }) if budget == BUDGET),
        "101 tags must be a budget failure: {over:?}"
    );
    resolved_snapshot.finish().await?;
    resolved_reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL via inventory-harness postgres fixture"]
async fn header_detail_content_hash_mismatch_is_incomplete() -> TestResult {
    let fixture = Fixture::empty().await?;
    fixture
        .commit(
            "alpha",
            "111111111111",
            "global",
            0,
            &[plain("hashed", 0)],
            AT,
        )
        .await?;
    sqlx::query("UPDATE inventory.resources SET content_hash=$1 WHERE id='hashed'")
        .bind(vec![0_u8; 32])
        .execute(&fixture.pool)
        .await?;
    let reader = open(&fixture).await?;
    let mut snapshot = reader.snapshot().await?;
    let result = page(&mut snapshot, None, 10, BUDGET).await;
    assert!(
        matches!(
            result,
            Err(NativePageError::Native(NativeReadError::View(
                StoreError::StoredRow
            )))
        ),
        "content hash mismatch must be rejected: {result:?}"
    );
    assert!(matches!(
        snapshot.finish().await,
        Err(NativeReadError::SnapshotExpired)
    ));
    reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL via inventory-harness postgres fixture"]
async fn exact_byte_limit_admits_each_resource_and_one_below_fails() -> TestResult {
    let fixture = Fixture::empty().await?;
    fixture
        .commit(
            "alpha",
            "111111111111",
            "global",
            0,
            &[
                plain("p0", 1024),
                plain("p1", 1025),
                plain("p2", 1031),
                plain("p3", 1088),
                plain("p4", PADDING),
                tagged(
                    "tagged",
                    PADDING,
                    TagCoverage::Complete,
                    &[("env", "prod"), ("team", "core")],
                ),
            ],
            AT,
        )
        .await?;
    let reader = open(&fixture).await?;
    let mut snapshot = reader.snapshot().await?;
    assert!(matches!(
        page(&mut snapshot, None, 1, 1023).await,
        Err(NativePageError::Native(NativeReadError::PageBudget))
    ));
    let pages = walk(&mut snapshot, 1, BUDGET).await?;
    let singles: Vec<&NativeResourcePage> =
        pages.iter().filter(|page| page.rows.len() == 1).collect();
    assert_eq!(singles.len(), 6);
    let mut after: Option<ResourceKey> = None;
    for single in singles {
        let exact = single.retained_bytes;
        let admitted = page(&mut snapshot, after.as_ref(), 1, exact).await?;
        assert_eq!(admitted.rows.len(), 1);
        assert_eq!(admitted.rows[0].key, single.rows[0].key);
        assert_eq!(admitted.retained_bytes, exact);
        assert!(
            matches!(
                page(&mut snapshot, after.as_ref(), 1, exact - 1).await,
                Err(NativePageError::Budget { budget }) if budget == exact - 1
            ),
            "one byte below exact must fail for {:?}",
            single.rows[0].key
        );
        after = Some(single.rows[0].key.clone());
    }
    snapshot.finish().await?;
    reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL via inventory-harness postgres fixture"]
async fn multi_row_exact_budget_admits_page_and_one_below_fails() -> TestResult {
    let fixture = Fixture::empty().await?;
    fixture
        .commit(
            "alpha",
            "111111111111",
            "global",
            0,
            &[plain("p1", PADDING), plain("p2", PADDING)],
            AT,
        )
        .await?;
    let reader = open(&fixture).await?;
    let mut snapshot = reader.snapshot().await?;
    let total = page(&mut snapshot, None, 2, BUDGET).await?.retained_bytes;

    let both = page(&mut snapshot, None, 2, total).await?;
    assert_eq!(both.rows.len(), 2);
    assert_eq!(both.retained_bytes, total);
    assert!(both.next.is_none());

    assert!(matches!(
        page(&mut snapshot, None, 2, total - 1).await,
        Err(NativePageError::Budget { budget }) if budget == total - 1
    ));
    snapshot.finish().await?;
    reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL via inventory-harness postgres fixture"]
async fn page_budget_failure_returns_no_rows_or_cursor() -> TestResult {
    let fixture = Fixture::empty().await?;
    fixture
        .commit(
            "alpha",
            "111111111111",
            "global",
            0,
            &[plain("p1", PADDING), plain("p2", PADDING)],
            AT,
        )
        .await?;
    let reader = open(&fixture).await?;
    let mut snapshot = reader.snapshot().await?;
    let one = page(&mut snapshot, None, 1, BUDGET).await?.retained_bytes;

    let failed = page(&mut snapshot, None, 2, one).await;
    assert!(
        matches!(failed, Err(NativePageError::Budget { budget }) if budget == one),
        "two rows must not fit a one-row budget: {failed:?}"
    );

    let first = page(&mut snapshot, None, 1, one).await?;
    assert_eq!(first.rows.len(), 1);
    assert_eq!(first.rows[0].key, key("111111111111", "global", 0, "p1")?);
    assert_eq!(first.next.as_ref(), Some(&first.rows[0].key));

    let pages = walk(&mut snapshot, 1, one).await?;
    assert_eq!(
        keys(&pages),
        [
            key("111111111111", "global", 0, "p1")?,
            key("111111111111", "global", 0, "p2")?,
        ]
    );
    snapshot.finish().await?;
    reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL via inventory-harness postgres fixture"]
async fn rejected_budget_does_not_poison_following_valid_page() -> TestResult {
    let fixture = Fixture::empty().await?;
    fixture
        .commit(
            "alpha",
            "111111111111",
            "global",
            0,
            &[plain("bounded", PADDING)],
            AT,
        )
        .await?;
    let reader = open(&fixture).await?;
    let mut snapshot = reader.snapshot().await?;
    let exact = page(&mut snapshot, None, 10, BUDGET).await?.retained_bytes;

    let valid = page(&mut snapshot, None, 10, exact).await?;
    assert!(matches!(
        page(&mut snapshot, None, 10, exact - 1).await,
        Err(NativePageError::Budget { budget }) if budget == exact - 1
    ));
    let again = page(&mut snapshot, None, 10, exact).await?;
    assert_eq!(valid.rows.len(), 1);
    assert_eq!(again.rows.len(), 1);
    assert_eq!(valid.rows[0].key, again.rows[0].key);
    assert_eq!(valid.rows[0].record, again.rows[0].record);
    snapshot.finish().await?;
    reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL via inventory-harness postgres fixture"]
async fn oversized_header_fails_then_retries_on_same_snapshot() -> TestResult {
    let fixture = Fixture::empty().await?;
    fixture
        .commit(
            "alpha",
            "111111111111",
            "global",
            0,
            &[plain("huge", 0)],
            AT,
        )
        .await?;
    sqlx::query("UPDATE inventory.resources SET name=repeat('n',4096) WHERE id='huge'")
        .execute(&fixture.pool)
        .await?;
    let reader = open(&fixture).await?;
    let mut snapshot = reader.snapshot().await?;
    let first = page(&mut snapshot, None, 1, 1024).await;
    assert!(
        matches!(first, Err(NativePageError::Budget { budget }) if budget == 1024),
        "oversized header must fail the 1 KiB budget: {first:?}"
    );
    let retry = page(&mut snapshot, None, 1, BUDGET).await?;
    assert_eq!(retry.rows.len(), 1);
    assert_eq!(retry.rows[0].key, key("111111111111", "global", 0, "huge")?);
    assert_eq!(retry.rows[0].name.as_deref().map(str::len), Some(4096));
    assert!(retry.next.is_none());
    snapshot.finish().await?;
    reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL via inventory-harness postgres fixture"]
async fn reopened_reader_returns_identical_scoped_tagged_resources() -> TestResult {
    let fixture = Fixture::empty().await?;
    fixture
        .commit(
            "alpha",
            "111111111111",
            "global",
            0,
            &[
                tagged(
                    "in-a",
                    4,
                    TagCoverage::Complete,
                    &[("env", "prod"), ("team", "core")],
                ),
                tagged("in-b", 0, TagCoverage::Complete, &[("owner", "x")]),
            ],
            AT,
        )
        .await?;
    fixture
        .commit(
            "beta",
            "222222222222",
            "us-east-1",
            1,
            &[tagged("out", 0, TagCoverage::Complete, &[("env", "prod")])],
            AT,
        )
        .await?;
    let scope = NativeFilter {
        account: Some(AccountId::parse("111111111111")?),
        region: Some(Region::parse("global")?),
        kind: Some(Kind::parse("AWS::Example::Kind0")?),
        ..NativeFilter::default()
    };

    let reader = open(&fixture).await?;
    let mut snapshot = reader.snapshot().await?;
    let before = walk_scoped(&mut snapshot, &scope, 1, BUDGET).await?;
    snapshot.finish().await?;
    reader.close().await;

    let resolved_reader = open(&fixture).await?;
    let mut resolved_snapshot = resolved_reader.snapshot().await?;
    let after = walk_scoped(&mut resolved_snapshot, &scope, 1, BUDGET).await?;
    resolved_snapshot.finish().await?;
    resolved_reader.close().await;

    assert_eq!(after.len(), 2);
    assert_eq!(
        keys(&after),
        [
            key("111111111111", "global", 0, "in-a")?,
            key("111111111111", "global", 0, "in-b")?,
        ]
    );
    assert_eq!(rows(&after), rows(&before));
    assert_eq!(after[0].next.as_ref(), Some(&after[0].rows[0].key));
    assert!(after[1].next.is_none());

    let first = &after[0].rows[0];
    assert_eq!(first.record, record_with_padding("in-a", AT, 4)?);
    assert_eq!(pairs(&first.tags), [("env", "prod"), ("team", "core")]);
    assert!(!first.tags_truncated);
    assert_eq!(
        first
            .tag_observation
            .as_ref()
            .map(|observation| observation.coverage),
        Some(TagCoverage::Complete)
    );
    fixture.finish().await
}
