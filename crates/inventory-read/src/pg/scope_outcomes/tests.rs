#![allow(
    clippy::panic_in_result_fn,
    reason = "test assertions in fallible tests, as elsewhere in this crate's tests"
)]

use super::*;
use crate::pg::Database;
use crate::postgres_support::catalog;
use inventory_core::inventory::{
    Kind, ResourceId, ResourceKey, ScopeKey, page_charge::encode_scope_key,
};
use inventory_engine::inventory::{DatabaseUrl, PgStore, PgWriteConfig};
use inventory_harness::postgres::{TestDatabase, admin_url};
use proptest::prelude::*;
use sqlx::PgPool;
use std::collections::{BTreeMap, BTreeSet};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const A: &str = "111111111111";
const B: &str = "222222222222";

fn key(
    account: &str,
    region: &str,
    service: &str,
    operation: &str,
    parent: bool,
    branch: Option<&str>,
) -> TestResult<ScopeKey> {
    let parent = parent
        .then(|| -> TestResult<ResourceKey> {
            Ok(ResourceKey {
                account: AccountId::parse(account)?,
                region: Region::parse(region)?,
                kind: Kind::parse("AWS::EC2::VPC")?,
                id: ResourceId::parse("vpc-1")?,
            })
        })
        .transpose()?;
    let scope = ScopeKey::new(
        AccountId::parse(account)?,
        Region::parse(region)?,
        ServiceId::parse(service)?,
        OperationId::parse(operation)?,
        parent,
    )?;
    Ok(match branch {
        Some(branch) => scope.with_branch(branch.to_owned())?,
        None => scope,
    })
}

fn encoded_key(scope: &ScopeKey) -> TestResult<Vec<u8>> {
    Ok(encode_scope_key(scope).map_err(|error| format!("{error:?}"))?)
}

#[test]
fn decode_scope_head_reads_every_field_of_engine_encoded_keys() -> TestResult {
    for (parent, branch) in [
        (false, None),
        (true, None),
        (false, Some("b1")),
        (true, Some("b2")),
    ] {
        let scope = key(A, "us-east-1", "ec2", "DescribeSubnets", parent, branch)?;
        let head = decode_scope_head(&encoded_key(&scope)?)?;
        assert_eq!(
            head,
            ScopeHead {
                account: AccountId::parse(A)?,
                region: Region::parse("us-east-1")?,
                service: ServiceId::parse("ec2")?,
                operation: OperationId::parse("DescribeSubnets")?,
                has_parent: parent,
            }
        );
    }
    let global = key(A, "global", "s3", "ListBuckets", false, None)?;
    assert_eq!(
        decode_scope_head(&encoded_key(&global)?)?.region,
        Region::Global
    );
    Ok(())
}

#[test]
fn decode_scope_head_refuses_every_truncation_and_bad_flag() -> TestResult {
    let bytes = encoded_key(&key(A, "us-east-1", "ec2", "DescribeVpcs", false, None)?)?;
    let head = bytes.len() - 1;
    for cut in 0..=head {
        assert!(
            matches!(
                decode_scope_head(bytes.get(..cut).ok_or("cut")?),
                Err(StoreError::StoredRow)
            ),
            "prefix of {cut} bytes decoded"
        );
    }
    for flag in [2_u8, 255] {
        let mut bad = bytes.clone();
        *bad.get_mut(head).ok_or("flag")? = flag;
        assert!(matches!(
            decode_scope_head(&bad),
            Err(StoreError::StoredRow)
        ));
    }
    let mut overlong = bytes.clone();
    *overlong.get_mut(0).ok_or("length")? = 0xff;
    assert!(matches!(
        decode_scope_head(&overlong),
        Err(StoreError::StoredRow)
    ));
    let mut invalid_account = bytes;
    *invalid_account.get_mut(4).ok_or("account")? = b'x';
    assert!(matches!(
        decode_scope_head(&invalid_account),
        Err(StoreError::StoredRow)
    ));
    let mut not_utf8 = encoded_key(&key(A, "us-east-1", "ec2", "DescribeVpcs", false, None)?)?;
    *not_utf8.get_mut(4).ok_or("account")? = 0xff;
    assert!(matches!(
        decode_scope_head(&not_utf8),
        Err(StoreError::StoredRow)
    ));
    Ok(())
}

