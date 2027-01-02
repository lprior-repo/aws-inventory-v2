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

use inventory_assessment::snapshot::s13::{
    Committed, LeaseIdentity, Page as QueuePage, QueueLimits, QueueState, ScopeIdentity, claim,
    commit_charged_page, commit_staged_charged_page, prepare_page_staging,
};
use inventory_assessment::snapshot::s14::{
    AdmissionError, ChargedPage, MAX_ACTIVE_BYTES, MAX_ACTIVE_PAGES, PageAdmission, PageUsage,
    StageBufferError, StageError,
};
use inventory_core::catalog::runtime::{BindingSource, BindingValue};
use inventory_core::inventory::{
    AccountId, Kind, Observation, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ServiceId,
};
use inventory_core::record::{Exclusions, Key, Record, Value};
use inventory_engine::inventory::{
    CompleteCatalog, InventoryStore, MemorySweep, MemorySweepLimits, PageCommit, SchemaRegistry,
    StageLimits, SweepId, WorkLease, WorkSpec,
};
use proptest::prelude::*;
use std::convert::Infallible;
use std::future::Future;
use std::num::NonZeroUsize;
use std::sync::{Arc, Barrier};
use std::task::{Context, Poll, Wake, Waker};
use std::thread;

struct NoopWake;

impl Wake for NoopWake {
    fn wake(self: Arc<Self>) {}
}

fn poll_once<F: Future + Unpin>(future: &mut F) -> Poll<F::Output> {
    let waker = Waker::from(Arc::new(NoopWake));
    let mut context = Context::from_waker(&waker);
    std::pin::Pin::new(future).poll(&mut context)
}

fn stage_page(
    admission: &PageAdmission,
    byte_len: usize,
) -> Result<ChargedPage, StageError<StageBufferError>> {
    let expected = admission
        .checked_page_bytes(byte_len)
        .map_err(StageError::Admission)?;
    let mut future = Box::pin(admission.stage_async(expected, |mut buffer| {
        Box::pin(async move { buffer.fill(0) })
    }));
    match poll_once(&mut future) {
        Poll::Ready(result) => result,
        Poll::Pending => panic!("owned page staging unexpectedly suspended"),
    }
}

#[test]
fn two_reservations_share_capacity_and_repeated_consumption_preserves_results() {
    let admission = PageAdmission::new(2, 100).unwrap();
    let first = stage_page(&admission, 60).unwrap();
    let second = stage_page(&admission, 40).unwrap();
    assert_eq!(
        admission.usage(),
        PageUsage {
            pages: 2,
            bytes: 100
        }
    );
    assert!(matches!(
        stage_page(&admission, 0),
        Err(StageError::Admission(AdmissionError::PageCapacity {
            limit: 2
        }))
    ));
    assert_eq!(first.consume(|bytes| bytes.len()), 60);
    assert_eq!(
        admission.usage(),
        PageUsage {
            pages: 1,
            bytes: 40
        }
    );
    assert_eq!(second.consume(|bytes| bytes.len()), 40);
    assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });

    let repeated_first = stage_page(&admission, 60).unwrap();
    let repeated_second = stage_page(&admission, 40).unwrap();
    assert_eq!(repeated_first.consume(|bytes| bytes.len()), 60);
    assert_eq!(repeated_second.consume(|bytes| bytes.len()), 40);
    assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });
}

#[test]
fn oversized_request_after_success_is_rejected_before_factory_and_does_not_poison_pool() {
    let admission = PageAdmission::new(2, 100).unwrap();
    let successful = stage_page(&admission, 40).unwrap();
    assert_eq!(successful.consume(|bytes| bytes.len()), 40);
    assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });

    let wider_pool = PageAdmission::new(2, 101).unwrap();
    let oversized = wider_pool.checked_page_bytes(101).unwrap();
    let mut factory_called = false;
    let mut rejected = Box::pin(admission.stage_async(oversized, |_buffer| {
        factory_called = true;
        Box::pin(async { Ok::<_, Infallible>(()) })
    }));
    let result = poll_once(&mut rejected);
    drop(rejected);
    assert!(matches!(
        result,
        Poll::Ready(Err(StageError::Admission(AdmissionError::OversizedPage {
            requested: 101,
            limit: 100
        })))
    ));
    assert!(!factory_called);
    assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });

    let accepted = stage_page(&admission, 100).unwrap();
    assert_eq!(accepted.byte_len(), 100);
    assert_eq!(
        admission.usage(),
        PageUsage {
            pages: 1,
            bytes: 100
        }
    );
    drop(accepted);
    assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });
}

#[test]
fn charged_buffer_has_exact_checked_length_and_retains_charge_through_consumption() {
    let admission = PageAdmission::new(1, 16).unwrap();
    let expected = admission.checked_page_bytes(8).unwrap();
    let payload = [1, 2, 3, 4, 5, 6, 7, 8];
    let mut future = Box::pin(admission.stage_async(expected, |mut buffer| {
        Box::pin(async move {
            assert_eq!(buffer.expected_len(), payload.len());
            buffer.write(&payload)
        })
    }));
    let Poll::Ready(Ok(page)) = poll_once(&mut future) else {
        panic!("bounded page staging did not complete immediately");
    };
    assert_eq!(page.byte_len(), 8);
    assert_eq!(page.as_bytes(), &payload);
    assert_eq!(admission.usage(), PageUsage { pages: 1, bytes: 8 });
    let observed = page.consume(|bytes| {
        assert_eq!(admission.usage(), PageUsage { pages: 1, bytes: 8 });
        bytes.to_vec()
    });
    assert_eq!(observed, payload);
    assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });
}

#[test]
fn short_payload_is_rejected_without_publishing_zero_filled_suffix() {
    let admission = PageAdmission::new(1, 8).unwrap();
    let expected = admission.checked_page_bytes(8).unwrap();
    let mut future = Box::pin(admission.stage_async(expected, |mut buffer| {
        Box::pin(async move { buffer.write(&[9, 8]) })
    }));
    assert!(matches!(
        poll_once(&mut future),
        Poll::Ready(Err(StageError::Incomplete {
            initialized: 2,
            expected: 8
        }))
    ));
    assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });

    let complete = stage_page(&admission, 8).unwrap();
    assert_eq!(complete.as_bytes(), &[0; 8]);
    drop(complete);
}

