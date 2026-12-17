use inventory_assessment::snapshot::s14::{
    AdmissionError, ChargedPage, MAX_ACTIVE_BYTES, MAX_ACTIVE_PAGES, PageAdmission, PageUsage,
    StageBufferError, StageError,
};
use proptest::prelude::*;
use std::convert::Infallible;
use std::future::Future;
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
    let mut future = Box::pin(admission.stage(expected, |mut buffer| {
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
    let mut rejected = Box::pin(admission.stage(oversized, |_buffer| {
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
    let mut future = Box::pin(admission.stage(expected, |mut buffer| {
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
    let mut future = Box::pin(admission.stage(expected, |mut buffer| {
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
    let mut future = Box::pin(admission.stage(outer_expected, move |mut outer_writer| {
        Box::pin(async move {
            let inner_expected = inner_admission.checked_page_bytes(100).unwrap();
            let inner = inner_admission
                .stage(inner_expected, |mut inner_writer| {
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
    }));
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
    let mut future = Box::pin(admission.stage(expected, |mut buffer| {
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
    let future = admission.stage(expected, |mut buffer| {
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
    let mut rejected = Box::pin(admission.stage(oversized, |_buffer| {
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

    let first = receiver.try_recv().unwrap();
    assert_eq!(first.as_bytes(), b"first");
    drop(first);
    let second = receiver.try_recv().unwrap();
    assert_eq!(second.as_bytes(), b"second");
    drop(second);
    assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });
    assert!(matches!(receiver.try_recv(), Err(TryRecvError::Empty)));
}

fn stage_payload(
    admission: &PageAdmission,
    payload: &'static [u8],
) -> Result<ChargedPage, StageError<StageBufferError>> {
    let expected = admission
        .checked_page_bytes(payload.len())
        .map_err(StageError::Admission)?;
    let mut future = Box::pin(admission.stage(expected, move |mut buffer| {
        Box::pin(async move { buffer.write(payload) })
    }));
    match poll_once(&mut future) {
        Poll::Ready(result) => result,
        Poll::Pending => panic!("owned page staging unexpectedly suspended"),
    }
}

#[test]
fn cancelling_pending_exact_capacity_stage_reclaims_final_permit() {
    let admission = PageAdmission::new(1, 64).unwrap();
    let expected = admission.checked_page_bytes(64).unwrap();
    let mut future = Box::pin(admission.stage::<Infallible, _>(expected, |_buffer| {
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
    let mut future = Box::pin(admission.stage::<Infallible, _>(expected, move |_buffer| {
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
    drop(held);
    assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });
    assert_eq!(stage_page(&admission, 80).unwrap().byte_len(), 80);
}

#[test]
fn failed_stage_releases_reservation() {
    let admission = PageAdmission::new(1, 16).unwrap();
    let expected = admission.checked_page_bytes(16).unwrap();
    let mut future = Box::pin(admission.stage(expected, |_buffer| {
        Box::pin(async { Err::<(), _>("staging failure") })
    }));
    assert!(matches!(
        poll_once(&mut future),
        Poll::Ready(Err(StageError::Stage("staging failure")))
    ));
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
    assert_eq!(
        release(underflowing, 5),
        Some(Usage { pages: 1, bytes: 0 })
    );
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
    drop(page);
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
                (Err(StageError::Admission(actual)), Err(expected)) => prop_assert_eq!(actual, expected),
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
        let mut rejected = Box::pin(admission.stage(oversized, |_buffer| {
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