#[test]
fn head_matches_compares_every_filter_field_exactly() -> TestResult {
    let head = decode_scope_head(&encoded_key(&key(
        A,
        "us-east-1",
        "ec2",
        "DescribeInstances",
        true,
        None,
    )?)?)?;
    let account = AccountId::parse(A)?;
    let other_account = AccountId::parse(B)?;
    let region = Region::parse("us-east-1")?;
    let other_region = Region::parse("us-east-2")?;
    let pair = (
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeInstances")?,
    );
    let prefix = (
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeInstanceStatus")?,
    );
    let all = ScopeOutcomeFilter::default();
    assert!(head_matches(&head, &all));
    let with = |filter: ScopeOutcomeFilter<'_>| head_matches(&head, &filter);
    assert!(with(ScopeOutcomeFilter {
        account: Some(&account),
        region: Some(&region),
        operations: std::slice::from_ref(&pair),
        roots_only: false,
    }));
    assert!(!with(ScopeOutcomeFilter {
        account: Some(&other_account),
        ..all
    }));
    assert!(!with(ScopeOutcomeFilter {
        region: Some(&other_region),
        ..all
    }));
    assert!(!with(ScopeOutcomeFilter {
        operations: std::slice::from_ref(&prefix),
        ..all
    }));
    assert!(!with(ScopeOutcomeFilter {
        roots_only: true,
        ..all
    }));
    Ok(())
}

#[test]
fn filter_binds_bounds_limit_operations_and_cursor_and_encodes_like_the_engine() -> TestResult {
    let all = ScopeOutcomeFilter::default();
    for limit in [0, 1_001, usize::MAX] {
        assert!(matches!(
            filter_binds(&all, None, limit),
            Err(StoreError::PageLimit)
        ));
    }
    assert!(filter_binds(&all, None, 1).is_ok());
    assert!(filter_binds(&all, None, 1_000).is_ok());
    assert!(matches!(
        filter_binds(&all, Some(&[]), 1),
        Err(StoreError::PageLimit)
    ));
    let longest = vec![0_u8; MAX_SCOPE_KEY_BYTES];
    assert!(filter_binds(&all, Some(&longest), 1).is_ok());
    let longer = vec![0_u8; MAX_SCOPE_KEY_BYTES + 1];
    assert!(matches!(
        filter_binds(&all, Some(&longer), 1),
        Err(StoreError::PageLimit)
    ));
    let pair = (
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeVpcs")?,
    );
    let many = vec![pair.clone(); MAX_SCOPE_OPERATIONS + 1];
    let too_many = ScopeOutcomeFilter {
        operations: &many,
        ..all
    };
    assert!(matches!(
        filter_binds(&too_many, None, 1),
        Err(StoreError::PageLimit)
    ));
    let most = ScopeOutcomeFilter {
        operations: many.get(..MAX_SCOPE_OPERATIONS).ok_or("most")?,
        ..all
    };
    assert!(filter_binds(&most, None, 1).is_ok());

    let account = AccountId::parse(A)?;
    let region = Region::parse("eu-west-1")?;
    let scope = encoded_key(&key(A, "eu-west-1", "ec2", "DescribeVpcs", false, None)?)?;
    let (account_bytes, region_bytes, operations) = filter_binds(
        &ScopeOutcomeFilter {
            account: Some(&account),
            region: Some(&region),
            operations: std::slice::from_ref(&pair),
            roots_only: true,
        },
        None,
        10,
    )?;
    let account_bytes = account_bytes.ok_or("account")?;
    let region_bytes = region_bytes.ok_or("region")?;
    let operation = operations
        .and_then(|operations| operations.into_iter().next())
        .ok_or("operation")?;
    let mut expected = account_bytes;
    expected.extend(region_bytes);
    expected.extend(operation);
    expected.push(0);
    assert_eq!(expected, scope);
    assert_eq!(filter_binds(&all, None, 5)?, (None, None, None));
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn decode_scope_head_never_panics_on_arbitrary_bytes(bytes in proptest::collection::vec(any::<u8>(), 0..128)) {
        let decoded = decode_scope_head(&bytes);
        prop_assert!(decoded.is_ok() || matches!(decoded, Err(StoreError::StoredRow)));
    }

    #[test]
    fn decode_scope_head_inverts_the_engine_encoder(
        account in "[0-9]{12}",
        region in prop_oneof![Just("global".to_owned()), "[a-z]{2}-[a-z]{4,9}-[1-9]"],
        service in "[a-z][a-z0-9-]{0,20}",
        operation in "[A-Z][A-Za-z0-9]{0,40}",
        parent in any::<bool>(),
        branch in proptest::option::of("[a-z0-9]{1,8}"),
    ) {
        let scope = key(&account, &region, &service, &operation, parent, branch.as_deref());
        prop_assume!(scope.is_ok());
        let scope = scope.map_err(|error| TestCaseError::fail(error.to_string()))?;
        let bytes = encoded_key(&scope).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let head = decode_scope_head(&bytes).map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(head.account.as_str(), account.as_str());
        prop_assert_eq!(head.region.as_str(), region.as_str());
        prop_assert_eq!(head.service.as_str(), service.as_str());
        prop_assert_eq!(head.operation.as_str(), operation.as_str());
        prop_assert_eq!(head.has_parent, parent);
    }
}

