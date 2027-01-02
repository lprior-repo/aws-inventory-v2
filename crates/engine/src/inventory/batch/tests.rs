use super::*;
use crate::inventory::{SweepId, WorkLease, WorkSpec};
use inventory_core::inventory::{
    AccountId, Edge, EdgeSource, Kind, OperationId, ReferenceTarget, Region, Relation, ResourceId,
    ResourceKey, ScopeKey, ScopeOutcome, ServiceId, Tag, TagCoverage, UnresolvedReference,
};
use inventory_core::record::{ContentHash, Exclusions, FieldId, Key, Record, Value};
use std::collections::BTreeMap;
use std::sync::Arc;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const ROW_LIMITS: [usize; 6] = [100_000, 10_000, 10_000, 50_000, 50_000, 10_000];
const PAGE_RECORD_BYTES: usize = 15;
const EMPTY_DISCOVERY_CONTEXT_BYTES: usize = 5;

fn scope(index: usize) -> Result<ScopeKey, inventory_core::inventory::InventoryError> {
    ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("fixture")?,
        OperationId::parse(&format!("Describe{index}"))?,
        None,
    )
}

fn lease(index: usize) -> Result<WorkLease, Box<dyn std::error::Error>> {
    let scope = scope(index)?;
    Ok(WorkLease {
        sweep: SweepId::new("batch-count-fixture".into())?,
        payload: crate::inventory::work::LeasePayload::shared(scope, Vec::new(), Vec::new()),
        generation: 1,
        token: None,
        lease_until_ms: 100,
        pending_work: None,
        coordinator: None,
    })
}

fn page(index: usize) -> Result<BatchCommit, Box<dyn std::error::Error>> {
    Ok(BatchCommit {
        page: crate::inventory::PageCommit {
            lease: lease(index)?,
            observations: Vec::new(),
            edges: Vec::new(),
            unresolved: Vec::new(),
            tags: Vec::new(),
            next_token: None,
            continuation_digest: None,
            children: vec![WorkSpec::new(
                SweepId::new("batch-count-fixture".into())?,
                scope(index + 100)?,
                None,
                Vec::new(),
            )?],
            done: true,
            observed_at_ms: 1,
        },
        keep_ms: None,
    })
}

fn resource_key(kind: &str, id: &str) -> Result<ResourceKey, Box<dyn std::error::Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

fn page_scope(
    operation: &str,
    context: ContentHash,
) -> Result<ScopeKey, Box<dyn std::error::Error>> {
    Ok(ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("fixture")?,
        OperationId::parse(operation)?,
        Some(resource_key("aws::fixture::Parent", "parent-1")?),
    )?
    .with_branch("child_branch".into())?
    .with_context(context))
}

fn child_scope(operation: &str) -> Result<ScopeKey, Box<dyn std::error::Error>> {
    Ok(ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("fixture")?,
        OperationId::parse(operation)?,
        Some(resource_key("aws::fixture::Parent", "parent-1")?),
    )?
    .with_branch("child_branch".into())?)
}

fn page_record() -> Result<Record, Box<dyn std::error::Error>> {
    Ok(Record::encode(&Value::Map(BTreeMap::from([(
        Key::Name("name".into()),
        Value::Text("resource".into()),
    )])))?)
}

fn detailed_contents() -> Result<
    (
        inventory_core::inventory::Observation,
        Edge,
        UnresolvedReference,
        crate::inventory::TagObservation,
    ),
    Box<dyn std::error::Error>,