#[test]
fn nested_incomplete_stage_cannot_substitute_its_buffer_for_the_outer_charge() {
    let admission = PageAdmission::new(2, 101).unwrap();
    let outer_expected = admission.checked_page_bytes(1).unwrap();
    let inner_admission = admission.clone();
    let mut future = Box::pin(
        admission.stage_async(outer_expected, move |mut outer_writer| {
            Box::pin(async move {
                let inner_expected = inner_admission.checked_page_bytes(100).unwrap();
                let inner = inner_admission
                    .stage_async(inner_expected, |mut inner_writer| {
                        Box::pin(async move { inner_writer.write(&[0xA5]) })
                    })
                    .await;
                assert!(matches!(
                    inner,
                    Err(StageError::Incomplete {
                        initialized: 1,
                        expected: 100
                    })
                ));
                outer_writer.write(&[0x5A])
            })
        }),
    );
    let Poll::Ready(Ok(outer)) = poll_once(&mut future) else {
        panic!("outer staging did not complete after nested incomplete stage");
    };
    assert_eq!(outer.as_bytes(), &[0x5A]);
    assert_eq!(admission.usage(), PageUsage { pages: 1, bytes: 1 });

    let full_charge = stage_page(&admission, 100).unwrap();
    assert_eq!(full_charge.as_bytes(), &[0; 100]);
    assert_eq!(
        admission.usage(),
        PageUsage {
            pages: 2,
            bytes: 101
        }
    );
    drop((outer, full_charge));
    assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });
}

#[test]
fn stage_buffer_rejects_overrun_without_advancing_initialized_length() {
    let admission = PageAdmission::new(1, 4).unwrap();
    let expected = admission.checked_page_bytes(4).unwrap();
    let mut future = Box::pin(admission.stage_async(expected, |mut buffer| {
        Box::pin(async move {
            buffer.write(&[1, 2])?;
            assert_eq!(buffer.initialized_len(), 2);
            assert!(matches!(
                buffer.write(&[3, 4, 5]),
                Err(StageBufferError::TooLong {
                    attempted: 3,
                    remaining: 2
                })
            ));
            assert_eq!(buffer.initialized_len(), 2);
            buffer.write(&[3, 4])
        })
    }));
    let Poll::Ready(Ok(page)) = poll_once(&mut future) else {
        panic!("bounded page staging did not complete after rejected overrun");
    };
    assert_eq!(page.as_bytes(), &[1, 2, 3, 4]);
}

#[test]
fn stage_future_is_send_for_worker_handoff() {
    fn assert_send<T: Send>(_: &T) {}

    let admission = PageAdmission::new(1, 8).unwrap();
    let expected = admission.checked_page_bytes(8).unwrap();
    let future = admission.stage_async(expected, |mut buffer| {
        Box::pin(async move { buffer.fill(0) })
    });
    assert_send(&future);
}

#[test]
fn accepted_pages_reach_queue_consumer_in_order_without_rejected_publication() {
    use std::sync::mpsc::{TryRecvError, sync_channel};

    let admission = PageAdmission::new(2, 16).unwrap();
    let (sender, receiver) = sync_channel::<ChargedPage>(2);
    let first = stage_payload(&admission, b"first").unwrap();
    let second = stage_payload(&admission, b"second").unwrap();
    sender.send(first).unwrap();
    sender.send(second).unwrap();

    let wider_admission = PageAdmission::new(2, 17).unwrap();
    let oversized = wider_admission.checked_page_bytes(17).unwrap();
    let mut factory_called = false;
    let mut rejected = Box::pin(admission.stage_async(oversized, |_buffer| {
        factory_called = true;
        Box::pin(async { Ok::<_, Infallible>(()) })
    }));
    assert!(matches!(
        poll_once(&mut rejected),
        Poll::Ready(Err(StageError::Admission(AdmissionError::OversizedPage {
            requested: 17,
            limit: 16
        })))
    ));
    drop(rejected);
    assert!(!factory_called);
    assert_eq!(
        admission.usage(),
        PageUsage {
            pages: 2,
            bytes: 11
        }
    );

    let next_first = receiver.try_recv().unwrap();
    assert_eq!(next_first.as_bytes(), b"first");
    drop(next_first);
    let next_second = receiver.try_recv().unwrap();
    assert_eq!(next_second.as_bytes(), b"second");
    drop(next_second);
    assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });
    assert!(matches!(receiver.try_recv(), Err(TryRecvError::Empty)));
}

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