async fn database() -> TestResult<TestDatabase> {
    let database = TestDatabase::create(&admin_url()?).await?;
    let (registry, _) = catalog::registry(1, None)?;
    let store = PgStore::create(
        &DatabaseUrl::parse(database.url())?,
        registry,
        PgWriteConfig::default(),
    )
    .await?;
    store.close().await;
    Ok(database)
}

const OUTCOMES: [&str; 6] = [
    "complete",
    "partial",
    "failed",
    "inaccessible",
    "unsupported",
    "unobserved",
];

/// 2,100 distinct keys: roots and children, branches, two accounts, three
/// regions, five operations (one a byte prefix of another), one to three
/// observations each, some tied.
fn corpus() -> TestResult<Vec<ScopeKey>> {
    let mut keys = Vec::new();
    for account in [A, B] {
        for region in ["us-east-1", "us-west-2", "global"] {
            for (service, operation) in [
                ("ec2", "DescribeInstances"),
                ("ec2", "DescribeInstanceStatus"),
                ("s3", "ListBuckets"),
                ("rds", "DescribeDBInstances"),
                ("lambda", "ListFunctions"),
            ] {
                for variant in 0..70 {
                    let branch = format!("b{variant}");
                    let (parent, branch) = match variant % 3 {
                        0 => (false, Some(branch.as_str())),
                        1 => (true, Some(branch.as_str())),
                        _ => (variant % 2 == 0, Some(branch.as_str())),
                    };
                    keys.push(key(account, region, service, operation, parent, branch)?);
                }
            }
        }
    }
    Ok(keys)
}

async fn insert_corpus(pool: &PgPool, keys: &[ScopeKey]) -> TestResult {
    sqlx::query(
        "INSERT INTO inventory.sweeps(sweep_id,account,started_at) VALUES ('s0','111111111111',1),('s1','111111111111',2),('s2','222222222222',3)",
    )
    .execute(pool)
    .await?;
    for (index, scope) in keys.iter().enumerate() {
        let bytes = encoded_key(scope)?;
        let observations = (index % 3).saturating_add(1);
        for sweep in 0..observations {
            // Every eighth key is complete in every tied sweep, which
            // `latest_scope_observation` demotes to unobserved.
            let outcome = if index % 8 == 0 {
                &"complete"
            } else {
                OUTCOMES
                    .get(
                        index
                            .wrapping_add(sweep.wrapping_mul(5))
                            .checked_rem(OUTCOMES.len())
                            .ok_or("modulus")?,
                    )
                    .ok_or("outcome")?
            };
            // Every fourth key ties its last two observations.
            let observed = if index % 4 == 0 && sweep > 0 {
                100
            } else {
                i64::try_from(sweep)?.saturating_mul(10).saturating_add(100)
            };
            sqlx::query(
                "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at) VALUES($1,$2,$3,$4)",
            )
            .bind(format!("s{sweep}"))
            .bind(&bytes)
            .bind(*outcome)
            .bind(observed)
            .execute(pool)
            .await?;
        }
    }
    Ok(())
}