> {
    let key = resource_key("aws::fixture::Resource", "resource-1")?;
    let target_key = resource_key("aws::fixture::Target", "target-id")?;
    let exclusions = Exclusions::new(vec![vec![FieldId::new(2)?]])?.with_map_keys(vec![
        inventory_core::record::MapKeyExclusion::new(vec![FieldId::new(3)?], "volatile")?,
    ])?;
    let observation = inventory_core::inventory::Observation::new(
        key.clone(),
        page_record()?,
        &exclusions,
        Some(Arc::from("resource-display")),
    )?;
    let target = ReferenceTarget::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        Kind::parse("aws::fixture::Target")?,
        vec![FieldId::new(4)?],
        ResourceId::parse("target-id")?,
    )?;
    Ok((
        observation,
        Edge {
            from: key.clone(),
            to: target_key,
            relation: Relation::parse("owns")?,
            source: EdgeSource::Model,
        },
        UnresolvedReference {
            from: key.clone(),
            relation: Relation::parse("references")?,
            source: EdgeSource::ReviewedRule,
            target,
        },
        crate::inventory::TagObservation::new(
            key,
            TagCoverage::Complete,
            vec![Tag::new("environment", "production")?],
        )?,
    ))
}

fn detailed_page(
    child_member: bool,
    token_len: usize,
) -> Result<BatchCommit, Box<dyn std::error::Error>> {
    let sweep = SweepId::new("batch-page-fixture".into())?;
    let (context, context_digest) =
        inventory_core::inventory::DiscoveryContext::empty().encode_with_discriminator()?;
    let scope = page_scope("DescribePage", context_digest)?;
    let mut child = WorkSpec::new(
        sweep.clone(),
        child_scope("DescribeChild")?,
        Some(vec![0x51, 0x52]),
        Vec::new(),
    )?;
    if child_member {
        child.mark_scope_member(ResourceId::parse("child-member")?);
    }

    let (observation, edge, unresolved, tags) = detailed_contents()?;
    let lease = WorkLease {
        sweep: sweep.clone(),
        payload: crate::inventory::work::LeasePayload::shared(scope, vec![0x41; 2], context),
        generation: 1,
        token: Some(Arc::<[u8]>::from(vec![0x43, 0x44])),
        lease_until_ms: 100,
        pending_work: None,
        coordinator: None,
    };

    Ok(BatchCommit {
        page: crate::inventory::PageCommit {
            lease,
            observations: vec![observation],
            edges: vec![edge],
            unresolved: vec![unresolved],
            tags: vec![tags],
            next_token: Some(vec![0xa5; token_len]),
            continuation_digest: Some([0x77; 32]),
            children: vec![child],
            done: false,
            observed_at_ms: 1,
        },
        keep_ms: None,
    })
}

fn expected_detailed_page_bytes(
    child_member: bool,
    token_len: usize,
    record_bytes: usize,
    context_len: usize,
) -> usize {
    let account = "123456789012";
    let region = "us-east-1";
    let resource_key_bytes =
        |kind: &str, id: &str| account.len() + region.len() + kind.len() + id.len();
    let scope_bytes = |operation: &str, has_context: bool| {
        account.len()
            + region.len()
            + "fixture".len()
            + operation.len()
            + resource_key_bytes("aws::fixture::Parent", "parent-1")
            + "child_branch".len()
            + usize::from(has_context) * 32
    };
    let resource = resource_key_bytes("aws::fixture::Resource", "resource-1");
    let target = resource_key_bytes("aws::fixture::Target", "target-id");
    let lease =
        "batch-page-fixture".len() + scope_bytes("DescribePage", true) + 2 + context_len + 2;
    let observation = resource + record_bytes + "resource-display".len() + 4 + 4 + "volatile".len();
    let edge = resource + target + "owns".len();
    let unresolved = resource
        + "references".len()
        + account.len()
        + region.len()
        + "aws::fixture::Target".len()
        + "target-id".len()
        + 4
        + "aws::fixture::Target".len();
    let tags = resource + "environment".len() + "production".len();
    let child = "batch-page-fixture".len()
        + scope_bytes("DescribeChild", false)
        + 1
        + 2
        + usize::from(child_member) * "child-member".len();

    lease + token_len + observation + edge + unresolved + tags + child
}

fn finish(index: usize) -> Result<WorkCommit, Box<dyn std::error::Error>> {
    Ok(WorkCommit::Finish(ScopeFinish {
        lease: lease(index)?,
        outcome: ScopeOutcome::Complete,
        observed_at_ms: 1,
        detail: None,
        carry_forward: None,
    }))
}