async fn consumer_fixture() -> TestResult<(
    MemorySweep,
    SweepId,
    AccountId,
    Vec<(ScopeKey, Vec<u8>, WorkLease)>,
    QueueState<'static>,
)> {
    let catalog_bytes = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog"),
    )?;
    let catalog = CompleteCatalog::from_bytes(&catalog_bytes)?;
    let registry = SchemaRegistry::from_complete(&catalog)?;
    let catalog_digest = *registry.digest();
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let scope = ScopeKey::new(
        account.clone(),
        region.clone(),
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeVpcs")?,
        None,
    )?;
    let second_scope = ScopeKey::new(
        account.clone(),
        region,
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeInstances")?,
        None,
    )?;
    let scope_bytes = encode_consumer_scope(&scope)?;
    let second_scope_bytes = encode_consumer_scope(&second_scope)?;
    let sweep = SweepId::new("ais14-raw-page-admission".to_owned())?;
    let limits = MemorySweepLimits {
        queue_scopes: NonZeroUsize::new(2).ok_or("zero scope limit")?,
        queue_tokens: NonZeroUsize::new(4).ok_or("zero token limit")?,
        queue_bytes: NonZeroUsize::new(1_048_576).ok_or("zero queue byte limit")?,
        stage: StageLimits {
            items: NonZeroUsize::new(4).ok_or("zero stage item limit")?,
            payload_bytes: NonZeroUsize::new(1_048_576).ok_or("zero stage byte limit")?,
        },
        seed_items: NonZeroUsize::new(4).ok_or("zero seed item limit")?,
        seed_bytes: NonZeroUsize::new(1_048_576).ok_or("zero seed byte limit")?,
    };
    let store = MemorySweep::new(
        account.clone(),
        registry,
        limits,
        tokio_util::sync::CancellationToken::new(),
    );
    let work = WorkSpec::new(
        sweep.clone(),
        scope,
        None,
        catalog_request(&catalog, "ec2", "DescribeVpcs")?,
    )?;
    let second_work = WorkSpec::new(
        sweep.clone(),
        second_scope,
        None,
        catalog_request(&catalog, "ec2", "DescribeInstances")?,
    )?;
    store.create_sweep_manifest(&sweep, &account).await?;
    store.seed_works(&[work, second_work]).await?;
    let leases = store.claim_batch(&sweep, 1, 100, 2).await?;
    if leases.len() != 2 {
        return Err("missing initial work leases".into());
    }
    let mut queue = QueueState::new_for_catalog(
        b"ais14-raw-page-admission",
        QueueLimits::new(2, 4, 1_048_576),
        catalog_digest,
    )?;
    let mut next_work = Vec::new();
    for lease in leases {
        let scope_copy = lease.scope().clone();
        let inner_scope_bytes = if scope_copy.operation().as_str() == "DescribeVpcs" {
            scope_bytes.clone()
        } else {
            second_scope_bytes.clone()
        };
        queue.seed_scope(ScopeIdentity::new(
            inner_scope_bytes.clone(),
            lease.bindings().to_vec(),
            lease.context().to_vec(),
        )?)?;
        claim(&mut queue, &inner_scope_bytes, 1, 100)?.ok_or("missing pure queue claim")?;
        next_work.push((scope_copy, inner_scope_bytes, lease));
    }
    next_work.sort_unstable_by(|left, right| left.0.cmp(&right.0));
    Ok((store, sweep, account, next_work, queue))
}

fn encode_consumer_scope(scope: &ScopeKey) -> TestResult<Vec<u8>> {
    let mut bytes = Vec::new();
    for text in [
        scope.account().as_str(),
        scope.region().as_str(),
        scope.service().as_str(),
        scope.operation().as_str(),
    ] {
        bytes.extend_from_slice(&u32::try_from(text.len())?.to_be_bytes());
        bytes.extend_from_slice(text.as_bytes());
    }
    bytes.push(0);
    Ok(bytes)
}

fn catalog_request(
    catalog: &CompleteCatalog<'_>,
    service: &str,
    operation: &str,
) -> TestResult<Vec<u8>> {
    let plan = catalog
        .plans()
        .iter()
        .find(|plan| plan.service_name() == service && plan.operation_name() == operation)
        .ok_or("catalog plan absent")?;
    let mut fields = std::collections::BTreeMap::new();
    for binding in plan.bindings() {
        let BindingSource::Fixed(BindingValue::Boolean(value)) = &binding.source else {
            return Err("fixture only encodes fixed boolean catalog bindings".into());
        };
        let field = *binding.path.first().ok_or("binding path is empty")?;
        fields.insert(Key::Field(field), Value::Bool(*value));
    }
    Ok(Record::encode(&Value::Map(fields))?.into_bytes())
}

fn consumer_page(
    lease: WorkLease,
    account: &AccountId,
    with_evidence: bool,
) -> TestResult<PageCommit> {
    let observations = if with_evidence {
        let key = ResourceKey {
            account: account.clone(),
            region: Region::parse("us-east-1")?,
            kind: Kind::parse("AWS::EC2::VPC")?,
            id: ResourceId::parse("vpc-ais14")?,
        };
        let record = Record::encode(&Value::Map(std::collections::BTreeMap::new()))?;
        vec![Observation::new(key, record, &Exclusions::none(), None)?]
    } else {
        Vec::new()
    };
    Ok(PageCommit {
        lease,
        observations,
        edges: Vec::new(),
        unresolved: Vec::new(),
        tags: Vec::new(),
        next_token: None,
        continuation_digest: None,
        children: Vec::new(),
        done: true,
        observed_at_ms: 2,
    })
}

fn consumer_projection<'a>(page: &'a PageCommit, scope: &'a [u8]) -> QueuePage<'a> {
    QueuePage {
        lease: LeaseIdentity {
            sweep: page.lease.sweep().as_str().as_bytes(),
            scope,
            bindings: page.lease.bindings(),
            context: page.lease.context(),
            generation: page.lease.generation(),
            token: page.lease.token(),
        },
        observed_at_ms: page.observed_at_ms,
        next_token: page.next_token.clone(),
        continuation_digest: page.continuation_digest,
        done: page.done,
        keep_ms: None,
    }
}
fn stage_payload(
    admission: &PageAdmission,
    payload: &'static [u8],
) -> Result<ChargedPage, StageError<StageBufferError>> {
    let expected = admission
        .checked_page_bytes(payload.len())
        .map_err(StageError::Admission)?;
    let mut future = Box::pin(admission.stage_async(expected, move |mut buffer| {
        Box::pin(async move { buffer.write(payload) })
    }));
    match poll_once(&mut future) {
        Poll::Ready(result) => result,
        Poll::Pending => panic!("owned page staging unexpectedly suspended"),
    }
}

