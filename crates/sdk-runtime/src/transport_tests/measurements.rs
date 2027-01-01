use super::*;
use std::io::{Read as _, Write as _};

#[test]
#[ignore = "run alone with --nocapture to inspect lock contention"]
fn independent_origin_contention() -> TestResult {
    for (workers, cap) in [
        (1_usize, None),
        (1, Some(64)),
        (4, None),
        (4, Some(64)),
        (8, None),
        (8, Some(64)),
    ] {
        let telemetry = Arc::new(SocketTelemetry::default());
        let registry = Arc::new(IdleRegistry::new(cap, Arc::downgrade(&telemetry)));
        let hosts = (0..workers)
            .map(|index| format!("https://host-{index}.test"))
            .collect::<Vec<_>>();
        let active = hosts
            .iter()
            .map(|host| registry.begin_request(host.as_str().into()))
            .collect::<Vec<_>>();
        let barrier = std::sync::Barrier::new(workers);
        let elapsed = std::thread::scope(|scope| {
            hosts
                .iter()
                .map(|host| {
                    scope.spawn(|| {
                        barrier.wait();
                        let mut wait = Duration::ZERO;
                        let mut hold = Duration::ZERO;
                        for _ in 0..10_000 {
                            let start = Instant::now();
                            let mut state = lock(registry.state_for(host));
                            let acquired = Instant::now();
                            super::super::idle::protect_origin(&mut state, host);
                            let done = Instant::now();
                            drop(state);
                            wait = wait.saturating_add(acquired.duration_since(start));
                            hold = hold.saturating_add(done.duration_since(acquired));
                            registry.finish_request(host);
                        }
                        (wait, hold)
                    })
                })
                .collect::<Vec<_>>()
                .into_iter()
                .map(|thread| thread.join().map_err(|_| "worker failed"))
                .collect::<Result<Vec<_>, _>>()
        })?;
        let samples = u32::try_from(workers)?.saturating_mul(10_000);
        let mean = |time: Duration| time.checked_div(samples).unwrap_or_default();
        eprintln!(
            "cap={cap:?} origins={workers} mean_wait={:?} mean_hold={:?}",
            mean(elapsed.iter().map(|x| x.0).sum()),
            mean(elapsed.iter().map(|x| x.1).sum())
        );
        drop(active);
        crate::check_eq(
            hosts
                .iter()
                .all(|host| lock(registry.state_for(host)).origins.is_empty()),
            true,
        )?;
    }
    Ok(())
}

fn old_decode(compressed: impl bytes::Buf, limit: usize) -> io::Result<Vec<u8>> {
    let decoder = flate2::read::MultiGzDecoder::new(compressed.reader());
    let mut decoded = Vec::new();
    decoder
        .take(u64_or_max(limit).saturating_add(1))
        .read_to_end(&mut decoded)?;
    Ok(decoded)
}

#[tokio::test]
#[ignore = "set SDK_GZIP_MODE to aggregate, streaming or blocking and run alone with --nocapture"]
async fn gzip_comparison() -> TestResult {
    use flate2::{Compression, write::GzEncoder};
    use futures_util::StreamExt;
    let mode = std::env::var("SDK_GZIP_MODE").unwrap_or_else(|_| "streaming".to_owned());
    let paced = std::env::var_os("SDK_GZIP_PACED").is_some();
    let pool = Arc::new(Semaphore::new(2));
    for bytes in [4096, 1_048_576] {
        for compression in [Compression::default(), Compression::none()] {
            let payload = vec![b'x'; bytes];
            let mut encoder = GzEncoder::new(Vec::new(), compression);
            encoder.write_all(&payload)?;
            let wire = Bytes::from(encoder.finish()?);
            let limit = bytes.max(wire.len());
            let started = Instant::now();
            let jobs = (0..8).map(|_| {
                let wire_copy = wire.clone();
                let inner_mode = mode.as_str();
                let pool_copy = Arc::clone(&pool);
                async move {
                    let mut inner_wire = wire_copy;
                    let chunks = std::iter::from_fn(move || {
                        if inner_wire.is_empty() {
                            return None;
                        }
                        let data = inner_wire.split_to(inner_wire.len().min(4096));
                        Some(Ok::<_, io::Error>(http_body::Frame::data(
                            Bytes::copy_from_slice(&data),
                        )))
                    });
                    let inner_chunks = futures_util::stream::iter(chunks).enumerate().then(
                        move |(index, frame)| async move {
                            if paced && index.is_multiple_of(16) {
                                tokio::task::yield_now().await;
                            }
                            frame
                        },
                    );
                    let body = SdkBody::from_body_1_x(StreamBody::new(inner_chunks));
                    let mut capped = bounded_response(
                        response(body)?,
                        limit,
                        SharedStatistics::default(),
                        true,
                        None,
                    )?;
                    let next_body = capped.take_body();
                    let result = match inner_mode {
                        "aggregate" => old_decode(
                            next_body
                                .collect()
                                .await
                                .map_err(io::Error::other)?
                                .aggregate(),
                            limit,
                        )?,
                        "blocking" => {
                            let permit = pool_copy.acquire_owned().await?;
                            let compressed = next_body
                                .collect()
                                .await
                                .map_err(io::Error::other)?
                                .aggregate();
                            tokio::task::spawn_blocking(move || {
                                let _permit = permit;
                                old_decode(compressed, limit)
                            })
                            .await??
                        }
                        "streaming" => {
                            capped
                                .headers_mut()
                                .try_insert(http::header::CONTENT_ENCODING, "gzip")?;
                            *capped.body_mut() = next_body;
                            let result = decode_gzip_response(capped, limit)
                                .await
                                .map_err(io::Error::other)?;
                            crate::check_eq(
                                result.body().bytes().ok_or("missing bytes")?.len(),
                                bytes,
                            )?;
                            return Ok::<_, Box<dyn Error>>(result);
                        }
                        _ => return Err("unknown gzip comparison mode".into()),
                    };
                    crate::check_eq(result.len(), bytes)?;
                    *capped.body_mut() = SdkBody::from(result);
                    Ok(capped)
                }
            });
            let mut completed = Box::pin(futures_util::future::try_join_all(jobs));
            let mut max_poll = Duration::ZERO;
            let retained = std::future::poll_fn(|cx| {
                let start = Instant::now();
                let outcome = completed.as_mut().poll(cx);
                max_poll = max_poll.max(start.elapsed());
                outcome
            })
            .await?;
            crate::check_eq(retained.len(), 8)?;
            eprintln!(
                "mode={mode} paced={paced} concurrent=8 compressed={} decoded={bytes} elapsed={:?} longest_poll={max_poll:?}",
                wire.len(),
                started.elapsed()
            );
        }
    }
    Ok(())
}