fn row_counts(index: usize, count: usize) -> [usize; 6] {
    std::array::from_fn(|slot| usize::from(slot == index) * count)
}

#[test]
fn each_row_limit_accepts_exact_limit_and_rejects_one_more_transactionally() -> TestResult {
    for (index, limit) in ROW_LIMITS.into_iter().enumerate() {
        let mut counts = BatchCounts::default();
        counts.add_counts(row_counts(index, limit), 0, false)?;
        let admitted = counts;
        assert_eq!(counts.rows, row_counts(index, limit));
        assert!(matches!(
            counts.add_counts(row_counts(index, 1), 0, false),
            Err(StoreError::Invalid(
                "commit batch payload or row counts exceed bounds"
            ))
        ));
        assert_eq!(counts, admitted);
    }
    Ok(())
}

#[test]
fn payload_and_independent_item_limits_admit_exact_bound_and_reject_overflow() -> TestResult {
    let mut payload = BatchCounts::default();
    payload.add_counts([0; 6], MAX_COMMIT_BATCH_BYTES, false)?;
    let admitted_payload = payload;
    assert_eq!(payload.payload_bytes(), MAX_COMMIT_BATCH_BYTES);
    assert!(matches!(
        payload.add_counts([0; 6], 1, false),
        Err(StoreError::Invalid(
            "commit batch payload or row counts exceed bounds"
        ))
    ));
    assert_eq!(payload, admitted_payload);

    let item = WorkCommit::Page(page(90)?);
    let mut items = BatchCounts::default();
    std::iter::repeat_n((), MAX_COMMIT_BATCH_PAGES).try_for_each(|()| items.try_add_work(&item))?;
    assert_eq!(items.items(), MAX_COMMIT_BATCH_PAGES);
    let admitted_items = items;
    assert!(matches!(
        items.try_add_work(&item),
        Err(StoreError::Invalid(
            "commit batch payload or row counts exceed bounds"
        ))
    ));
    assert_eq!(items, admitted_items);
    Ok(())
}

fn assert_detailed_page_contents(item: &BatchCommit) {
    let page = &item.page;
    assert_eq!(page.lease.scope().account().as_str(), "123456789012");
    assert_eq!(page.lease.scope().region().as_str(), "us-east-1");
    assert_eq!(page.lease.scope().service().as_str(), "fixture");
    assert_eq!(page.lease.scope().operation().as_str(), "DescribePage");
    assert_eq!(
        page.lease.scope().parent().map(|key| key.id.as_str()),
        Some("parent-1")
    );
    assert_eq!(page.lease.scope().branch(), Some("child_branch"));
    assert!(page.lease.scope().context().is_some());
    assert_eq!(page.observations.len(), 1);
    assert_eq!(page.observations[0].key().id.as_str(), "resource-1");
    assert_eq!(page.observations[0].name(), Some("resource-display"));
    assert_eq!(page.edges.len(), 1);
    assert_eq!(page.edges[0].relation.as_str(), "owns");
    assert_eq!(page.unresolved.len(), 1);
    assert_eq!(page.unresolved[0].target.value().as_str(), "target-id");
    assert_eq!(page.tags.len(), 1);
    assert_eq!(page.tags[0].coverage(), TagCoverage::Complete);
    assert_eq!(page.tags[0].tags().len(), 1);
    assert_eq!(page.tags[0].tags()[0].key(), "environment");
    assert_eq!(page.tags[0].tags()[0].value(), "production");
    assert_eq!(page.children.len(), 1);
    assert_eq!(
        page.children[0]
            .scope_member
            .as_ref()
            .map(ResourceId::as_str),
        Some("child-member")
    );
}