#[tokio::test]
async fn staged_typed_pages_cross_the_commit_boundary_with_shared_admission() -> TestResult {
    let (store, _, account, work, mut queue) = consumer_fixture().await?;
    let first_source = consumer_page(work[0].2.clone(), &account, true)?;
    let second_source = consumer_page(work[1].2.clone(), &account, true)?;
    let first_admitted = store.admit_page(&first_source)?;
    let second_admitted = store.admit_page(&second_source)?;
    let first_bytes = first_source.page_charge().payload_bytes()?;
    let second_bytes = second_source.page_charge().payload_bytes()?;
    let total_bytes = first_bytes
        .checked_add(second_bytes)
        .ok_or("payload size overflow")?;
    queue
        .bind_page_admission(PageAdmission::new(2, total_bytes)?)
        .map_err(|_| "admission pool was already bound")?;

    let first_staging = prepare_page_staging(&mut queue, &first_admitted)?;
    let first_bytes_again = first_source.page_charge().payload_bytes()?;
    assert_eq!(first_bytes, first_bytes_again);
    let mut first_future = Box::pin(first_staging.stage());
    let Poll::Ready(Ok(first_staged)) = poll_once(&mut first_future) else {
        panic!("first bounded raw-page staging did not complete immediately");
    };
    let second_staging = prepare_page_staging(&mut queue, &second_admitted)?;
    let mut second_future = Box::pin(second_staging.stage());
    let Poll::Ready(Ok(second_staged)) = poll_once(&mut second_future) else {
        panic!("second bounded raw-page staging did not complete immediately");
    };
    assert_eq!(
        queue.page_admission().usage(),
        PageUsage {
            pages: 2,
            bytes: total_bytes
        }
    );

    let rejected_source = consumer_page(work[0].2.clone(), &account, true)?;
    let rejected_admitted = store.admit_page(&rejected_source)?;
    let rejected_staging = prepare_page_staging(&mut queue, &rejected_admitted)?;
    let mut rejected = Box::pin(rejected_staging.stage());
    assert!(matches!(
        poll_once(&mut rejected),
        Poll::Ready(Err(StageError::Admission(AdmissionError::PageCapacity {
            limit: 2
        })))
    ));
    drop(rejected);

    assert_eq!(first_staged.as_bytes().len(), first_bytes);
    assert!(
        first_staged
            .as_bytes()
            .windows(first_source.observations[0].record().as_bytes().len())
            .any(|bytes| bytes == first_source.observations[0].record().as_bytes())
    );
    assert_eq!(
        commit_staged_charged_page(
            &mut queue,
            &work[0].1,
            consumer_projection(&first_source, &work[0].1),
            Vec::new(),
            first_admitted,
            first_staged,
        )?,
        Committed {
            repeated: false,
            held_until_ms: None
        }
    );
    assert_eq!(
        queue.page_admission().usage(),
        PageUsage {
            pages: 1,
            bytes: second_bytes
        }
    );
    assert_eq!(second_staged.as_bytes().len(), second_bytes);
    assert_eq!(
        commit_staged_charged_page(
            &mut queue,
            &work[1].1,
            consumer_projection(&second_source, &work[1].1),
            Vec::new(),
            second_admitted,
            second_staged,
        )?,
        Committed {
            repeated: false,
            held_until_ms: None
        }
    );
    assert_eq!(
        queue.page_admission().usage(),
        PageUsage { pages: 0, bytes: 0 }
    );
    for (_, scope, _) in &work {
        assert_eq!(
            queue
                .scope(scope)
                .ok_or("missing committed scope")?
                .outcome(),
            Some(inventory_assessment::snapshot::s13::Outcome::Complete)
        );
    }

    let replay = store.admit_page(&first_source)?;
    let replay_staging = prepare_page_staging(&mut queue, &replay)?;
    let mut replay_future = Box::pin(replay_staging.stage());
    let Poll::Ready(Ok(replay_staged)) = poll_once(&mut replay_future) else {
        panic!("replayed page staging did not complete immediately");
    };
    let committed_digest = queue.checkpoint_digest();
    assert!(matches!(
        commit_staged_charged_page(
            &mut queue,
            &work[0].1,
            consumer_projection(&first_source, &work[0].1),
            Vec::new(),
            replay,
            replay_staged,
        ),
        Err(inventory_assessment::snapshot::s13::PageCommitError::Queue(
            inventory_assessment::snapshot::s13::SweepError::Stale
        ))
    ));
    assert_eq!(
        queue.page_admission().usage(),
        PageUsage { pages: 0, bytes: 0 }
    );
    assert_eq!(queue.checkpoint_digest(), committed_digest);
    Ok(())
}

#[tokio::test]
async fn oversized_and_metadata_only_consumer_pages_are_distinguished() -> TestResult {
    let (store, _, account, work, mut queue) = consumer_fixture().await?;
    let root = &work[0].1;
    let evidence = consumer_page(work[0].2.clone(), &account, true)?;
    let admitted_evidence = store.admit_page(&evidence)?;
    let payload_bytes = evidence.page_charge().payload_bytes()?;
    queue
        .bind_page_admission(PageAdmission::new(1, payload_bytes - 1)?)
        .map_err(|_| "admission pool was already bound")?;
    let before = queue.checkpoint_digest();
    assert!(matches!(
        prepare_page_staging(&mut queue, &admitted_evidence),
        Err(inventory_assessment::snapshot::s13::PageCommitError::Capacity(
            AdmissionError::OversizedPage { requested, limit }
        )) if requested == payload_bytes && limit == payload_bytes - 1
    ));
    assert_eq!(
        queue.page_admission().usage(),
        PageUsage { pages: 0, bytes: 0 }
    );
    assert_eq!(queue.checkpoint_digest(), before);

    let metadata = consumer_page(work[0].2.clone(), &account, false)?;
    let admitted_metadata = store.admit_page(&metadata)?;
    assert_eq!(
        prepare_page_staging(&mut queue, &admitted_metadata).err(),
        Some(inventory_assessment::snapshot::s13::PageCommitError::StagedMetadataPage)
    );
    assert_eq!(
        commit_charged_page(
            &mut queue,
            root,
            consumer_projection(&metadata, root),
            Vec::new(),
            admitted_metadata,
        )?,
        Committed {
            repeated: false,
            held_until_ms: None
        }
    );
    assert_eq!(
        queue.page_admission().usage(),
        PageUsage { pages: 0, bytes: 0 }
    );
    Ok(())
}

