use std::future::pending;
use std::io::{self, ErrorKind};
use std::task::Poll;
use std::time::Duration;

use super::{connect, request};

#[tokio::test]
async fn dropping_a_request_interrupts_only_its_unfinished_connections() {
    let mut first = Box::pin(connect(pending::<io::Result<()>>()));
    let mut sibling = Box::pin(connect(pending::<io::Result<()>>()));
    let mut a = Box::pin(request(async {
        assert!(futures_util::poll!(&mut first).is_pending());
        assert!(futures_util::poll!(&mut sibling).is_pending());
        pending::<()>().await;
    }));
    let mut b = Box::pin(request(connect(pending::<io::Result<()>>())));
    assert!(futures_util::poll!(&mut a).is_pending());
    assert!(futures_util::poll!(&mut b).is_pending());
    drop(a);
    for attempt in [&mut first, &mut sibling] {
        assert!(matches!(
            futures_util::poll!(attempt),
            Poll::Ready(Err(e)) if e.kind() == ErrorKind::Interrupted
        ));
    }
    assert!(futures_util::poll!(&mut b).is_pending());
}

#[tokio::test(start_paused = true)]
async fn foreground_setup_preserves_success_and_the_original_error() {
    let success = request(connect(async {
        tokio::time::sleep(Duration::from_secs(1)).await;
        Ok(42)
    }));
    let failure = request(connect(async {
        tokio::time::sleep(Duration::from_secs(1)).await;
        Err::<(), _>(io::Error::from(ErrorKind::ConnectionRefused))
    }));
    let (success, failure) = tokio::join!(success, failure);
    assert!(matches!(success, Ok(42)));
    assert!(matches!(failure, Err(e) if e.kind() == ErrorKind::ConnectionRefused));
}

#[derive(Default)]
struct WakeFlag(std::sync::atomic::AtomicBool);

impl std::task::Wake for WakeFlag {
    fn wake(self: std::sync::Arc<Self>) {
        self.0.store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

impl WakeFlag {
    fn notified(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::SeqCst)
    }
}

proptest::proptest! {
    #[test]
    fn ending_one_request_wakes_all_and_only_its_detached_dials(
        plan in proptest::collection::vec((1_usize..9, proptest::num::u8::ANY), 2..9),
    ) {
        use std::sync::Arc;
        use std::task::{Context, Waker};
        use futures_util::FutureExt;
        use proptest::prelude::*;

        // Keep each dial alive beyond the request, like Hyper's detached
        // connect task. Give each one a distinct waker to detect lost wakes.
        let mut groups: Vec<Vec<_>> = plan.iter().map(|(count, _)| {
            (0..*count).map(|_| Box::pin(connect(pending::<io::Result<()>>()))).collect()
        }).collect();
        let mut owners = Vec::new();
        for (dials, (_, order)) in groups.iter_mut().zip(plan) {
            let flags: Vec<_> = dials.iter().map(|_| Arc::new(WakeFlag::default())).collect();
            let wakers: Vec<_> = flags.iter().cloned().map(Waker::from).collect();
            let mut owner = Box::pin(request(async move {
                for (dial, waker) in dials.iter_mut().zip(wakers) {
                    assert!(dial.as_mut().poll(&mut Context::from_waker(&waker)).is_pending());
                }
                pending::<()>().await;
            }));
            prop_assert!(owner.as_mut().now_or_never().is_none());
            owners.push((order, flags, owner));
        }
        owners.sort_by_key(|(order, _, _)| *order);
        while let Some((_, flags, owner)) = owners.pop() {
            prop_assert!(flags.iter().all(|flag| !flag.notified()));
            drop(owner);
            prop_assert!(flags.iter().all(|flag| flag.notified()));
        }
        drop(owners);
        for dial in groups.iter_mut().flatten() {
            prop_assert!(matches!(
                dial.as_mut().now_or_never(),
                Some(Err(e)) if e.kind() == ErrorKind::Interrupted
            ));
        }
    }
}

#[tokio::test]
async fn detached_dial_does_not_repoll_setup_or_cancel_the_foreground_retry() {
    let polls = std::cell::Cell::new(0);
    let mut spare = Box::pin(connect(std::future::poll_fn(|_| {
        polls.set(polls.get() + 1);
        Poll::<io::Result<()>>::Pending
    })));
    let (transfer, detached) = tokio::sync::oneshot::channel();
    let (resume, resumed) = tokio::sync::oneshot::channel::<()>();
    let mut owner = Box::pin(request(async move {
        assert!(futures_util::poll!(&mut spare).is_pending());
        assert!(transfer.send(spare).is_ok());
        assert!(resumed.await.is_ok());
        connect(async { Ok(42) }).await
    }));
    assert!(futures_util::poll!(&mut owner).is_pending());
    // Simulate the executor polling the loser outside the still-live request.
    let interrupted = match detached.await {
        Ok(mut spare) => matches!(
            futures_util::poll!(&mut spare),
            Poll::Ready(Err(e)) if e.kind() == ErrorKind::Interrupted
        ),
        Err(_) => false,
    };
    assert!(interrupted);
    assert_eq!(polls.get(), 1);
    assert!(resume.send(()).is_ok());
    assert!(matches!(owner.await, Ok(42)));
}

#[tokio::test]
async fn connector_started_outside_request_scope_can_yield_and_resume() {
    let result = connect(async {
        tokio::task::yield_now().await;
        Ok(42)
    })
    .await;
    assert!(matches!(result, Ok(42)));
}