#[test]
fn page_payload_bytes_match_independent_oracle_at_scope_tag_child_and_token_boundaries()
-> TestResult {
    let record_bytes = PAGE_RECORD_BYTES;
    assert_eq!(page_record()?.as_bytes().len(), record_bytes);
    let context_len = EMPTY_DISCOVERY_CONTEXT_BYTES;
    assert_eq!(
        inventory_core::inventory::DiscoveryContext::empty()
            .encode()?
            .len(),
        context_len
    );
    let with_member = detailed_page(true, 3)?;
    let expected_with_member = expected_detailed_page_bytes(true, 3, record_bytes, context_len);
    assert_detailed_page_contents(&with_member);
    assert_eq!(
        with_member.page.next_token.as_deref(),
        Some([0xa5; 3].as_slice())
    );
    assert_eq!(with_member.page.continuation_digest, Some([0x77; 32]));
    assert!(!with_member.page.done);
    assert_eq!(with_member.payload_bytes()?, expected_with_member);
    let mut counts = BatchCounts::default();
    counts.try_add(&with_member)?;
    assert_eq!(counts.payload_bytes(), expected_with_member);
    assert_eq!(counts.pages(), 1);

    let without_member = detailed_page(false, 3)?;
    let expected_without_member = expected_detailed_page_bytes(false, 3, record_bytes, context_len);
    assert_eq!(without_member.payload_bytes()?, expected_without_member);
    assert!(without_member.page.children[0].scope_member.is_none());
    assert_eq!(
        expected_with_member - expected_without_member,
        "child-member".len()
    );
    assert_eq!(
        with_member.payload_bytes()? - without_member.payload_bytes()?,
        "child-member".len()
    );

    let token_limit = super::super::MAX_TOKEN_BYTES;
    let boundary_page = detailed_page(true, token_limit)?;
    assert_eq!(
        boundary_page.page.next_token.as_ref().map(Vec::len),
        Some(token_limit)
    );
    let expected_boundary =
        expected_detailed_page_bytes(true, token_limit, record_bytes, context_len);
    assert_eq!(boundary_page.payload_bytes()?, expected_boundary);
    assert_eq!(expected_boundary - expected_with_member, token_limit - 3);
    assert_eq!(
        boundary_page.payload_bytes()? - with_member.payload_bytes()?,
        token_limit - 3
    );
    let mut boundary_counts = BatchCounts::default();
    boundary_counts.try_add(&boundary_page)?;
    assert_eq!(boundary_counts.payload_bytes(), expected_boundary);
    assert_eq!(boundary_counts.pages(), 1);
    Ok(())
}

#[test]
fn checked_counter_overflow_has_exact_error_and_does_not_mutate_accumulator() {
    let mut counts = BatchCounts {
        rows: [usize::MAX, 0, 0, 0, 0, 0],
        ..BatchCounts::default()
    };
    let admitted = counts;
    assert!(matches!(
        counts.add_counts([1, 0, 0, 0, 0, 0], 0, false),
        Err(StoreError::Invalid("commit batch size overflow"))
    ));
    assert_eq!(counts, admitted);
    assert!(matches!(
        add(usize::MAX, 1),
        Err(StoreError::Invalid("commit batch size overflow"))
    ));
}

#[test]
fn rejected_item_and_invalid_terminal_finish_leave_existing_counts_unchanged() -> TestResult {
    let mut counts = BatchCounts::default();
    counts.try_add(&page(1)?)?;
    let admitted = counts;
    let mut invalid = page(2)?;
    invalid.keep_ms = Some(0);
    assert!(matches!(
        counts.try_add(&invalid),
        Err(StoreError::Invalid("invalid lease interval"))
    ));
    assert_eq!(counts, admitted);

    let mut invalid_finish = finish(3)?;
    if let WorkCommit::Finish(item) = &mut invalid_finish {
        item.observed_at_ms = -1;
    }
    assert!(matches!(
        counts.try_add_work(&invalid_finish),
        Err(StoreError::Invalid("negative observation timestamp"))
    ));
    assert_eq!(counts, admitted);
    Ok(())
}

