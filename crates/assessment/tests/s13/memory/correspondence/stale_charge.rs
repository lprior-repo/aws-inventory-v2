use super::{
    CHILD_BINDINGS, FIRST_DIGEST, SECOND_DIGEST, TestResult, charged_queue, claim_one,
    continuation, memory, observation, pure_page, work_for,
};
use inventory_assessment::snapshot::s13::{
    Committed, PageCommitError, SweepError, commit_charged_page,
};
use inventory_core::inventory::{AccountId, Kind, Observation, Region, ResourceId, ResourceKey};
use inventory_core::record::{Exclusions, FieldId, Key, Record, Value};
use inventory_engine::inventory::{InventoryStore, PageCommit};
use std::collections::BTreeMap;

#[tokio::test]
async fn catalog_bound_stale_over_payload_page_preserves_queue_and_allows_retry() -> TestResult {
    let (registry, _) = super::super::super::postgres_support::registry(3, None)?;
    let catalog = *registry.digest();
    let account = AccountId::parse("123456789012")?;
    let sweep = inventory_engine::inventory::SweepId::new("s13-stale-charged-payload".to_owned())?;
    let root = work_for(&account, "ListThings1", None, CHILD_BINDINGS)?;
    let store = memory(&account, registry)?;
    let mut queue = charged_queue(&sweep, &root, catalog)?;
    store.create_sweep_manifest(&sweep, &account).await?;
    store.seed_works(&[root.spec(&sweep)?]).await?;

    let original = claim_one(&store, &mut queue, &sweep, &root, 1_000).await?;
    let accepted = continuation(
        original.clone(),
        1_001,
        b"accepted-next",
        FIRST_DIGEST,
        Some(observation(
            &account,
            "AWS::Example::Kind1",
            "accepted-page",
        )?),
        None,
    );
    let admitted = store.admit_page(&accepted)?;
    assert_eq!(admitted.catalog_digest(), &catalog);
    assert_eq!(
        commit_charged_page(
            &mut queue,
            &root.identity,
            pure_page(&root, &accepted, None),
            Vec::new(),
            admitted,
        )?,
        Committed {
            repeated: false,
            held_until_ms: None,
        }
    );
    assert_eq!(
        store.commit_page(accepted).await?.next_generation,
        Some(original.generation())
    );

    let current = claim_one(&store, &mut queue, &sweep, &root, 1_002).await?;
    let observations = oversized_observations(&account)?;
    let stale = PageCommit {
        lease: original,
        observations,
        edges: Vec::new(),
        unresolved: Vec::new(),
        tags: Vec::new(),
        next_token: None,
        continuation_digest: None,
        children: Vec::new(),
        done: true,
        observed_at_ms: 1_003,
    };
    assert!(
        stale.page_charge().payload_bytes()?
            > inventory_core::inventory::page_charge::MAX_PAGE_PAYLOAD_BYTES
    );
    let resolved_admitted = store.admit_page(&stale)?;
    assert_eq!(resolved_admitted.catalog_digest(), &catalog);
    let digest = queue.checkpoint_digest();
    let bytes = queue.logical_bytes();
    let history_len = queue.history_len();
    let summary = store.sweep_summary(&sweep).await?;

    assert!(matches!(
        commit_charged_page(
            &mut queue,
            &root.identity,
            pure_page(&root, &stale, None),
            Vec::new(),
            resolved_admitted,
        ),
        Err(PageCommitError::Queue(SweepError::Stale))
    ));
    assert_eq!(queue.checkpoint_digest(), digest);
    assert_eq!(queue.logical_bytes(), bytes);
    assert_eq!(queue.history_len(), history_len);
    root.assert_lease(&queue, &current)?;
    assert_eq!(
        root.state(&queue)?.token(),
        Some(b"accepted-next".as_slice())
    );
    assert_eq!(root.state(&queue)?.history(), &[FIRST_DIGEST]);
    assert_eq!(store.sweep_summary(&sweep).await?, summary);

    let retry = continuation(
        current,
        1_004,
        b"retry-next",
        SECOND_DIGEST,
        Some(observation(&account, "AWS::Example::Kind1", "retry-page")?),
        None,
    );
    let resolved_admitted = store.admit_page(&retry)?;
    assert_eq!(resolved_admitted.catalog_digest(), &catalog);
    assert_eq!(
        commit_charged_page(
            &mut queue,
            &root.identity,
            pure_page(&root, &retry, None),
            Vec::new(),
            resolved_admitted,
        )?,
        Committed {
            repeated: false,
            held_until_ms: None,
        }
    );
    assert_eq!(
        store.commit_page(retry).await?.next_generation,
        Some(root.state(&queue)?.generation())
    );
    assert_eq!(root.state(&queue)?.token(), Some(b"retry-next".as_slice()));
    assert_eq!(
        root.state(&queue)?.history(),
        &[FIRST_DIGEST, SECOND_DIGEST]
    );
    Ok(())
}

pub(super) fn oversized_observations(account: &AccountId) -> TestResult<Vec<Observation>> {
    let exclusions = Exclusions::none();
    (0..5)
        .map(|index| {
            let fields = BTreeMap::from([(
                Key::Field(FieldId::new(4)?),
                Value::Text("x".repeat(
                    inventory_core::inventory::page_charge::MAX_PAGE_PAYLOAD_BYTES / 5 + 1,
                )),
            )]);
            Observation::new(
                ResourceKey {
                    account: account.clone(),
                    region: Region::Global,
                    kind: Kind::parse("AWS::Example::Kind1")?,
                    id: ResourceId::parse(&format!("oversized-{index}"))?,
                },
                Record::encode(&Value::Map(fields))?,
                &exclusions,
                None,
            )
            .map_err(Into::into)
        })
        .collect()
}