#[tokio::test]
async fn successful_typed_page_then_oversized_page_preserves_checkpoint_and_lease() -> TestResult {
    let (store, _, account, work, mut queue) = consumer_fixture().await?;
    let initial_checkpoint = queue.checkpoint_digest();
    let accepted = consumer_page(work[0].2.clone(), &account, true)?;
    let accepted_admitted = store.admit_page(&accepted)?;
    let accepted_bytes = accepted.page_charge().payload_bytes()?;
    queue
        .bind_page_admission(PageAdmission::new(1, accepted_bytes)?)
        .map_err(|_| "admission pool was already bound")?;

    let accepted_staging = prepare_page_staging(&mut queue, &accepted_admitted)?;
    let mut accepted_future = Box::pin(accepted_staging.stage());
    let Poll::Ready(Ok(accepted_staged)) = poll_once(&mut accepted_future) else {
        panic!("accepted typed-page staging did not complete immediately");
    };
    assert_eq!(
        queue.page_admission().usage(),
        PageUsage {
            pages: 1,
            bytes: accepted_bytes,
        }
    );
    assert_eq!(
        commit_staged_charged_page(
            &mut queue,
            &work[0].1,
            consumer_projection(&accepted, &work[0].1),
            Vec::new(),
            accepted_admitted,
            accepted_staged,
        )?,
        Committed {
            repeated: false,
            held_until_ms: None,
        }
    );

    let accepted_checkpoint = queue.checkpoint_digest();
    assert_ne!(accepted_checkpoint, initial_checkpoint);
    assert_eq!(
        queue.page_admission().usage(),
        PageUsage { pages: 0, bytes: 0 }
    );
    assert_eq!(
        queue
            .scope(&work[0].1)
            .ok_or("missing accepted scope")?
            .outcome(),
        Some(inventory_assessment::snapshot::s13::Outcome::Complete)
    );
    assert_eq!(
        queue
            .scope(&work[1].1)
            .ok_or("missing pending scope")?
            .outcome(),
        None
    );
    let accepted_history = queue.history_len();
    let accepted_queue_bytes = queue.logical_bytes();
    let (lease_generation, lease_token, lease_claimed_at, lease_until) = {
        let state = queue.scope(&work[1].1).ok_or("missing pending scope")?;
        (
            state.generation(),
            state.token().map(<[u8]>::to_vec),
            state.claimed_at_ms(),
            state.until_ms(),
        )
    };

    let mut oversized = consumer_page(work[1].2.clone(), &account, true)?;
    let observation = oversized
        .observations
        .first_mut()
        .ok_or("missing oversized source observation")?;
    *observation = Observation::new(
        observation.key().clone(),
        Record::encode(&Value::Map(std::collections::BTreeMap::new()))?,
        &Exclusions::none(),
        Some(Arc::<str>::from("x".repeat(1024))),
    )?;
    let oversized_admitted = store.admit_page(&oversized)?;
    let oversized_bytes = oversized.page_charge().payload_bytes()?;
    assert!(oversized_bytes > accepted_bytes);
    assert!(matches!(
        prepare_page_staging(&mut queue, &oversized_admitted),
        Err(inventory_assessment::snapshot::s13::PageCommitError::Capacity(
            AdmissionError::OversizedPage { requested, limit }
        )) if requested == oversized_bytes && limit == accepted_bytes
    ));

    assert_eq!(
        queue.page_admission().usage(),
        PageUsage { pages: 0, bytes: 0 }
    );
    assert_eq!(queue.checkpoint_digest(), accepted_checkpoint);
    assert_eq!(queue.history_len(), accepted_history);
    assert_eq!(queue.logical_bytes(), accepted_queue_bytes);
    let state = queue.scope(&work[1].1).ok_or("missing pending scope")?;
    assert_eq!(state.generation(), lease_generation);
    assert_eq!(state.generation(), work[1].2.generation());
    assert_eq!(state.token(), lease_token.as_deref());
    assert_eq!(state.token(), work[1].2.token());
    assert_eq!(state.bindings(), work[1].2.bindings());
    assert_eq!(state.context(), work[1].2.context());
    assert_eq!(state.claimed_at_ms(), lease_claimed_at);
    assert_eq!(state.until_ms(), lease_until);
    assert_eq!(state.outcome(), None);
    Ok(())
}

