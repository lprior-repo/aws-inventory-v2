//! Deterministic admission comparison. Eight accounts queue before 64 held
//! slots return, either together or eight per millisecond. Hold admitted work
//! for 4 ms so a late account cannot get credit for another account's slots.
use super::*;
use futures_util::{StreamExt, stream::FuturesUnordered};
use tokio::time::{Instant, sleep};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

#[derive(Default, Debug)]
struct Sample {
    admitted: Vec<u16>,
    waits_ms: Vec<u128>,
    free: Vec<usize>,
}

async fn trial(fair: bool, window_ms: u64, staggered: bool) -> TestResult<Sample> {
    let slots = PageSlots::new(64);
    let executor = ApiExecutor::new(ExecutorConfig::default())?;
    let mut held = Arc::clone(slots.primary()).acquire_many_owned(64).await?;
    let window = Duration::from_millis(window_ms);
    let started = Instant::now();
    let mut queue = FuturesUnordered::new();
    for _ in 0..8 {
        queue.push(async {
            let grant = reserve_batch(&slots, 64, &executor, window, fair).await?;
            let sample = (
                grant.count,
                started.elapsed().as_millis(),
                slots.available_permits(),
            );
            sleep(Duration::from_millis(4)).await;
            drop(grant);
            Ok::<_, SweepError>(sample)
        });
    }
    assert!(futures_util::poll!(queue.next()).is_pending());
    let release = async move {
        if staggered {
            for _ in 0..8 {
                sleep(Duration::from_millis(1)).await;
                drop(held.split(8).ok_or("missing eight held permits")?);
            }
        }
        drop(held);
        Ok::<_, &'static str>(())
    };
    let collect = async {
        let mut sample = Sample::default();
        for _ in 0..8 {
            let (count, wait, free) = queue.next().await.ok_or("missing grant")??;
            sample.admitted.push(count);
            sample.waits_ms.push(wait);
            sample.free.push(free);
        }
        Ok::<_, Box<dyn std::error::Error>>(sample)
    };
    let (released, sample) = tokio::join!(release, collect);
    released?;
    assert_eq!(slots.available_permits(), 64);
    sample
}

#[tokio::test(start_paused = true)]
async fn queued_accounts_make_progress_without_waiting_for_a_second_batch() -> TestResult {
    for staggered in [false, true] {
        for window_ms in [0, 1, 2, 5, 10] {
            let old = trial(false, window_ms, staggered).await?;
            let new = trial(true, window_ms, staggered).await?;
            eprintln!("staggered={staggered} window_ms={window_ms} old={old:?} new={new:?}");
            assert_eq!(new.admitted, [if staggered { 1 } else { 8 }; 8]);
            assert!(new.waits_ms.iter().all(|ms| *ms <= u128::from(staggered)));
            assert!(new.waits_ms.iter().max() <= old.waits_ms.iter().max());
            assert_eq!(
                new.admitted.iter().sum::<u16>(),
                if staggered { 8 } else { 64 }
            );
        }
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn cancelling_a_queued_worker_returns_its_share_to_the_rest() -> TestResult {
    let slots = PageSlots::new(64);
    let held = Arc::clone(slots.primary()).acquire_many_owned(64).await?;
    let first = ApiExecutor::new(ExecutorConfig::default())?;
    let other = ApiExecutor::new(ExecutorConfig::default())?;
    let cancelled = reserve(Some(&slots), 64, &first);
    let survivor = reserve(Some(&slots), 64, &other);
    tokio::pin!(cancelled, survivor);
    assert!(futures_util::poll!(&mut cancelled).is_pending());
    assert!(futures_util::poll!(&mut survivor).is_pending());
    first.cancel();
    assert!(cancelled.await.is_err());
    drop(held);
    let grant = survivor.await?;
    assert_eq!(grant.count, 64);
    drop(grant);
    assert_eq!(slots.available_permits(), 64);
    Ok(())
}

#[derive(Debug)]
struct Drain {
    elapsed_ms: u128,
    max_wait_ms: u128,
    claims: usize,
}

// Drain 128 pages per account with staggered arrivals and staggered release
// of pre-existing work. Every grant covers at least one page, so there are
// at most 1024 claims. A fixed service time models one batch of parallel pages.
async fn mixed_arrivals(fair: bool, window_ms: u64) -> TestResult<Drain> {
    let slots = PageSlots::new(64);
    let executor = ApiExecutor::new(ExecutorConfig::default())?;
    let mut held = Arc::clone(slots.primary()).acquire_many_owned(64).await?;
    let window = Duration::from_millis(window_ms);
    let started = Instant::now();
    let account = async |arrival| {
        if arrival != 0 {
            sleep(Duration::from_millis(arrival)).await;
        }
        let mut left = 128_u16;
        let mut worst = 0;
        let mut claims = 0_usize;
        while left > 0 {
            let wait = Instant::now();
            let grant = reserve_batch(&slots, left.min(64), &executor, window, fair).await?;
            worst = worst.max(wait.elapsed().as_millis());
            claims = claims.saturating_add(1);
            assert!((1..=left.min(64)).contains(&grant.count));
            left = left.saturating_sub(grant.count);
            sleep(Duration::from_millis(4)).await;
            drop(grant);
        }
        Ok::<_, SweepError>((worst, claims))
    };
    let release = async move {
        for _ in 0..8 {
            sleep(Duration::from_millis(1)).await;
            drop(held.split(8).ok_or("missing held permits")?);
        }
        Ok::<_, &'static str>(())
    };
    let accounts = [0, 0, 0, 0, 2, 3, 4, 5].map(account);
    let (released, finished) = tokio::join!(release, futures_util::future::join_all(accounts));
    released?;
    assert_eq!(slots.available_permits(), 64);
    let mut drain = Drain {
        elapsed_ms: started.elapsed().as_millis(),
        max_wait_ms: 0,
        claims: 0,
    };
    for result in finished {
        let (wait, claims) = result?;
        drain.max_wait_ms = drain.max_wait_ms.max(wait);
        drain.claims = drain.claims.saturating_add(claims);
    }
    Ok(drain)
}

#[tokio::test(start_paused = true)]
async fn staggered_and_late_claimants_finish_without_starvation() -> TestResult {
    for window_ms in [0, 1, 2, 5, 10] {
        let old = mixed_arrivals(false, window_ms).await?;
        let new = mixed_arrivals(true, window_ms).await?;
        eprintln!("mixed window_ms={window_ms} old={old:?} new={new:?}");
        assert!(new.claims <= 1024);
        assert!(new.elapsed_ms <= old.elapsed_ms);
        assert!(new.max_wait_ms <= old.max_wait_ms);
        assert!(new.max_wait_ms <= 4);
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn late_arrival_shares_with_woken_but_unpolled_workers() -> TestResult {
    let slots = PageSlots::new(64);
    let held = Arc::clone(slots.primary()).acquire_many_owned(64).await?;
    let executor = ApiExecutor::new(ExecutorConfig::default())?;
    let first = reserve(Some(&slots), 64, &executor);
    let second = reserve(Some(&slots), 64, &executor);
    tokio::pin!(first, second);
    assert!(futures_util::poll!(&mut first).is_pending());
    assert!(futures_util::poll!(&mut second).is_pending());
    drop(held);
    let late = reserve(Some(&slots), 64, &executor).await?;
    let first = first.await?;
    let second = second.await?;
    assert_eq!([late.count, first.count, second.count], [22, 21, 21]);
    assert_eq!(slots.available_permits(), 0);
    drop((first, second, late));
    assert_eq!(slots.available_permits(), 64);
    Ok(())
}