async fn every_page(
    snapshot: &mut Snapshot,
    filter: &ScopeOutcomeFilter<'_>,
    limit: usize,
) -> TestResult<Vec<StoredScopeOutcome>> {
    let mut rows = Vec::new();
    let mut after: Option<Box<[u8]>> = None;
    loop {
        let page = snapshot
            .latest_scope_outcomes(filter, after.as_deref(), limit)
            .await?;
        assert!(page.rows.len() <= limit);
        rows.extend(page.rows);
        match page.next {
            Some(next) => {
                assert_eq!(Some(&next), rows.last().map(|row| &row.scope_key));
                after = Some(next);
            }
            None => return Ok(rows),
        }
    }
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_pages_more_than_a_thousand_keys_once_each_with_latest_observation_outcomes()
-> TestResult {
    let database = database().await?;
    let writer = PgPool::connect(database.url()).await?;
    let keys = corpus()?;
    insert_corpus(&writer, &keys).await?;
    let reader = Database::open(database.url()).await?;
    let mut snapshot = reader.snapshot().await?;

    let all = every_page(&mut snapshot, &ScopeOutcomeFilter::default(), 1_000).await?;
    assert_eq!(all.len(), keys.len());
    assert!(
        all.windows(2)
            .all(|pair| matches!(pair, [left, right] if left.scope_key < right.scope_key))
    );
    let mut expected = keys
        .iter()
        .map(encoded_key)
        .collect::<TestResult<Vec<_>>>()?;
    expected.sort();
    assert_eq!(
        all.iter()
            .map(|row| row.scope_key.to_vec())
            .collect::<Vec<_>>(),
        expected
    );
    // Differential: every outcome is latest_scope_observation's.
    let by_bytes = keys
        .iter()
        .map(|scope| Ok((encoded_key(scope)?, scope)))
        .collect::<TestResult<BTreeMap<_, _>>>()?;
    let mut demoted = 0;
    for row in &all {
        let scope = by_bytes.get(&row.scope_key.to_vec()).ok_or("key")?;
        let latest = snapshot
            .latest_scope_observation(scope)
            .await?
            .ok_or("latest")?;
        assert_eq!(row.outcome, latest.outcome, "{scope:?}");
        demoted += usize::from(latest.outcome == ScopeOutcome::Unobserved);
    }
    assert!(demoted > 0, "the corpus exercises unobserved outcomes");
    for limit in [1, 7, 999] {
        assert_eq!(
            every_page(&mut snapshot, &ScopeOutcomeFilter::default(), limit).await?,
            all
        );
    }

    let account = AccountId::parse(B)?;
    let region = Region::parse("global")?;
    let operations = [
        (
            ServiceId::parse("ec2")?,
            OperationId::parse("DescribeInstances")?,
        ),
        (ServiceId::parse("s3")?, OperationId::parse("ListBuckets")?),
    ];
    let filters = [
        ScopeOutcomeFilter {
            account: Some(&account),
            ..ScopeOutcomeFilter::default()
        },
        ScopeOutcomeFilter {
            region: Some(&region),
            ..ScopeOutcomeFilter::default()
        },
        ScopeOutcomeFilter {
            operations: &operations,
            ..ScopeOutcomeFilter::default()
        },
        ScopeOutcomeFilter {
            roots_only: true,
            ..ScopeOutcomeFilter::default()
        },
        ScopeOutcomeFilter {
            account: Some(&account),
            region: Some(&region),
            operations: operations.get(..1).ok_or("one")?,
            roots_only: true,
        },
    ];
    for filter in &filters {
        let selected = every_page(&mut snapshot, filter, 100).await?;
        let expected = all
            .iter()
            .filter(|row| {
                head_matches(
                    &ScopeHead {
                        account: row.account.clone(),
                        region: row.region.clone(),
                        service: row.service.clone(),
                        operation: row.operation.clone(),
                        has_parent: row.has_parent,
                    },
                    filter,
                )
            })
            .cloned()
            .collect::<Vec<_>>();
        assert!(!expected.is_empty());
        assert!(expected.len() < all.len() || !filter.roots_only);
        assert_eq!(selected, expected, "{filter:?}");
    }
    // `DescribeInstanceStatus` starts with `DescribeInstances`' bytes but is
    // never selected by it.
    assert!(
        every_page(&mut snapshot, &filters[2], 1_000)
            .await?
            .iter()
            .all(|row| row.operation.as_str() != "DescribeInstanceStatus")
    );
    snapshot.finish().await?;
    reader.close().await;
    writer.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_pages_see_only_their_snapshot_while_writers_commit_between_pages() -> TestResult {
    let database = database().await?;
    let writer = PgPool::connect(database.url()).await?;
    let keys = corpus()?;
    insert_corpus(&writer, &keys).await?;
    let reader = Database::open(database.url()).await?;
    let mut snapshot = reader.snapshot().await?;
    let first = snapshot
        .latest_scope_outcomes(&ScopeOutcomeFilter::default(), None, 1_000)
        .await?;
    let next = first
        .next
        .clone()
        .ok_or_else(|| format!("second page after {} rows", first.rows.len()))?;
    let mut before = reader.snapshot().await?;
    let expected = every_page(&mut before, &ScopeOutcomeFilter::default(), 1_000).await?;
    before.finish().await?;
    // A key sorting after the cursor, and a newer observation of a key not
    // yet read, both committed between pages.
    let late = encoded_key(&key(B, "us-west-2", "zzz", "ListLate", false, None)?)?;
    let pending = keys
        .iter()
        .map(encoded_key)
        .collect::<TestResult<BTreeSet<_>>>()?
        .into_iter()
        .rfind(|bytes| bytes.as_slice() > &*next)
        .ok_or("unread key")?;
    sqlx::query(
        "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at) VALUES('late',$1,'complete',999),('late',$2,'failed',999)",
    )
    .bind(&late)
    .bind(&pending)
    .execute(&writer)
    .await?;
    let mut rows = first.rows;
    let mut after = Some(next);
    while let Some(cursor) = after {
        let page = snapshot
            .latest_scope_outcomes(&ScopeOutcomeFilter::default(), Some(&cursor), 1_000)
            .await?;
        rows.extend(page.rows);
        after = page.next;
    }
    assert_eq!(rows, expected);
    assert!(rows.iter().all(|row| *row.scope_key != *late));
    snapshot.finish().await?;
    let mut fresh = reader.snapshot().await?;
    let latest = every_page(&mut fresh, &ScopeOutcomeFilter::default(), 1_000).await?;
    assert_eq!(latest.len(), keys.len() + 1);
    assert_eq!(
        latest
            .iter()
            .find(|row| *row.scope_key == *pending)
            .map(|row| row.outcome),
        Some(ScopeOutcome::Failed)
    );
    fresh.finish().await?;
    reader.close().await;
    writer.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_refuses_a_malformed_key_even_when_a_filter_would_skip_it() -> TestResult {
    let database = database().await?;
    let writer = PgPool::connect(database.url()).await?;
    let good = encoded_key(&key(A, "us-east-1", "ec2", "DescribeVpcs", false, None)?)?;
    let mut truncated = good.clone();
    truncated.truncate(good.len() - 1);
    for (sweep, bytes) in [("s1", good.clone()), ("s2", truncated), ("s3", vec![0, 0])] {
        sqlx::query(
            "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at) VALUES($1,$2,'complete',1)",
        )
        .bind(sweep)
        .bind(bytes)
        .execute(&writer)
        .await?;
    }
    let reader = Database::open(database.url()).await?;
    let mut snapshot = reader.snapshot().await?;
    let account = AccountId::parse(B)?;
    for filter in [
        ScopeOutcomeFilter::default(),
        ScopeOutcomeFilter {
            account: Some(&account),
            roots_only: true,
            ..ScopeOutcomeFilter::default()
        },
    ] {
        assert!(matches!(
            snapshot.latest_scope_outcomes(&filter, None, 1_000).await,
            Err(StoreError::StoredRow)
        ));
    }
    // After the malformed keys, the cursor reads on normally.
    let page = snapshot
        .latest_scope_outcomes(&ScopeOutcomeFilter::default(), Some(&good), 10)
        .await?;
    assert!(page.rows.is_empty() && page.next.is_none());
    snapshot.finish().await?;
    reader.close().await;
    writer.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_refuses_a_bad_parent_flag_under_roots_only() -> TestResult {
    let database = database().await?;
    let writer = PgPool::connect(database.url()).await?;
    let mut bad = encoded_key(&key(A, "us-east-1", "ec2", "DescribeVpcs", false, None)?)?;
    let flag = bad.len() - 1;
    *bad.get_mut(flag).ok_or("flag")? = 2;
    sqlx::query(
        "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at) VALUES('s1',$1,'complete',1)",
    )
    .bind(bad)
    .execute(&writer)
    .await?;
    let reader = Database::open(database.url()).await?;
    let mut snapshot = reader.snapshot().await?;
    let account = AccountId::parse(A)?;
    let filter = ScopeOutcomeFilter {
        account: Some(&account),
        roots_only: true,
        ..ScopeOutcomeFilter::default()
    };
    assert!(matches!(
        snapshot.latest_scope_outcomes(&filter, None, 1_000).await,
        Err(StoreError::StoredRow)
    ));
    snapshot.finish().await?;
    reader.close().await;
    writer.close().await;
    database.finish().await?;
    Ok(())
}

/// Builds a structurally complete scope head: four length-prefixed fields
/// followed by a parent flag byte of 0.
fn head_key(account: &str, region: &str, service: &str, operation: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    for field in [account, region, service, operation] {
        let len = u32::try_from(field.len()).unwrap_or(u32::MAX);
        bytes.extend(len.to_be_bytes());
        bytes.extend(field.as_bytes());
    }
    bytes.push(0);
    bytes
}

/// A structurally complete head whose account field is twelve lowercase
/// letters. `AccountId::parse` requires twelve digits, so decoding must refuse
/// it; an exact-byte account filter on a valid account would otherwise skip the
/// key before decoding ever saw it.
#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_refuses_a_semantically_invalid_account_field_that_a_filter_would_hide() -> TestResult {
    let database = database().await?;
    let writer = PgPool::connect(database.url()).await?;
    sqlx::query(
        "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at) VALUES('s1',$1,'complete',1)",
    )
    .bind(head_key("xxxxxxxxxxxx", "us-east-1", "ec2", "DescribeVpcs"))
    .execute(&writer)
    .await?;
    let reader = Database::open(database.url()).await?;
    let mut snapshot = reader.snapshot().await?;
    let account = AccountId::parse(A)?;
    assert!(matches!(
        snapshot
            .latest_scope_outcomes(
                &ScopeOutcomeFilter {
                    account: Some(&account),
                    ..ScopeOutcomeFilter::default()
                },
                None,
                1_000,
            )
            .await,
        Err(StoreError::StoredRow)
    ));
    snapshot.finish().await?;
    reader.close().await;
    writer.close().await;
    database.finish().await?;
    Ok(())
}

/// A structurally complete head whose region field `us-east` lacks the trailing
/// numeric suffix `Region::parse` requires. The exact-byte region filter on
/// `us-east-1` would otherwise skip the key before decoding rejects it.
#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_refuses_a_semantically_invalid_region_field_that_a_filter_would_hide() -> TestResult {
    let database = database().await?;
    let writer = PgPool::connect(database.url()).await?;
    sqlx::query(
        "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at) VALUES('s1',$1,'complete',1)",
    )
    .bind(head_key("111111111111", "us-east", "ec2", "DescribeVpcs"))
    .execute(&writer)
    .await?;
    let reader = Database::open(database.url()).await?;
    let mut snapshot = reader.snapshot().await?;
    let region = Region::parse("us-east-1")?;
    assert!(matches!(
        snapshot
            .latest_scope_outcomes(
                &ScopeOutcomeFilter {
                    region: Some(&region),
                    ..ScopeOutcomeFilter::default()
                },
                None,
                1_000,
            )
            .await,
        Err(StoreError::StoredRow)
    ));
    snapshot.finish().await?;
    reader.close().await;
    writer.close().await;
    database.finish().await?;
    Ok(())
}

/// A structurally complete head whose service field `EC2` violates the service
/// charset (first byte must be lowercase-or-digit, and every byte must be
/// `[a-z0-9-]`). The exact-byte operation filter on `ec2` would otherwise skip
/// the key before decoding rejects the service.
#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_refuses_a_semantically_invalid_service_field_that_a_filter_would_hide() -> TestResult {
    let database = database().await?;
    let writer = PgPool::connect(database.url()).await?;
    sqlx::query(
        "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at) VALUES('s1',$1,'complete',1)",
    )
    .bind(head_key("111111111111", "us-east-1", "EC2", "DescribeVpcs"))
    .execute(&writer)
    .await?;
    let reader = Database::open(database.url()).await?;
    let mut snapshot = reader.snapshot().await?;
    let operations = [(ServiceId::parse("ec2")?, OperationId::parse("DescribeVpcs")?)];
    assert!(matches!(
        snapshot
            .latest_scope_outcomes(
                &ScopeOutcomeFilter {
                    operations: &operations,
                    ..ScopeOutcomeFilter::default()
                },
                None,
                1_000,
            )
            .await,
        Err(StoreError::StoredRow)
    ));
    snapshot.finish().await?;
    reader.close().await;
    writer.close().await;
    database.finish().await?;
    Ok(())
}

/// A structurally complete head whose operation field `Describe-Vpcs` contains
/// a hyphen, which `OperationId::parse` rejects. The exact-byte operation filter
/// on `DescribeVpcs` would otherwise skip the key before decoding rejects it.
#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_refuses_a_semantically_invalid_operation_field_that_a_filter_would_hide() -> TestResult {
    let database = database().await?;
    let writer = PgPool::connect(database.url()).await?;
    sqlx::query(
        "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at) VALUES('s1',$1,'complete',1)",
    )
    .bind(head_key("111111111111", "us-east-1", "ec2", "Describe-Vpcs"))
    .execute(&writer)
    .await?;
    let reader = Database::open(database.url()).await?;
    let mut snapshot = reader.snapshot().await?;
    let operations = [(ServiceId::parse("ec2")?, OperationId::parse("DescribeVpcs")?)];
    assert!(matches!(
        snapshot
            .latest_scope_outcomes(
                &ScopeOutcomeFilter {
                    operations: &operations,
                    ..ScopeOutcomeFilter::default()
                },
                None,
                1_000,
            )
            .await,
        Err(StoreError::StoredRow)
    ));
    snapshot.finish().await?;
    reader.close().await;
    writer.close().await;
    database.finish().await?;
    Ok(())
}

/// The planner must not inline the chained offset computations into one
/// expression: inlined, the filter grows to hundreds of kilobytes and costs
/// tens of microseconds per stored observation, so a selective scope read
/// over a large history passes the statement timeout.
#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_page_plan_keeps_the_key_offsets_small() -> TestResult {
    let database = database().await?;
    let pool = PgPool::connect(database.url()).await?;
    let explain = format!("EXPLAIN {}", PAGE.as_str());
    let rows = sqlx::query(sqlx::AssertSqlSafe(explain.as_str()))
        .bind(Some(vec![0_u8]))
        .bind(Some(vec![0_u8, 0, 0, 1, b'1']))
        .bind(Some(vec![0_u8, 0, 0, 1, b'r']))
        .bind(Some(vec![vec![0_u8, 0, 0, 1, b's', 0, 0, 0, 1, b'o']]))
        .bind(true)
        .bind(1_001_i64)
        .fetch_all(&pool)
        .await?;
    let bytes = rows
        .iter()
        .map(|row| row.try_get::<String, _>(0).map(|line| line.len()))
        .sum::<Result<usize, _>>()?;
    assert!(bytes < 65_536, "plan is {bytes} bytes");
    pool.close().await;
    database.finish().await?;
    Ok(())
}
