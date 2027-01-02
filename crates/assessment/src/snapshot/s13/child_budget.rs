use inventory_core::inventory::page_charge::{
    ChargeChild, ChildCharge, MAX_PAGE_PAYLOAD_BYTES, PageCharge, PageChargeError,
    matches_encoded_scope,
};
use inventory_core::inventory::{ReferenceTarget, ResourceKey, ScopeKey};

use super::super::s14::{
    AdmissionError, ChargedPage, PageAdmission, PageBytes, StageBufferError, StageError,
    StageWriter,
};
use super::{
    Committed, MAX_INCOMING_CHILD_BYTES, Page, QualifiedPageParts, QueueState, Seed, SweepError,
    add_bytes, slice_bytes, transition,
};

const MAX_PAGE_CHILDREN: usize = 10_000;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum PageCommitError {
    #[error(transparent)]
    Admission(#[from] PageChargeError),
    #[error(transparent)]
    Capacity(#[from] AdmissionError),
    #[error("queue and admitted page do not share a bound catalog")]
    CatalogMismatch,
    #[error("queue page or children do not match the charged page")]
    Projection,
    #[error("staged page does not match its queue admission or charged payload")]
    StagedPageMismatch,
    #[error("metadata-only pages must not be staged")]
    StagedMetadataPage,
    #[error(transparent)]
    Queue(#[from] SweepError),
}

pub struct PageStaging<'a> {
    admission: PageAdmission,
    expected: PageBytes,
    page: &'a inventory_engine::inventory::PageCommit,
}

pub struct StagedPage<'a> {
    page: &'a inventory_engine::inventory::PageCommit,
    staged: ChargedPage,
}

impl<'page> PageStaging<'page> {
    pub async fn stage(self) -> Result<StagedPage<'page>, StageError<StageBufferError>> {
        let page = self.page;
        let staged = self.admission.stage_typed(self.expected, |writer| {
            write_canonical_payload(page, writer)
        })?;
        Ok(StagedPage { page, staged })
    }
}

impl StagedPage<'_> {
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        self.staged.as_bytes()
    }
}

impl QueueState<'_> {
    pub fn bind_page_admission(&mut self, pool: PageAdmission) -> Result<(), PageAdmission> {
        if self.page_pool.is_some() {
            return Err(pool);
        }
        self.page_pool = Some(pool);
        Ok(())
    }

    pub fn page_admission(&mut self) -> &PageAdmission {
        self.page_pool.get_or_insert_with(PageAdmission::default)
    }
}

pub fn commit(
    queue: &mut QueueState<'_>,
    scope: &[u8],
    page: Page<'_>,
) -> Result<Committed, SweepError> {
    commit_with_children(queue, scope, page, Vec::new())
}

pub fn commit_with_children(
    queue: &mut QueueState<'_>,
    scope: &[u8],
    page: Page<'_>,
    children: Vec<Seed>,
) -> Result<Committed, SweepError> {
    commit_with_queue_input_limit(queue, scope, page, children, MAX_INCOMING_CHILD_BYTES)
}

pub fn commit_with_children_qualified(
    queue: &mut QueueState<'_>,
    page: super::QualifiedPage,
    children: Vec<Seed>,
) -> Result<Committed, SweepError> {
    let QualifiedPageParts {
        lease,
        observed_at_ms,
        next_token,
        continuation_digest,
        done,
        keep_ms,
    } = page.into_parts();
    let source = lease.source();
    let scope = lease.scope();
    let next_page = Page {
        lease: lease.lease(),
        observed_at_ms,
        next_token,
        continuation_digest,
        done,
        keep_ms,
    };
    validate_queue_input(&next_page, &children, MAX_INCOMING_CHILD_BYTES)?;
    transition::commit_admitted_page_from(
        queue,
        &(Some(source), scope),
        next_page,
        children,
        |_| Ok(()),
    )
}

pub fn commit_charged_page(
    queue: &mut QueueState<'_>,
    scope: &[u8],
    page: Page<'_>,
    children: Vec<Seed>,
    admitted: inventory_engine::inventory::AdmittedPage<'_>,
) -> Result<Committed, PageCommitError> {
    if queue.catalog_digest() != Some(admitted.catalog_digest()) {
        return Err(PageCommitError::CatalogMismatch);
    }
    let charge = admitted.page().page_charge();
    commit_charged_page_with_limit(
        queue,
        scope,
        page,
        children,
        &charge,
        MAX_PAGE_PAYLOAD_BYTES,
    )
}

