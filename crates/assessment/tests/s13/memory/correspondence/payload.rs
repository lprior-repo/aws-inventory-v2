use super::stale_charge::oversized_observations;
use super::{
    CHILD_BINDINGS, FIRST_DIGEST, TestResult, charged_queue, claim_one, memory, pure_page, work_for,
};
use inventory_assessment::snapshot::s13::{Committed, PageCommitError, commit_charged_page};
use inventory_core::inventory::page_charge::{MAX_PAGE_PAYLOAD_BYTES, PageChargeError};
use inventory_core::inventory::{AccountId, Kind, Observation, Region, ResourceId, ResourceKey};
use inventory_core::record::{Exclusions, FieldId, Key, MAX_RECORD_BYTES, Record, Value};
use inventory_engine::inventory::{InventoryStore, PageCommit, WorkLease};
use std::collections::BTreeMap;

#[tokio::test]
async fn live_charged_payload_limit_rejects_then_accepts_exact_maximum_retry() -> TestResult {
    let (registry, _) = super::super::super::postgres_support::registry(3, None)?;
    let catalog = *registry.digest();
    let account = AccountId::parse("123456789012")?;
    let sweep = inventory_engine::inventory::SweepId::new("s13-live-charged-payload".to_owned())?;
    let root = work_for(&account, "ListThings1", None, CHILD_BINDINGS)?;
    let store = memory(&account, registry)?;
    let mut queue = charged_queue(&sweep, &root, catalog)?;
    store.create_sweep_manifest(&sweep, &account).await?;
    store.seed_works(&[root.spec(&sweep)?]).await?;

    let lease = claim_one(&store, &mut queue, &sweep, &root, 1_000).await?;
    let oversized = payload_page(lease.clone(), oversized_observations(&account)?);
    assert!(oversized.page_charge().payload_bytes()? > MAX_PAGE_PAYLOAD_BYTES);
    let admitted = store.admit_page(&oversized)?;
    assert_eq!(admitted.catalog_digest(), &catalog);
    let digest = queue.checkpoint_digest();
    let bytes = queue.logical_bytes();
    let history_len = queue.history_len();
    let summary = store.sweep_summary(&sweep).await?;

    assert!(matches!(
        commit_charged_page(
            &mut queue,
            &root.identity,
            pure_page(&root, &oversized, None),
            Vec::new(),
            admitted,
        ),
        Err(PageCommitError::Admission(PageChargeError::PayloadLimit))
    ));
    assert_eq!(queue.checkpoint_digest(), digest);
    assert_eq!(queue.logical_bytes(), bytes);
    assert_eq!(queue.history_len(), history_len);
    root.assert_lease(&queue, &lease)?;
    assert_eq!(store.sweep_summary(&sweep).await?, summary);
    drop(oversized);

    let retry = exact_max_page(lease, &account)?;
    assert_eq!(retry.page_charge().payload_bytes()?, MAX_PAGE_PAYLOAD_BYTES);
    let admitted = store.admit_page(&retry)?;
    assert_eq!(admitted.catalog_digest(), &catalog);
    assert_eq!(
        commit_charged_page(
            &mut queue,
            &root.identity,
            pure_page(&root, &retry, None),
            Vec::new(),
            admitted,
        )?,
        Committed {
            repeated: false,
            held_until_ms: None,
        }
    );
    let state = root.state(&queue)?;
    assert_eq!(state.token(), Some(b"payload-next".as_slice()));
    assert_eq!(state.history(), &[FIRST_DIGEST]);
    assert_eq!(state.outcome(), None);
    assert_eq!(state.generation(), 1);
    Ok(())
}

fn payload_page(lease: WorkLease, observations: Vec<Observation>) -> PageCommit {
    PageCommit {
        lease,
        observations,
        edges: Vec::new(),
        unresolved: Vec::new(),
        tags: Vec::new(),
        next_token: Some(b"payload-next".to_vec()),
        continuation_digest: Some(FIRST_DIGEST),
        children: Vec::new(),
        done: false,
        observed_at_ms: 1_001,
    }
}

fn exact_max_page(lease: WorkLease, account: &AccountId) -> TestResult<PageCommit> {
    const OBSERVATIONS: usize = 5;
    const TEXT_HEADER_GROWTH: usize = 4;
    let observations = (0..OBSERVATIONS)
        .map(|index| payload_observation(account, index, 0))
        .collect::<TestResult<Vec<_>>>()?;
    let mut page = payload_page(lease, observations);
    let current = page.page_charge().payload_bytes()?;
    let additional = MAX_PAGE_PAYLOAD_BYTES
        .checked_sub(current)
        .ok_or("initial exact-boundary payload is over the limit")?;
    let text_bytes = additional
        .checked_sub(OBSERVATIONS * TEXT_HEADER_GROWTH)
        .ok_or("exact-boundary payload does not fit text records")?;
    let base_len = text_bytes / OBSERVATIONS;
    let remainder = text_bytes % OBSERVATIONS;
    for (index, observation) in page.observations.iter_mut().enumerate() {
        let length = base_len + if index < remainder { 1 } else { 0 };
        if length <= u16::MAX as usize || length > MAX_RECORD_BYTES - 7 {
            return Err("exact-boundary text does not fit the encoded record".into());
        }
        *observation = payload_observation(account, index, length)?;
    }
    if page.page_charge().payload_bytes()? != MAX_PAGE_PAYLOAD_BYTES {
        return Err("failed to construct an exact-maximum page payload".into());
    }
    Ok(page)
}

fn payload_observation(
    account: &AccountId,
    index: usize,
    text_bytes: usize,
) -> TestResult<Observation> {
    let fields = BTreeMap::from([(
        Key::Field(FieldId::new(4)?),
        Value::Text("x".repeat(text_bytes)),
    )]);
    Ok(Observation::new(
        ResourceKey {
            account: account.clone(),
            region: Region::Global,
            kind: Kind::parse("AWS::Example::Kind1")?,
            id: ResourceId::parse(&format!("payload-{index}"))?,
        },
        Record::encode(&Value::Map(fields))?,
        &Exclusions::none(),
        None,
    )?)
}
