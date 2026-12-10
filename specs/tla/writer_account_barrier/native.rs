#![forbid(unsafe_code)]
use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::task::Poll;
use std::time::Duration;
use tokio::{
    sync::Notify,
    time::{Instant, timeout_at},
};

#[derive(PartialEq, Eq, Debug)]
enum StoreError {
    Unknown,
}

mod error {
    pub(crate) fn unknown() -> super::StoreError {
        super::StoreError::Unknown
    }
}

include!("barrier.rs");

async fn pending<T>(mut fut: Pin<&mut impl Future<Output = T>>) -> bool {
    poll_fn(|cx| Poll::Ready(fut.as_mut().poll(cx).is_pending())).await
}

async fn project_inspect() {
    for pending in 0..=2 {
        for unknown in [false, true] {
            for other_pending in [false, true] {
                let tracked = AccountBarrier::new();
                let other = AccountBarrier::new();
                for _ in 0..pending {
                    tracked.accepted();
                }
                if unknown {
                    tracked.uncertain();
                }
                if other_pending {
                    other.accepted();
                }
                let wait = tracked.wait(Instant::now() + Duration::from_secs(3));
                tokio::pin!(wait);
                let outcome = poll_fn(|cx| {
                    Poll::Ready(match wait.as_mut().poll(cx) {
                        Poll::Pending => "Pending",
                        Poll::Ready(Ok(())) => "Quiet",
                        Poll::Ready(Err(StoreError::Unknown)) => "Unknown",
                    })
                })
                .await;
                println!("NATIVE_INSPECT={pending},{unknown},{other_pending},{outcome}");
            }
        }
    }
}

async fn verify() -> Result<(), Box<dyn std::error::Error>> {
    project_inspect().await;
    let a = AccountBarrier::new();
    let b = AccountBarrier::new();
    a.accepted();
    a.accepted();
    b.accepted();
    let deadline = Instant::now() + Duration::from_secs(3);
    let first = a.wait(deadline);
    let second = a.wait(deadline);
    tokio::pin!(first, second);
    if !pending(first.as_mut()).await || !pending(second.as_mut()).await {
        return Err("accepted deliveries did not hold both waiters".into());
    }
    a.settle();
    if !pending(first.as_mut()).await || !pending(second.as_mut()).await {
        return Err("one receipt did not release both obligations".into());
    }
    a.settle();
    if first.await != Ok(()) || second.await != Ok(()) {
        return Err("same account settled but unrelated work blocked it".into());
    }
    if b.accepted.load(Ordering::Acquire) != 1 {
        return Err("the other account's delivery changed".into());
    }
    let b_timeout = b.wait(Instant::now() + Duration::from_millis(1));
    tokio::pin!(b_timeout);
    if !pending(b_timeout.as_mut()).await {
        return Err("waiter timed out before virtual clock moved".into());
    }
    tokio::time::advance(Duration::from_millis(2)).await;
    if b_timeout.await != Err(StoreError::Unknown) || b.accepted.load(Ordering::Acquire) != 1 {
        return Err("timeout did not retain an in-flight work obligation".into());
    }
    b.settle();
    if b.wait(deadline).await != Ok(()) {
        return Err("a local timeout latched ambiguity after a known receipt".into());
    }
    let poisoned = AccountBarrier::new();
    poisoned.accepted();
    poisoned.accepted();
    {
        let dropped = poisoned.wait(deadline);
        tokio::pin!(dropped);
        if !pending(dropped.as_mut()).await {
            return Err("dropped waiter did not observe in-flight work".into());
        }
    }
    poisoned.uncertain();
    poisoned.settle();
    let next = poisoned.wait(deadline);
    tokio::pin!(next);
    if !pending(next.as_mut()).await || poisoned.accepted.load(Ordering::Acquire) != 1 {
        return Err("dropped waiter or uncertain receipt did not retain another obligation".into());
    }
    poisoned.settle();
    if next.await != Err(StoreError::Unknown) {
        return Err("ambiguity did not latch across remaining known dispatch".into());
    }
    println!(
        "exact AccountBarrier: parallel waiters, unrelated account, timeout + fresh wait, drop + sticky unknown verified"
    );
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .start_paused(true)
        .build()?
        .block_on(verify())
}