pub fn prepare_page_staging<'page>(
    queue: &mut QueueState<'_>,
    admitted: &inventory_engine::inventory::AdmittedPage<'page>,
) -> Result<PageStaging<'page>, PageCommitError> {
    if queue.catalog_digest() != Some(admitted.catalog_digest()) {
        return Err(PageCommitError::CatalogMismatch);
    }
    let charge = admitted.page().page_charge();
    if is_metadata_only(&charge) {
        return Err(PageCommitError::StagedMetadataPage);
    }
    let bytes = charge.payload_bytes_with_limit(MAX_PAGE_PAYLOAD_BYTES)?;
    let admission = queue.page_admission().clone();
    let expected = admission.checked_page_bytes(bytes)?;
    Ok(PageStaging {
        admission,
        expected,
        page: admitted.page(),
    })
}

pub fn commit_staged_charged_page(
    queue: &mut QueueState<'_>,
    scope: &[u8],
    page: Page<'_>,
    children: Vec<Seed>,
    admitted: inventory_engine::inventory::AdmittedPage<'_>,
    staged: StagedPage<'_>,
) -> Result<Committed, PageCommitError> {
    if queue.catalog_digest() != Some(admitted.catalog_digest()) {
        return Err(PageCommitError::CatalogMismatch);
    }
    let charge = admitted.page().page_charge();
    if is_metadata_only(&charge) {
        return Err(PageCommitError::StagedMetadataPage);
    }
    if !std::ptr::eq(staged.page, admitted.page()) {
        return Err(PageCommitError::StagedPageMismatch);
    }
    let bytes = charge.payload_bytes_with_limit(MAX_PAGE_PAYLOAD_BYTES)?;
    if !staged
        .staged
        .matches_admission(queue.page_admission(), bytes)
    {
        return Err(PageCommitError::StagedPageMismatch);
    }
    if !matches_queue_page(&page, &charge)
        || children.len() != charge.children.len()
        || !children
            .iter()
            .zip(charge.children)
            .all(|(seed, child)| matches_queue_child(seed, &child.work_charge()))
    {
        return Err(PageCommitError::Projection);
    }
    transition::commit_admitted_page(queue, scope, page, children, |_| Ok(staged.staged))
}

fn commit_charged_page_with_limit<C: ChargeChild>(
    queue: &mut QueueState<'_>,
    scope: &[u8],
    page: Page<'_>,
    children: Vec<Seed>,
    charge: &PageCharge<'_, C>,
    limit: usize,
) -> Result<Committed, PageCommitError> {
    if !matches_queue_page(&page, charge)
        || children.len() != charge.children.len()
        || !children
            .iter()
            .zip(charge.children)
            .all(|(seed, child)| matches_queue_child(seed, &child.work_charge()))
    {
        return Err(PageCommitError::Projection);
    }
    transition::commit_admitted_page(queue, scope, page, children, |item_queue| {
        let bytes = charge.payload_bytes_with_limit(limit)?;
        item_queue
            .page_pool
            .as_ref()
            .map(|pool| pool.try_reserve(bytes))
            .transpose()
            .map_err(PageCommitError::from)
    })
}

fn write_canonical_payload(
    page: &inventory_engine::inventory::PageCommit,
    writer: &mut StageWriter<'_>,
) -> Result<(), StageBufferError> {
    write_bytes(writer, page.lease.sweep().as_str().as_bytes())?;
    write_scope(writer, page.lease.scope())?;
    write_bytes(writer, page.lease.bindings())?;
    write_bytes(writer, page.lease.context())?;
    if let Some(cursor) = page.lease.token() {
        write_bytes(writer, cursor)?;
    }
    if let Some(cursor) = page.next_token.as_deref() {
        write_bytes(writer, cursor)?;
    }
    for observation in &page.observations {
        write_resource(writer, observation.key())?;
        write_bytes(writer, observation.record().as_bytes())?;
        if let Some(name) = observation.name() {
            write_bytes(writer, name.as_bytes())?;
        }
        for path in observation.hash_exclusions().paths() {
            write_path(writer, path)?;
        }
        for exclusion in observation.hash_exclusions().map_keys() {
            write_path(writer, exclusion.path())?;
            write_bytes(writer, exclusion.key().as_bytes())?;
        }
    }
    for edge in &page.edges {
        write_resource(writer, &edge.from)?;
        write_resource(writer, &edge.to)?;
        write_bytes(writer, edge.relation.as_str().as_bytes())?;
    }
    for reference in &page.unresolved {
        write_resource(writer, &reference.from)?;
        write_bytes(writer, reference.relation.as_str().as_bytes())?;
        write_target(writer, &reference.target)?;
    }
    for tags in &page.tags {
        write_resource(writer, tags.resource())?;
        for tag in tags.tags() {
            write_bytes(writer, tag.key().as_bytes())?;
            write_bytes(writer, tag.value().as_bytes())?;
        }
    }
    for child in &page.children {
        let inner_child = child.work_charge();
        write_bytes(writer, inner_child.sweep.as_bytes())?;
        write_scope(writer, inner_child.scope)?;
        write_bytes(writer, inner_child.bindings)?;
        write_bytes(writer, inner_child.context)?;
        if let Some(cursor) = inner_child.token {
            write_bytes(writer, cursor)?;
        }
        if let Some(member) = inner_child.scope_member {
            write_bytes(writer, member.as_str().as_bytes())?;
        }
    }
    Ok(())
}

