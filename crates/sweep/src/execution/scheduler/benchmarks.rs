use super::{SweepError, SweepSummary, run};
use std::{cell::Cell, time::Duration};

#[derive(Debug)]
struct Measurement {
    claims: usize,
    single_claims: usize,
    peak: usize,
    elapsed: Duration,
}

async fn workload(concurrency: usize, stagger: u32) -> Result<Measurement, SweepError> {
    const PAGES: u32 = 4_096;
    let next = &Cell::new(0_u32);
    let claims = &Cell::new(0_usize);
    let singles = &Cell::new(0_usize);
    let active = &Cell::new(0_usize);
    let peak = &Cell::new(0_usize);
    let started = tokio::time::Instant::now();
    let summary = run(
        concurrency,
        || true,
        || 0,
        tokio::time::Instant::now,
        |limit| async move {
            claims.set(claims.get().saturating_add(1));
            singles.set(singles.get().saturating_add(usize::from(limit == 1)));
            tokio::time::sleep(Duration::from_millis(1)).await;
            let end = next.get().saturating_add(u32::from(limit)).min(PAGES);
            let leases = (next.get()..end).collect();
            next.set(end);
            Ok(leases)
        },
        |lease: u32| async move {
            active.set(active.get().saturating_add(1));
            peak.set(peak.get().max(active.get()));
            let jitter = lease.checked_rem(stagger).unwrap_or(0);
            let delay = 10_u64.saturating_add(u64::from(jitter));
            tokio::time::sleep(Duration::from_millis(delay)).await;
            active.set(active.get().saturating_sub(1));
            Ok(SweepSummary {
                resource_writes: 1,
                ..SweepSummary::default()
            })
        },
        |_| {},
    )
    .await?;
    assert_eq!(summary.resource_writes, u64::from(PAGES));
    assert_eq!(active.get(), 0);
    assert!(peak.get() <= concurrency);
    Ok(Measurement {
        claims: claims.get(),
        single_claims: singles.get(),
        peak: peak.get(),
        elapsed: started.elapsed(),
    })
}

#[tokio::test(start_paused = true)]
async fn ready_completion_claim_counts() -> Result<(), SweepError> {
    // The original scheduler made 138 and 1,286 claims respectively. Keep at
    // least a 25% burst reduction without increasing the staggered claim count.
    for (name, concurrency, stagger, maximum_claims) in
        [("burst", 256, 0, 100), ("staggered", 64, 17, 1_286)]
    {
        let result = workload(concurrency, stagger).await?;
        println!("virtual {name} {result:?}");
        assert_eq!(result.peak, concurrency);
        assert!(
            result.claims <= maximum_claims,
            "{name} made {} claims; budget is {maximum_claims}",
            result.claims,
        );
    }
    Ok(())
}

/// Real wall-clock scheduler microbenchmark; this does not model AWS latency or
/// measure PostgreSQL. The claim delay exposes avoidable refill round trips.
#[tokio::test]
#[ignore = "scheduler wall-clock microbenchmark"]
async fn benchmark_ready_completion_claims() -> Result<(), SweepError> {
    for trial in 0..5 {
        for (name, concurrency, stagger) in [("burst", 256, 0), ("staggered", 64, 17)] {
            let result = workload(concurrency, stagger).await?;
            println!(
                "trial={trial} scenario={name} pages=4096 concurrency={concurrency} claims={} single_claims={} peak={} elapsed_ms={:.3}",
                result.claims,
                result.single_claims,
                result.peak,
                result.elapsed.as_secs_f64() * 1000.0,
            );
        }
    }
    Ok(())
}