#[test]
fn cached_partition_merge_matches_sequential_validated_mixed_inputs() -> TestResult {
    let work = [
        WorkCommit::Page(page(1)?),
        finish(2)?,
        WorkCommit::Page(page(3)?),
        finish(4)?,
    ];
    let mut sequential = BatchCounts::default();
    work.iter()
        .try_for_each(|item| sequential.try_add_work(item))?;

    let mut first_partition = BatchCounts::default();
    work.iter()
        .take(2)
        .try_for_each(|item| first_partition.try_add_work(item))?;
    let mut second_partition = BatchCounts::default();
    work.iter()
        .skip(2)
        .try_for_each(|item| second_partition.try_add_work(item))?;
    let mut merged = first_partition;
    merged.try_merge(&second_partition)?;

    assert_eq!(merged, sequential);
    assert_eq!(merged.pages(), 2);
    assert_eq!(merged.items(), 4);
    assert_eq!(merged.rows[5], 2);
    assert_eq!(
        merged.payload_bytes(),
        work.iter()
            .map(WorkCommit::payload_bytes)
            .sum::<Result<usize, _>>()?
    );
    Ok(())
}

#[test]
fn expected_child_scope_evidence_is_accounted_and_must_match_the_page() -> TestResult {
    let mut item = page(1)?;
    let child = child_scope("DescribeExpectedChild")?;
    item.page.children = vec![WorkSpec::new(
        item.page.lease.sweep().clone(),
        child.clone(),
        None,
        Vec::new(),
    )?];
    let mut counts = BatchCounts::default();
    counts.try_add_page_with_expected_children(&item, std::slice::from_ref(&child))?;
    assert_eq!(counts.pages(), 1);
    assert_eq!(counts.rows[5], 1);
    assert_eq!(
        counts.payload_bytes(),
        item.payload_bytes_with_expected_children(std::slice::from_ref(&child))?
    );
    let admitted = counts;
    let missing = child_scope("DescribeMissingChild")?;
    assert!(matches!(
        counts.try_add_page_with_expected_children(&item, std::slice::from_ref(&missing)),
        Err(StoreError::Invalid(
            "expected child scopes differ from admitted child scopes"
        ))
    ));
    assert_eq!(counts, admitted);
    assert!(matches!(
        counts.try_add_page_with_expected_children(&item, &[child.clone(), child]),
        Err(StoreError::Invalid(
            "expected child scopes differ from admitted child scopes"
        ))
    ));
    assert_eq!(counts, admitted);
    item.page.children.clear();
    let mut empty = BatchCounts::default();
    empty.try_add_page_with_expected_children(&item, &[])?;
    assert_eq!(empty.pages(), 1);
    assert_eq!(empty.rows[5], 0);
    Ok(())
}

#[test]
fn merging_accumulators_checks_cumulative_limits_without_changing_receiver() -> TestResult {
    let mut left = BatchCounts::default();
    left.add_counts([100_000, 0, 0, 0, 0, 0], 0, false)?;
    let mut right = BatchCounts::default();
    right.add_counts([1, 0, 0, 0, 0, 0], 0, false)?;
    let admitted = left;
    assert!(matches!(
        left.try_merge(&right),
        Err(StoreError::Invalid(
            "commit batch payload or row counts exceed bounds"
        ))
    ));
    assert_eq!(left, admitted);
    Ok(())
}

#[test]
fn partitions_preserve_order_and_reject_invalid_singletons() {
    let input = (0..=MAX_COMMIT_BATCH_PAGES)
        .map(finish)
        .collect::<Result<Vec<_>, _>>();
    assert!(input.is_ok_and(|mut items| {
        let valid = BatchCounts::partition_work(&items).is_ok_and(|parts| {
            parts
                .iter()
                .map(|part| part.len())
                .eq([MAX_COMMIT_BATCH_PAGES, 1])
                && parts
                    .into_iter()
                    .flatten()
                    .zip(&items)
                    .all(|(a, b)| std::ptr::eq(a, b))
        });
        let Some(WorkCommit::Finish(last)) = items.last_mut() else {
            return false;
        };
        last.observed_at_ms = -1;
        valid && BatchCounts::partition_work(&items).is_err()
    }));
}