fn write_scope(writer: &mut StageWriter<'_>, scope: &ScopeKey) -> Result<(), StageBufferError> {
    write_bytes(writer, scope.account().as_str().as_bytes())?;
    write_bytes(writer, scope.region().as_str().as_bytes())?;
    write_bytes(writer, scope.service().as_str().as_bytes())?;
    write_bytes(writer, scope.operation().as_str().as_bytes())?;
    if let Some(parent) = scope.parent() {
        write_resource(writer, parent)?;
    }
    if let Some(branch) = scope.branch() {
        write_bytes(writer, branch.as_bytes())?;
    }
    if let Some(context) = scope.context() {
        write_bytes(writer, context.as_bytes())?;
    }
    Ok(())
}

fn write_resource(
    writer: &mut StageWriter<'_>,
    resource: &ResourceKey,
) -> Result<(), StageBufferError> {
    write_bytes(writer, resource.account.as_str().as_bytes())?;
    write_bytes(writer, resource.region.as_str().as_bytes())?;
    write_bytes(writer, resource.kind.as_str().as_bytes())?;
    write_bytes(writer, resource.id.as_str().as_bytes())
}

fn write_target(
    writer: &mut StageWriter<'_>,
    target: &ReferenceTarget,
) -> Result<(), StageBufferError> {
    write_bytes(writer, target.account().as_str().as_bytes())?;
    write_bytes(writer, target.region().as_str().as_bytes())?;
    write_bytes(writer, target.kind().as_str().as_bytes())?;
    write_bytes(writer, target.value().as_str().as_bytes())?;
    write_path(writer, target.path())?;
    for kind in target.candidate_kinds() {
        write_bytes(writer, kind.as_str().as_bytes())?;
    }
    for component in target.components() {
        write_path(writer, &component.path)?;
        write_bytes(writer, component.value.as_str().as_bytes())?;
    }
    Ok(())
}

fn write_path(
    writer: &mut StageWriter<'_>,
    path: &[inventory_core::record::FieldId],
) -> Result<(), StageBufferError> {
    for field in path {
        write_bytes(writer, &field.value().to_be_bytes())?;
    }
    Ok(())
}

fn write_bytes(writer: &mut StageWriter<'_>, bytes: &[u8]) -> Result<(), StageBufferError> {
    writer.write(bytes)
}

fn is_metadata_only<C: ChargeChild>(charge: &PageCharge<'_, C>) -> bool {
    charge.observations.is_empty()
        && charge.edges.is_empty()
        && charge.unresolved.is_empty()
        && charge.tags.is_empty()
        && charge.children.is_empty()
}

fn matches_queue_page<C: ChargeChild>(page: &Page<'_>, charge: &PageCharge<'_, C>) -> bool {
    let lease = &page.lease;
    page.done == charge.done
        && page.observed_at_ms == charge.observed_at_ms
        && page.next_token.as_deref() == charge.next_token
        && page.continuation_digest == charge.continuation_digest
        && lease.sweep == charge.lease.sweep.as_bytes()
        && lease.bindings == charge.lease.bindings
        && lease.context == charge.lease.context
        && lease.generation == charge.lease.generation
        && lease.token == charge.lease.token
        && matches_encoded_scope(charge.lease.scope, lease.scope)
}

fn matches_queue_child(seed: &Seed, child: &ChildCharge<'_>) -> bool {
    seed.identity.bindings() == child.bindings
        && seed.identity.context() == child.context
        && seed.identity.is_unavailable() == child.region_unavailable
        && seed.token.as_deref() == child.token
        && matches_encoded_scope(child.scope, seed.identity.scope())
}

pub(super) fn commit_with_queue_input_limit(
    queue: &mut QueueState<'_>,
    scope: &[u8],
    page: Page<'_>,
    children: Vec<Seed>,
    limit: usize,
) -> Result<Committed, SweepError> {
    validate_queue_input(&page, &children, limit)?;
    transition::commit_admitted_page(queue, scope, page, children, |_| Ok(()))
}