#[tokio::test]
async fn same_length_typed_payload_from_another_page_cannot_be_committed() -> TestResult {
    let (store, _, account, work, mut queue) = consumer_fixture().await?;
    let with_flag = |flag| -> TestResult<PageCommit> {
        let mut page = consumer_page(work[0].2.clone(), &account, true)?;
        let observation = page
            .observations
            .first_mut()
            .ok_or("missing source observation")?;
        let record = Record::encode(&Value::Map(std::collections::BTreeMap::from([(
            inventory_core::record::Key::Name("enabled".into()),
            Value::Bool(flag),
        )])))?;
        *observation =
            Observation::new(observation.key().clone(), record, &Exclusions::none(), None)?;
        Ok(page)
    };
    let source = with_flag(false)?;
    let swapped_source = with_flag(true)?;
    let source_admitted = store.admit_page(&source)?;
    let swapped_admitted = store.admit_page(&swapped_source)?;
    let payload_bytes = source.page_charge().payload_bytes()?;
    assert_eq!(swapped_source.page_charge().payload_bytes()?, payload_bytes);
    assert_ne!(
        source.observations[0].record().as_bytes(),
        swapped_source.observations[0].record().as_bytes()
    );
    queue
        .bind_page_admission(PageAdmission::new(2, payload_bytes * 2)?)
        .map_err(|_| "admission pool was already bound")?;
    let before = queue.checkpoint_digest();
    let source_staging = prepare_page_staging(&mut queue, &source_admitted)?;
    let mut source_future = Box::pin(source_staging.stage());
    let Poll::Ready(Ok(source_staged)) = poll_once(&mut source_future) else {
        panic!("source typed-page staging did not complete immediately");
    };
    let swapped_staging = prepare_page_staging(&mut queue, &swapped_admitted)?;
    let mut swapped_future = Box::pin(swapped_staging.stage());
    let Poll::Ready(Ok(swapped_staged)) = poll_once(&mut swapped_future) else {
        panic!("swapped typed-page staging did not complete immediately");
    };
    assert_ne!(source_staged.as_bytes(), swapped_staged.as_bytes());
    assert_eq!(source_staged.as_bytes().len(), payload_bytes);
    assert_eq!(swapped_staged.as_bytes().len(), payload_bytes);
    assert!(matches!(
        commit_staged_charged_page(
            &mut queue,
            &work[0].1,
            consumer_projection(&source, &work[0].1),
            Vec::new(),
            source_admitted,
            swapped_staged,
        ),
        Err(inventory_assessment::snapshot::s13::PageCommitError::StagedPageMismatch)
    ));
    assert_eq!(queue.checkpoint_digest(), before);
    assert_eq!(
        queue.page_admission().usage(),
        PageUsage {
            pages: 1,
            bytes: payload_bytes
        }
    );
    let mut wrong_projection = consumer_projection(&source, &work[0].1);
    wrong_projection.observed_at_ms += 1;
    assert!(matches!(
        commit_staged_charged_page(
            &mut queue,
            &work[0].1,
            wrong_projection,
            Vec::new(),
            store.admit_page(&source)?,
            source_staged,
        ),
        Err(inventory_assessment::snapshot::s13::PageCommitError::Projection)
    ));
    assert_eq!(queue.checkpoint_digest(), before);
    assert_eq!(
        queue.page_admission().usage(),
        PageUsage { pages: 0, bytes: 0 }
    );
    assert!(
        queue
            .scope(&work[0].1)
            .ok_or("missing queued root")?
            .outcome()
            .is_none()
    );
    let resolved_source_staging = prepare_page_staging(&mut queue, &store.admit_page(&source)?)?;
    let mut next_source_future = Box::pin(resolved_source_staging.stage());
    let Poll::Ready(Ok(resolved_source_staged)) = poll_once(&mut next_source_future) else {
        panic!("source typed-page staging did not complete immediately");
    };
    assert_eq!(
        commit_staged_charged_page(
            &mut queue,
            &work[0].1,
            consumer_projection(&source, &work[0].1),
            Vec::new(),
            store.admit_page(&source)?,
            resolved_source_staged,
        )?,
        Committed {
            repeated: false,
            held_until_ms: None
        }
    );
    assert_eq!(
        queue.page_admission().usage(),
        PageUsage { pages: 0, bytes: 0 }
    );
    Ok(())
}

#[tokio::test]
async fn cancelling_consumer_typed_page_stage_reclaims_its_reservation() -> TestResult {
    let (store, _, account, work, mut queue) = consumer_fixture().await?;
    let root = &work[0].1;
    let source = consumer_page(work[0].2.clone(), &account, true)?;
    let admitted = store.admit_page(&source)?;
    let payload_bytes = source.page_charge().payload_bytes()?;
    queue
        .bind_page_admission(PageAdmission::new(1, payload_bytes)?)
        .map_err(|_| "admission pool was already bound")?;
    let staging = prepare_page_staging(&mut queue, &admitted)?;
    let mut pending = Box::pin(async move {
        let staged = staging.stage().await?;
        std::future::pending::<()>().await;
        Ok::<_, StageError<StageBufferError>>(staged)
    });
    assert!(poll_once(&mut pending).is_pending());
    assert_eq!(
        queue.page_admission().usage(),
        PageUsage {
            pages: 1,
            bytes: payload_bytes
        }
    );
    drop(pending);
    assert_eq!(
        queue.page_admission().usage(),
        PageUsage { pages: 0, bytes: 0 }
    );
    assert!(
        queue
            .scope(&root)
            .ok_or("missing queued root")?
            .outcome()
            .is_none()
    );
    Ok(())
}

#[test]
fn cancelling_pending_exact_capacity_stage_reclaims_final_permit() {
    let admission = PageAdmission::new(1, 64).unwrap();
    let expected = admission.checked_page_bytes(64).unwrap();
    let mut future = Box::pin(admission.stage_async(expected, |_buffer| {
        Box::pin(async { std::future::pending::<Result<(), Infallible>>().await })
    }));
    assert!(poll_once(&mut future).is_pending());
    assert_eq!(
        admission.usage(),
        PageUsage {
            pages: 1,
            bytes: 64
        }
    );

    drop(future);
    assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });

    let reacquired = stage_page(&admission, 64).unwrap();
    assert_eq!(reacquired.byte_len(), 64);
    assert_eq!(
        admission.usage(),
        PageUsage {
            pages: 1,
            bytes: 64
        }
    );
    drop(reacquired);
    assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });
}

#[test]
fn cancelling_queue_backpressure_reclaims_final_page_permit() {
    let admission = PageAdmission::new(1, 64).unwrap();
    let (sender, mut receiver) = tokio::sync::mpsc::channel(1);
    let occupied = sender.try_reserve().unwrap();

    let page = stage_page(&admission, 64).unwrap();
    assert_eq!(
        admission.usage(),
        PageUsage {
            pages: 1,
            bytes: 64
        }
    );
    let mut send = Box::pin(sender.send(page));
    assert!(poll_once(&mut send).is_pending());
    drop(send);
    assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });

    drop(occupied);
    let reacquired = stage_page(&admission, 64).unwrap();
    sender.try_send(reacquired).unwrap();
    let delivered = receiver.try_recv().unwrap();
    assert_eq!(delivered.byte_len(), 64);
    drop(delivered);
    assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });
}

#[test]
fn dropping_cancelled_stage_future_releases_only_its_permit() {
    let admission = PageAdmission::new(2, 100).unwrap();
    let held = stage_page(&admission, 20).unwrap();
    let cloned = admission.clone();
    let expected = admission.checked_page_bytes(80).unwrap();
    let mut future = Box::pin(admission.stage_async(expected, move |_buffer| {
        Box::pin(async move {
            let _owner = cloned;
            std::future::pending::<Result<(), Infallible>>().await
        })
    }));
    assert!(poll_once(&mut future).is_pending());
    assert_eq!(
        admission.usage(),
        PageUsage {
            pages: 2,
            bytes: 100
        }
    );
    drop(future);
    assert_eq!(
        admission.usage(),
        PageUsage {
            pages: 1,
            bytes: 20
        }
    );
    assert_eq!(held.byte_len(), 20);

    let reacquired = stage_page(&admission, 80).unwrap();
    assert_eq!(reacquired.byte_len(), 80);
    assert_eq!(
        admission.usage(),
        PageUsage {
            pages: 2,
            bytes: 100
        }
    );
    drop(reacquired);
    assert_eq!(
        admission.usage(),
        PageUsage {
            pages: 1,
            bytes: 20
        }
    );
    drop(held);
    assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });
}

#[test]
fn failed_stage_releases_reservation() {
    let admission = PageAdmission::new(2, 100).unwrap();
    let held = stage_page(&admission, 40).unwrap();
    let expected = admission.checked_page_bytes(60).unwrap();
    let mut future = Box::pin(admission.stage_async(expected, |_buffer| {
        Box::pin(async { Err::<(), _>("staging failure") })
    }));
    assert!(matches!(
        poll_once(&mut future),
        Poll::Ready(Err(StageError::Stage("staging failure")))
    ));
    assert_eq!(
        admission.usage(),
        PageUsage {
            pages: 1,
            bytes: 40
        }
    );

    let reacquired = stage_page(&admission, 60).unwrap();
    assert_eq!(reacquired.byte_len(), 60);
    assert_eq!(
        admission.usage(),
        PageUsage {
            pages: 2,
            bytes: 100
        }
    );
    assert_eq!(held.consume(|bytes| bytes.len()), 40);
    assert_eq!(
        admission.usage(),
        PageUsage {
            pages: 1,
            bytes: 60
        }
    );
    assert_eq!(reacquired.consume(|bytes| bytes.len()), 60);
    assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });
}

#[test]
fn cloned_admission_handles_enforce_limits_across_threads() {
    let admission = PageAdmission::new(2, 100).unwrap();
    let barrier = Arc::new(Barrier::new(3));
    let handles: Vec<_> = (0..2)
        .map(|_| {
            let shared = admission.clone();
            let start = Arc::clone(&barrier);
            thread::spawn(move || {
                start.wait();
                stage_page(&shared, 60)
            })
        })
        .collect();
    barrier.wait();
    let mut pages = Vec::new();
    let mut errors = Vec::new();
    for handle in handles {
        match handle.join().unwrap() {
            Ok(page) => pages.push(page),
            Err(error) => errors.push(error),
        }
    }
    assert_eq!(pages.len(), 1);
    assert_eq!(
        errors,
        vec![StageError::Admission(AdmissionError::ByteCapacity {
            limit: 100
        })]
    );
    assert_eq!(
        admission.usage(),
        PageUsage {
            pages: 1,
            bytes: 60
        }
    );
    drop(pages);
    assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });
}

#[test]
fn decision_rejects_oversized_and_exhausted_capacities() {
    use inventory_assessment::snapshot::s14::decision::{
        PageUsage as Usage, ReserveResult, reserve,
    };
    let empty = Usage { pages: 0, bytes: 0 };
    assert_eq!(
        reserve(empty, 2, 100, 101),
        ReserveResult::Oversized {
            requested: 101,
            limit: 100
        }
    );
    assert_eq!(
        reserve(
            Usage {
                pages: 2,
                bytes: 40
            },
            2,
            100,
            0
        ),
        ReserveResult::PagesFull { limit: 2 }
    );
    assert_eq!(
        reserve(
            Usage {
                pages: 1,
                bytes: 90
            },
            2,
            100,
            11
        ),
        ReserveResult::BytesFull { limit: 100 }
    );
    assert_eq!(
        reserve(
            Usage {
                pages: 1,
                bytes: usize::MAX
            },
            2,
            100,
            1
        ),
        ReserveResult::BytesFull { limit: 100 }
    );
    assert_eq!(
        reserve(empty, 0, 100, 0),
        ReserveResult::PagesFull { limit: 0 }
    );
    assert_eq!(
        reserve(empty, 2, 0, 1),
        ReserveResult::Oversized {
            requested: 1,
            limit: 0
        }
    );
    assert_eq!(
        reserve(
            Usage {
                pages: usize::MAX,
                bytes: usize::MAX
            },
            usize::MAX,
            usize::MAX,
            1
        ),
        ReserveResult::PagesFull { limit: usize::MAX }
    );
    assert_eq!(
        reserve(
            Usage {
                pages: 1,
                bytes: usize::MAX
            },
            2,
            usize::MAX,
            1
        ),
        ReserveResult::BytesFull { limit: usize::MAX }
    );
}

#[test]
fn decision_release_reclaims_only_one_well_formed_permit() {
    use inventory_assessment::snapshot::s14::decision::{PageUsage as Usage, release};
    assert_eq!(
        release(
            Usage {
                pages: 1,
                bytes: 10
            },
            10
        ),
        Some(Usage { pages: 0, bytes: 0 })
    );
    assert_eq!(
        release(
            Usage {
                pages: 1,
                bytes: 10
            },
            9
        ),
        None
    );
    assert_eq!(release(Usage { pages: 0, bytes: 0 }, 0), None);
    assert_eq!(
        release(
            Usage {
                pages: 2,
                bytes: 10
            },
            5
        ),
        Some(Usage { pages: 1, bytes: 5 })
    );
    let underflowing = Usage { pages: 2, bytes: 5 };
    assert_eq!(release(underflowing, 10), None);
    assert_eq!(underflowing, Usage { pages: 2, bytes: 5 });
    assert_eq!(release(underflowing, 5), Some(Usage { pages: 1, bytes: 0 }));
}