fn validate_queue_input(
    page: &Page<'_>,
    children: &[Seed],
    limit: usize,
) -> Result<(), SweepError> {
    if page.observed_at_ms < 0 {
        return Err(SweepError::Clock);
    }
    if children.len() > MAX_PAGE_CHILDREN {
        return Err(SweepError::ChildLimit);
    }
    if !super::decision::continuation_shape(
        page.done,
        page.next_token.is_some(),
        page.continuation_digest.is_some(),
    ) {
        return Err(SweepError::Shape);
    }
    if page.next_token.as_ref().is_some_and(|token| {
        !super::decision::token_within_bound(token.len(), super::MAX_TOKEN_BYTES)
    }) {
        return Err(SweepError::TokenBytes);
    }
    let lease = &page.lease;
    let child_sweeps = lease
        .sweep
        .len()
        .checked_mul(children.len())
        .ok_or(SweepError::ByteLimit)?;
    let envelope = [
        lease.sweep.len(),
        lease.scope.len(),
        lease.bindings.len(),
        lease.context.len(),
        slice_bytes(lease.token),
        slice_bytes(page.next_token.as_deref()),
        child_sweeps,
    ]
    .into_iter()
    .try_fold(0, |bytes, len| add_bytes(bytes, len, limit))?;
    children.iter().try_fold(envelope, |bytes, child| {
        child.charge_incoming_bytes(bytes, limit)
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use inventory_core::inventory::page_charge::LeaseCharge;
    use inventory_core::inventory::{
        AccountId, DiscoveryContext, InventoryError, Kind, Observation, OperationId, Region,
        ResourceId, ResourceKey, ScopeKey, ServiceId,
    };
    use inventory_core::record::{ContentHash, Exclusions, Record, Value};

    use super::{
        ChargeChild, ChildCharge, PageCharge, PageChargeError, PageCommitError, commit,
        commit_charged_page_with_limit, commit_with_queue_input_limit,
    };
    use crate::snapshot::s13::{
        Committed, LeaseIdentity, Outcome, Page, QueueLimits, QueueState, ScopeIdentity, Seed,
        SweepError, claim,
    };

    const DIGEST: [u8; 32] = [1; 32];

    fn claimed_queue() -> Result<(QueueState<'static>, i64), SweepError> {
        let mut queue = QueueState::new_with_byte_limit(b"sweep", QueueLimits::new(2, 1, 128))?;
        queue.seed_with_token(
            ScopeIdentity::new(b"root".to_vec(), b"bb".to_vec(), b"ctx".to_vec())?,
            Some(b"old".to_vec()),
        )?;
        let lease = claim(&mut queue, b"root", 0, 10)?.ok_or(SweepError::Stale)?;
        Ok((queue, lease.generation))
    }

    fn continuing(generation: i64, token: &'static [u8], next: &[u8]) -> Page<'static> {
        Page {
            lease: LeaseIdentity {
                sweep: b"sweep",
                scope: b"root",
                bindings: b"bb",
                context: b"ctx",
                generation,
                token: Some(token),
            },
            observed_at_ms: 1,
            next_token: Some(next.to_vec()),
            continuation_digest: Some(DIGEST),
            done: false,
            keep_ms: None,
        }
    }

    fn duplicate_children() -> Result<Vec<Seed>, SweepError> {
        [b'a', b'b']
            .into_iter()
            .map(|token| {
                Ok(Seed {
                    identity: ScopeIdentity::new(b"c".to_vec(), b"bb".to_vec(), b"ctx".to_vec())?,
                    token: Some(vec![token]),
                })
            })
            .collect()
    }

    #[test]
    fn negative_time_precedes_malformed_continuation_and_missing_scope() -> Result<(), SweepError> {
        let (mut queue, generation) = claimed_queue()?;
        commit(&mut queue, b"root", continuing(generation, b"old", b"next"))?;
        let before = queue.checkpoint_digest();
        let malformed = |observed_at_ms| Page {
            observed_at_ms,
            next_token: None,
            continuation_digest: None,
            ..continuing(generation, b"old", b"")
        };
        assert_eq!(
            commit(&mut queue, b"missing", malformed(-1)),
            Err(SweepError::Clock)
        );
        assert_eq!(
            commit(&mut queue, b"missing", malformed(1)),
            Err(SweepError::Shape)
        );
        assert_eq!(queue.checkpoint_digest(), before);
        assert_eq!(queue.history_len(), 1);
        Ok(())
    }

    const ROOT: &[u8] =
        b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x07example\0\0\0\x08ListRoot\0";
    const CHILD: &[u8] =
        b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x07example\0\0\0\x09ListChild\0";
    const CHARGED_LIMIT: usize = 133;

    struct MemberChild<'a> {
        scope: &'a ScopeKey,
        member: &'a ResourceId,
        context: &'a [u8],
    }

    impl ChargeChild for MemberChild<'_> {
        fn work_charge(&self) -> ChildCharge<'_> {
            ChildCharge {
                sweep: "sweep",
                scope: self.scope,
                bindings: b"bb",
                context: self.context,
                token: None,
                scope_member: Some(self.member),
                region_unavailable: false,
            }
        }
    }

    fn charged_fixture(
        account: &str,
    ) -> Result<(ScopeKey, ScopeKey, [Observation; 1]), InventoryError> {
        let parsed_account = AccountId::parse(account)?;
        let region = Region::Global;
        let scope = |operation| {
            ScopeKey::new(
                parsed_account.clone(),
                region.clone(),
                ServiceId::parse("example")?,
                OperationId::parse(operation)?,
                None,
            )
        };
        let root = scope("ListRoot")?;
        let child = scope("ListChild")?;
        let key = ResourceKey {
            account: parsed_account,
            region,
            kind: Kind::parse("AWS::Example::Thing")?,
            id: ResourceId::parse("r")?,
        };
        let record = Record::encode(&Value::Map(BTreeMap::new()))?;
        let observation = Observation::new(key, record, &Exclusions::none(), None)?;
        Ok((root, child, [observation]))
    }

    fn charged_queue() -> Result<(QueueState<'static>, i64), SweepError> {
        let mut queue = QueueState::new_with_byte_limit(b"sweep", QueueLimits::new(2, 1, 256))?;
        queue.seed_with_token(
            ScopeIdentity::new(ROOT.to_vec(), b"bb".to_vec(), Vec::new())?,
            Some(b"old".to_vec()),
        )?;
        let generation = claim(&mut queue, ROOT, 0, 10)?
            .ok_or(SweepError::Stale)?
            .generation;
        Ok((queue, generation))
    }

    fn charged_page(generation: i64, next: &[u8]) -> Page<'static> {
        let mut page = continuing(generation, b"old", next);
        page.lease.scope = ROOT;
        page.lease.context = b"";
        page
    }

    fn charged_seed(scope: &[u8], context: &[u8]) -> Result<Seed, SweepError> {
        Ok(Seed {
            identity: ScopeIdentity::new(scope.to_vec(), b"bb".to_vec(), context.to_vec())?,
            token: None,
        })
    }

    fn typed_charge<'a>(
        scope: &'a ScopeKey,
        generation: i64,
        observations: &'a [Observation],
        children: &'a [MemberChild<'a>],
    ) -> PageCharge<'a, MemberChild<'a>> {
        PageCharge {
            lease: LeaseCharge {
                sweep: "sweep",
                scope,
                bindings: b"bb",
                context: b"",
                generation,
                token: Some(b"old"),
            },
            observations,
            edges: &[],
            unresolved: &[],
            tags: &[],
            children,
            next_token: Some(b"next"),
            continuation_digest: Some(DIGEST),
            done: false,
            observed_at_ms: 1,
        }
    }

    fn charged_attempt(
        queue: &mut QueueState<'_>,
        generation: i64,
        charge: &PageCharge<'_, MemberChild<'_>>,
        projected_next: &[u8],
    ) -> Result<Committed, PageCommitError> {
        commit_charged_page_with_limit(
            queue,
            ROOT,
            charged_page(generation, projected_next),
            vec![charged_seed(CHILD, b"")?],
            charge,
            CHARGED_LIMIT,
        )
    }

    #[test]
    fn typed_page_counts_evidence_and_membership_without_charging_scope_encoding()
    -> Result<(), Box<dyn std::error::Error>> {
        let (root, child, observations) = charged_fixture("123456789012")?;
        let (mut queue, generation) = charged_queue()?;
        let before = queue.checkpoint_digest();
        let member = ResourceId::parse("member")?;
        let wide_member = ResourceId::parse("member!")?;
        let exact_children = [MemberChild {
            scope: &child,
            member: &member,
            context: b"",
        }];
        let over_children = [MemberChild {
            scope: &child,
            member: &wide_member,
            context: b"",
        }];
        let charge = |children| typed_charge(&root, generation, &observations, children);
        assert!(matches!(
            charged_attempt(&mut queue, generation, &charge(&over_children), b"next"),
            Err(PageCommitError::Admission(PageChargeError::PayloadLimit))
        ));
        assert_eq!(queue.checkpoint_digest(), before);
        assert!(matches!(
            charged_attempt(&mut queue, generation, &charge(&exact_children), b"other"),
            Err(PageCommitError::Projection)
        ));
        assert_eq!(queue.checkpoint_digest(), before);
        assert!(queue.scope(CHILD).is_none());
        assert_eq!(
            charged_attempt(&mut queue, generation, &charge(&exact_children), b"next")?,
            Committed {
                repeated: false,
                held_until_ms: None,
            }
        );
        assert_eq!(
            queue.scope(ROOT).ok_or(SweepError::Stale)?.token(),
            Some(b"next".as_slice())
        );
        assert_eq!(queue.history_len(), 1);
        assert!(queue.scope(CHILD).is_some());
        Ok(())
    }

    #[test]
    fn charged_page_checks_stale_fence_before_payload_and_allows_public_retry()
    -> Result<(), Box<dyn std::error::Error>> {
        let (root, child, observations) = charged_fixture("123456789012")?;
        let mut queue = QueueState::new_with_byte_limit(b"sweep", QueueLimits::new(2, 2, 256))?;
        queue.seed_with_token(
            ScopeIdentity::new(ROOT.to_vec(), b"bb".to_vec(), Vec::new())?,
            Some(b"old".to_vec()),
        )?;
        let generation = claim(&mut queue, ROOT, 0, 10)?
            .ok_or(SweepError::Stale)?
            .generation;
        let member = ResourceId::parse("member")?;
        let charge_children = [MemberChild {
            scope: &child,
            member: &member,
            context: b"",
        }];
        let charge = typed_charge(&root, generation, &observations, &charge_children);
        let exact_limit = charge.payload_bytes()?;
        assert!(exact_limit > 1);

        let initial_digest = queue.checkpoint_digest();
        let initial_bytes = queue.logical_bytes();
        assert_eq!(queue.history_len(), 0);
        let initial_root = queue.scope(ROOT).ok_or(SweepError::Stale)?;
        assert_eq!(initial_root.bindings(), b"bb");
        assert_eq!(initial_root.context(), b"");
        assert_eq!(initial_root.token(), Some(b"old".as_slice()));
        assert_eq!(initial_root.generation(), generation);
        assert!(!initial_root.prefix_complete());
        assert!(!initial_root.is_unavailable());
        assert_eq!(initial_root.claimed_at_ms(), Some(0));
        assert_eq!(initial_root.until_ms(), Some(10));
        assert!(initial_root.history().is_empty());
        assert_eq!(initial_root.outcome(), None);
        assert!(queue.scope(CHILD).is_none());

        assert_eq!(
            commit_charged_page_with_limit(
                &mut queue,
                ROOT,
                charged_page(generation, b"next"),
                vec![charged_seed(CHILD, b"")?],
                &charge,
                exact_limit,
            )?,
            Committed {
                repeated: false,
                held_until_ms: None,
            }
        );
        let accepted_digest = queue.checkpoint_digest();
        let accepted_bytes = queue.logical_bytes();
        assert_eq!(queue.history_len(), 1);
        let accepted_root = queue.scope(ROOT).ok_or(SweepError::Stale)?;
        assert_eq!(accepted_root.bindings(), b"bb");
        assert_eq!(accepted_root.context(), b"");
        assert_eq!(accepted_root.token(), Some(b"next".as_slice()));
        assert_eq!(accepted_root.generation(), generation);
        assert!(!accepted_root.prefix_complete());
        assert!(!accepted_root.is_unavailable());
        assert_eq!(accepted_root.claimed_at_ms(), None);
        assert_eq!(accepted_root.until_ms(), None);
        assert_eq!(accepted_root.history(), &[DIGEST]);
        assert_eq!(accepted_root.outcome(), None);
        let accepted_child = queue.scope(CHILD).ok_or(SweepError::Stale)?;
        assert_eq!(accepted_child.token(), None);
        assert_eq!(accepted_child.generation(), 0);
        assert_eq!(accepted_child.bindings(), b"bb");
        assert_eq!(accepted_child.context(), b"");
        assert!(accepted_child.history().is_empty());
        assert_eq!(accepted_child.outcome(), None);
        assert!(accepted_child.prefix_complete());
        assert!(!accepted_child.is_unavailable());
        assert_eq!(
            accepted_bytes,
            initial_bytes + 1 + DIGEST.len() + CHILD.len() + b"bb".len()
        );

        assert_eq!(
            charge.payload_bytes_with_limit(1),
            Err(PageChargeError::PayloadLimit)
        );
        assert_eq!(
            commit_charged_page_with_limit(
                &mut queue,
                ROOT,
                charged_page(generation, b"next"),
                vec![charged_seed(CHILD, b"")?],
                &charge,
                1,
            ),
            Err(PageCommitError::Queue(SweepError::Stale))
        );
        assert_eq!(queue.checkpoint_digest(), accepted_digest);
        assert_eq!(queue.logical_bytes(), accepted_bytes);
        assert_eq!(queue.history_len(), 1);
        let unchanged_root = queue.scope(ROOT).ok_or(SweepError::Stale)?;
        assert_eq!(unchanged_root.bindings(), b"bb");
        assert_eq!(unchanged_root.context(), b"");
        assert_eq!(unchanged_root.token(), Some(b"next".as_slice()));
        assert_eq!(unchanged_root.generation(), generation);
        assert!(!unchanged_root.prefix_complete());
        assert!(!unchanged_root.is_unavailable());
        assert_eq!(unchanged_root.claimed_at_ms(), None);
        assert_eq!(unchanged_root.until_ms(), None);
        assert_eq!(unchanged_root.history(), &[DIGEST]);
        assert_eq!(unchanged_root.outcome(), None);
        let unchanged_child = queue.scope(CHILD).ok_or(SweepError::Stale)?;
        assert_eq!(unchanged_child.token(), None);
        assert_eq!(unchanged_child.generation(), 0);
        assert_eq!(unchanged_child.bindings(), b"bb");
        assert_eq!(unchanged_child.context(), b"");
        assert!(unchanged_child.history().is_empty());
        assert_eq!(unchanged_child.outcome(), None);
        assert!(unchanged_child.prefix_complete());
        assert!(!unchanged_child.is_unavailable());

        let retry_lease = claim(&mut queue, ROOT, 2, 10)?.ok_or(SweepError::Stale)?;
        assert_eq!(retry_lease.generation, generation + 1);
        assert_eq!(retry_lease.until_ms, 12);
        assert_eq!(
            commit(
                &mut queue,
                ROOT,
                Page {
                    lease: LeaseIdentity {
                        sweep: b"sweep",
                        scope: ROOT,
                        bindings: b"bb",
                        context: b"",
                        generation: retry_lease.generation,
                        token: Some(b"next"),
                    },
                    observed_at_ms: 3,
                    next_token: Some(b"retry".to_vec()),
                    continuation_digest: Some([2; 32]),
                    done: false,
                    keep_ms: None,
                },
            )?,
            Committed {
                repeated: false,
                held_until_ms: None,
            }
        );
        let retried_root = queue.scope(ROOT).ok_or(SweepError::Stale)?;
        assert_eq!(retried_root.bindings(), b"bb");
        assert_eq!(retried_root.context(), b"");
        assert_eq!(retried_root.token(), Some(b"retry".as_slice()));
        assert_eq!(retried_root.generation(), retry_lease.generation);
        assert!(!retried_root.prefix_complete());
        assert!(!retried_root.is_unavailable());
        assert_eq!(retried_root.claimed_at_ms(), None);
        assert_eq!(retried_root.until_ms(), None);
        assert_eq!(retried_root.history(), &[DIGEST, [2; 32]]);
        assert_eq!(retried_root.outcome(), None);
        let retried_child = queue.scope(CHILD).ok_or(SweepError::Stale)?;
        assert_eq!(retried_child.token(), None);
        assert_eq!(retried_child.generation(), 0);
        assert_eq!(retried_child.bindings(), b"bb");
        assert_eq!(retried_child.context(), b"");
        assert!(retried_child.history().is_empty());
        assert_eq!(retried_child.outcome(), None);
        assert!(retried_child.prefix_complete());
        assert!(!retried_child.is_unavailable());
        assert_eq!(queue.history_len(), 2);
        assert_eq!(queue.logical_bytes(), accepted_bytes + 1 + 32);
        assert_ne!(queue.checkpoint_digest(), accepted_digest);
        assert_ne!(queue.checkpoint_digest(), initial_digest);
        Ok(())
    }

    #[test]
    fn charged_admission_rejects_foreign_evidence_and_children()
    -> Result<(), Box<dyn std::error::Error>> {
        let (root, child, observations) = charged_fixture("123456789012")?;
        let (_, foreign_child, foreign_observations) = charged_fixture("210987654321")?;
        let member = ResourceId::parse("member")?;
        for (evidence, scope, expected) in [
            (&foreign_observations, &child, PageChargeError::Identity),
            (
                &observations,
                &foreign_child,
                PageChargeError::ChildIdentity,
            ),
        ] {
            let children = [MemberChild {
                scope,
                member: &member,
                context: b"",
            }];
            let charge = typed_charge(&root, 1, evidence, &children);
            assert_eq!(charge.validate_identity_and_children(), Err(expected));
        }
        Ok(())
    }

    fn contextual_child_scope(digest: ContentHash) -> Vec<u8> {
        let mut encoded = CHILD.to_vec();
        encoded.extend_from_slice(b"\x01\0\0\0\0\x01");
        encoded.extend_from_slice(digest.as_bytes());
        encoded
    }

    #[test]
    fn charged_admission_requires_the_child_context_to_match_its_scope()
    -> Result<(), Box<dyn std::error::Error>> {
        let (root, child, observations) = charged_fixture("123456789012")?;
        let (mut queue, generation) = charged_queue()?;
        let before = queue.checkpoint_digest();
        let member = ResourceId::parse("member")?;
        let (context, digest) = DiscoveryContext::empty().encode_with_discriminator()?;
        let attempt =
            |next_queue: &mut QueueState<'_>, next_context: &[u8], expected: ContentHash| {
                let scope = child.clone().with_context(expected);
                let encoded = contextual_child_scope(expected);
                let children = [MemberChild {
                    scope: &scope,
                    member: &member,
                    context: next_context,
                }];
                let charge = typed_charge(&root, generation, &observations, &children);
                charge.validate_identity_and_children()?;
                commit_charged_page_with_limit(
                    next_queue,
                    ROOT,
                    charged_page(generation, b"next"),
                    vec![charged_seed(&encoded, next_context)?],
                    &charge,
                    super::MAX_PAGE_PAYLOAD_BYTES,
                )
            };
        let wrong_digest = ContentHash::from_bytes([0; 32]);
        assert_ne!(digest, wrong_digest);
        for (bytes, expected) in [
            (b"bad".as_slice(), digest),
            (b"".as_slice(), digest),
            (context.as_slice(), wrong_digest),
        ] {
            assert!(matches!(
                attempt(&mut queue, bytes, expected),
                Err(PageCommitError::Admission(PageChargeError::ChildContext))
            ));
            assert_eq!(queue.checkpoint_digest(), before);
        }
        assert_eq!(
            attempt(&mut queue, &context, digest)?,
            Committed {
                repeated: false,
                held_until_ms: None,
            }
        );
        assert_eq!(
            queue
                .scope(&contextual_child_scope(digest))
                .ok_or(SweepError::Stale)?
                .context(),
            context.as_slice()
        );
        assert_eq!(
            queue.scope(ROOT).ok_or(SweepError::Stale)?.token(),
            Some(b"next".as_slice())
        );
        Ok(())
    }

    #[test]
    fn queue_input_counts_lease_successor_and_both_child_envelopes() -> Result<(), SweepError> {
        const LIMIT: usize = 45;
        let (mut queue, generation) = claimed_queue()?;
        let before = queue.checkpoint_digest();
        assert_eq!(
            commit_with_queue_input_limit(
                &mut queue,
                b"root",
                continuing(generation, b"old", b"next!"),
                duplicate_children()?,
                LIMIT,
            ),
            Err(SweepError::ByteLimit)
        );
        assert_eq!(queue.checkpoint_digest(), before);
        assert_eq!(queue.logical_bytes(), 12);
        assert_eq!(queue.history_len(), 0);
        assert!(queue.scope(b"c").is_none());

        assert_eq!(
            commit_with_queue_input_limit(
                &mut queue,
                b"root",
                continuing(generation, b"old", b"next"),
                duplicate_children()?,
                LIMIT,
            )?,
            Committed {
                repeated: false,
                held_until_ms: None,
            }
        );
        let root = queue.scope(b"root").ok_or(SweepError::Stale)?;
        let child = queue.scope(b"c").ok_or(SweepError::Stale)?;
        assert_eq!(root.token(), Some(b"next".as_slice()));
        assert_eq!(root.history(), &[DIGEST]);
        assert_eq!(child.token(), Some(b"a".as_slice()));
        assert_eq!(queue.logical_bytes(), 52);
        Ok(())
    }

    #[test]
    fn repeated_page_charges_the_discarded_successor() -> Result<(), SweepError> {
        const LIMIT: usize = 23;
        let (mut queue, generation) = claimed_queue()?;
        commit(&mut queue, b"root", continuing(generation, b"old", b"next"))?;
        let lease = claim(&mut queue, b"root", 1, 10)?.ok_or(SweepError::Stale)?;
        let before = queue.checkpoint_digest();
        let repeat = |next| continuing(lease.generation, b"next", next);
        assert_eq!(
            commit_with_queue_input_limit(
                &mut queue,
                b"root",
                repeat(b"retry!"),
                Vec::new(),
                LIMIT
            ),
            Err(SweepError::ByteLimit)
        );
        assert_eq!(queue.checkpoint_digest(), before);
        assert_eq!(queue.history_len(), 1);
        assert_eq!(queue.logical_bytes(), 45);

        assert_eq!(
            commit_with_queue_input_limit(
                &mut queue,
                b"root",
                repeat(b"retry"),
                Vec::new(),
                LIMIT
            )?,
            Committed {
                repeated: true,
                held_until_ms: None,
            }
        );
        let root = queue.scope(b"root").ok_or(SweepError::Stale)?;
        assert_eq!(root.token(), None);
        assert_eq!(root.outcome(), Some(Outcome::Partial));
        assert_eq!(root.history(), &[DIGEST]);
        assert_eq!(queue.logical_bytes(), 41);
        Ok(())
    }
}