#[test]
fn rejects_invalid_shared_caps_and_accepts_exact_global_limits() {
    assert!(matches!(
        PageAdmission::new(0, 1),
        Err(AdmissionError::InvalidLimits { pages: 0, bytes: 1 })
    ));
    assert!(matches!(
        PageAdmission::new(1, 0),
        Err(AdmissionError::InvalidLimits { pages: 1, bytes: 0 })
    ));
    assert!(matches!(
        PageAdmission::new(MAX_ACTIVE_PAGES + 1, 1),
        Err(AdmissionError::InvalidLimits { pages, bytes: 1 }) if pages == MAX_ACTIVE_PAGES + 1
    ));
    assert!(matches!(
        PageAdmission::new(1, MAX_ACTIVE_BYTES + 1),
        Err(AdmissionError::InvalidLimits { pages: 1, bytes }) if bytes == MAX_ACTIVE_BYTES + 1
    ));
    let admission = PageAdmission::new(MAX_ACTIVE_PAGES, MAX_ACTIVE_BYTES).unwrap();
    let page = stage_page(&admission, MAX_ACTIVE_BYTES).unwrap();
    assert_eq!(
        admission.usage(),
        PageUsage {
            pages: 1,
            bytes: MAX_ACTIVE_BYTES
        }
    );
    assert!(matches!(
        stage_page(&admission, 1),
        Err(StageError::Admission(AdmissionError::ByteCapacity {
            limit: MAX_ACTIVE_BYTES
        }))
    ));
    assert_eq!(
        page.consume(|bytes| {
            assert_eq!(
                admission.usage(),
                PageUsage {
                    pages: 1,
                    bytes: MAX_ACTIVE_BYTES
                }
            );
            bytes.len()
        }),
        MAX_ACTIVE_BYTES
    );
    assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });
}

#[test]
fn proptest_repeated_stage_and_release_matches_independent_capacity_ledger() {
    proptest!(|(requests in prop::collection::vec(0usize..=64, 0..64), release_after in 1usize..=4)| {
        let admission = PageAdmission::new(4, 128).unwrap();
        let mut active: Vec<ChargedPage> = Vec::new();
        for request in requests {
            if active.len() >= release_after {
                drop(active.remove(0));
            }
            let active_bytes = active.iter().map(|page| page.byte_len()).sum::<usize>();
            let expected = if active.len() >= 4 {
                Err(AdmissionError::PageCapacity { limit: 4 })
            } else if active_bytes + request > 128 {
                Err(AdmissionError::ByteCapacity { limit: 128 })
            } else {
                Ok(())
            };
            match (stage_page(&admission, request), expected) {
                (Ok(page), Ok(())) => active.push(page),
                (Err(StageError::Admission(actual)), Err(failed_expected)) => prop_assert_eq!(actual, failed_expected),
                _ => prop_assert!(false, "admission disagrees with independent ledger for {request} bytes"),
            }
            let usage = admission.usage();
            prop_assert!(usage.pages <= 4);
            prop_assert!(usage.bytes <= 128);
            prop_assert_eq!(usage.pages, active.len());
            prop_assert_eq!(usage.bytes, active.iter().map(|page| page.byte_len()).sum::<usize>());
        }
    });
}

#[test]
fn proptest_accepted_page_survives_oversized_neighbor_and_repeated_exact_limit() {
    proptest!(|(max_bytes in 1usize..=64, accepted_seed in 0usize..=64)| {
        let accepted_bytes = accepted_seed % (max_bytes + 1);
        let admission = PageAdmission::new(2, max_bytes).unwrap();
        let accepted = stage_page(&admission, accepted_bytes)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(accepted.byte_len(), accepted_bytes);
        prop_assert_eq!(admission.usage(), PageUsage { pages: 1, bytes: accepted_bytes });

        let wider_pool = PageAdmission::new(2, max_bytes + 1).unwrap();
        let oversized = wider_pool.checked_page_bytes(max_bytes + 1).unwrap();
        let mut factory_called = false;
        let mut rejected = Box::pin(admission.stage_async(oversized, |_buffer| {
            factory_called = true;
            Box::pin(async { Ok::<_, Infallible>(()) })
        }));
        let result = poll_once(&mut rejected);
        drop(rejected);
        prop_assert!(matches!(
            result,
            Poll::Ready(Err(StageError::Admission(AdmissionError::OversizedPage {
                requested,
                limit,
            }))) if requested == max_bytes + 1 && limit == max_bytes
        ), "wrong rejection for oversized neighbor");
        prop_assert!(!factory_called);
        prop_assert_eq!(admission.usage(), PageUsage { pages: 1, bytes: accepted_bytes });
        prop_assert_eq!(accepted.consume(|bytes| bytes.len()), accepted_bytes);
        prop_assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });

        let exact = stage_page(&admission, max_bytes)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(exact.byte_len(), max_bytes);
        prop_assert_eq!(admission.usage(), PageUsage { pages: 1, bytes: max_bytes });
        prop_assert!(matches!(
            stage_page(&admission, 1),
            Err(StageError::Admission(AdmissionError::ByteCapacity { limit })) if limit == max_bytes
        ), "exact charge did not exhaust the byte budget");
        prop_assert_eq!(exact.consume(|bytes| bytes.len()), max_bytes);
        prop_assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });

        let repeated = stage_page(&admission, max_bytes)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(repeated.consume(|bytes| bytes.len()), max_bytes);
        prop_assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });
    });
}

#[test]
fn zero_byte_pages_consume_page_capacity_and_release_once() {
    let admission = PageAdmission::new(2, 1).unwrap();
    let first = stage_page(&admission, 0).unwrap();
    let second = stage_page(&admission, 0).unwrap();
    assert_eq!(admission.usage(), PageUsage { pages: 2, bytes: 0 });
    assert!(matches!(
        stage_page(&admission, 0),
        Err(StageError::Admission(AdmissionError::PageCapacity {
            limit: 2
        }))
    ));
    drop(first);
    assert_eq!(admission.usage(), PageUsage { pages: 1, bytes: 0 });
    drop(second);
    assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });
}
