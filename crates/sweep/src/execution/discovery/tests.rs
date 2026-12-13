use super::lease::trusted_url;
use super::*;
#[test]
fn service_discovery_never_accepts_url_authority_injection() {
    let suffix = ".timestream.us-east-1.amazonaws.com";
    assert!(trusted_url("ingest-cell1.timestream.us-east-1.amazonaws.com", suffix).is_ok());
    for address in [
        "http://ingest-cell1.timestream.us-east-1.amazonaws.com",
        "ingest-cell1.timestream.us-east-1.amazonaws.com.evil.test",
        "127.0.0.1",
        "user@ingest-cell1.timestream.us-east-1.amazonaws.com",
        "ingest-cell1.timestream.us-east-1.amazonaws.com:443",
        "ingest-cell1.timestream.us-west-2.amazonaws.com",
    ] {
        assert!(trusted_url(address, suffix).is_err(), "{address}");
    }
}
#[tokio::test]
async fn leases_expire_and_are_service_account_region_isolated()
-> Result<(), Box<dyn std::error::Error>> {
    let cache = EndpointCache::default();
    let now = Instant::now();
    let endpoint_key = key("123456789012", "timestream-write", "us-east-1");
    let expected = Arc::<str>::from("https://ingest-cell1.timestream.us-east-1.amazonaws.com");
    let first = cache
        .get_or_discover(endpoint_key.clone(), now, || async {
            Ok((Arc::clone(&expected), Duration::from_secs(60)))
        })
        .await?;
    let again = cache
        .get_or_discover(endpoint_key.clone(), now, || async {
            Err(SweepError::Operation("warm cache called discovery"))
        })
        .await?;
    assert_eq!(
        first.as_ref(),
        "https://ingest-cell1.timestream.us-east-1.amazonaws.com"
    );
    assert!(Arc::ptr_eq(&expected, &first));
    assert!(Arc::ptr_eq(&first, &again));
    let expired_now = now
        .checked_add(Duration::from_secs(60))
        .ok_or("clock overflow")?;
    let refreshed = cache
        .get_or_discover(endpoint_key, expired_now, || async {
            Ok((
                Arc::<str>::from("https://refreshed.example"),
                Duration::from_secs(60),
            ))
        })
        .await?;
    assert_eq!(refreshed.as_ref(), "https://refreshed.example");
    for different in [
        key("123456789012", "timestream-query", "us-east-1"),
        key("999999999999", "timestream-write", "us-east-1"),
        key("123456789012", "timestream-write", "us-west-2"),
    ] {
        let result = cache
            .get_or_discover(different, now, || async {
                Ok((
                    Arc::<str>::from("https://distinct.example"),
                    Duration::from_secs(60),
                ))
            })
            .await?;
        assert_eq!(result.as_ref(), "https://distinct.example");
    }
    Ok(())
}

fn key(account: &str, service: &str, region: &str) -> EndpointKey {
    EndpointKey {
        account: account.to_owned(),
        service: service.to_owned(),
        region: region.to_owned(),
    }
}

#[tokio::test]
async fn concurrent_requests_for_one_key_share_discovery() -> Result<(), Box<dyn std::error::Error>>
{
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::sync::{Barrier, Notify};

    let cache = Arc::new(EndpointCache::default());
    let callers = 8;
    let start = Arc::new(Barrier::new(callers));
    let discovery_started = Arc::new(Notify::new());
    let release = Arc::new(Notify::new());
    let count = Arc::new(AtomicUsize::new(0));
    let arrived = Arc::new(AtomicUsize::new(0));
    let now = Instant::now();
    let mut tasks = Vec::new();
    for _ in 0..callers {
        let cache = Arc::clone(&cache);
        let start = Arc::clone(&start);
        let discovery_started = Arc::clone(&discovery_started);
        let release = Arc::clone(&release);
        let count = Arc::clone(&count);
        let arrived = Arc::clone(&arrived);
        tasks.push(tokio::spawn(async move {
            start.wait().await;
            arrived.fetch_add(1, Ordering::SeqCst);
            cache
                .get_or_discover(
                    key("123456789012", "timestream-write", "us-east-1"),
                    now,
                    || async move {
                        count.fetch_add(1, Ordering::SeqCst);
                        discovery_started.notify_one();
                        release.notified().await;
                        Ok((
                            Arc::<str>::from("https://shared.example"),
                            Duration::from_secs(60),
                        ))
                    },
                )
                .await
        }));
    }
    discovery_started.notified().await;
    for _ in 0..100 {
        if arrived.load(Ordering::SeqCst) == callers {
            break;
        }
        tokio::task::yield_now().await;
    }
    assert_eq!(arrived.load(Ordering::SeqCst), callers);
    assert_eq!(count.load(Ordering::SeqCst), 1);
    release.notify_one();
    for task in tasks {
        assert_eq!(task.await??.as_ref(), "https://shared.example");
    }
    Ok(())
}

#[tokio::test]
async fn different_keys_can_discover_at_the_same_time() -> Result<(), Box<dyn std::error::Error>> {
    use tokio::sync::Barrier;

    let cache = Arc::new(EndpointCache::default());
    let rendezvous = Arc::new(Barrier::new(2));
    let now = Instant::now();
    let mut tasks = Vec::new();
    for (service, url) in [
        ("timestream-write", "https://write.example"),
        ("timestream-query", "https://query.example"),
    ] {
        let cache = Arc::clone(&cache);
        let rendezvous = Arc::clone(&rendezvous);
        tasks.push(tokio::spawn(async move {
            cache
                .get_or_discover(
                    key("123456789012", service, "us-east-1"),
                    now,
                    || async move {
                        rendezvous.wait().await;
                        Ok((Arc::<str>::from(url), Duration::from_secs(60)))
                    },
                )
                .await
        }));
    }
    for task in tasks {
        task.await??;
    }
    Ok(())
}

#[tokio::test]
async fn cancelled_initialization_can_be_retried() -> Result<(), Box<dyn std::error::Error>> {
    use tokio::sync::Notify;

    let cache = Arc::new(EndpointCache::default());
    let started = Arc::new(Notify::new());
    let now = Instant::now();
    let task_cache = Arc::clone(&cache);
    let task_started = Arc::clone(&started);
    let first = tokio::spawn(async move {
        task_cache
            .get_or_discover(
                key("123456789012", "timestream-write", "us-east-1"),
                now,
                || async move {
                    task_started.notify_one();
                    std::future::pending::<Result<(Arc<str>, Duration), SweepError>>().await
                },
            )
            .await
    });
    started.notified().await;
    first.abort();
    let _ = first.await;
    let retry = cache
        .get_or_discover(
            key("123456789012", "timestream-write", "us-east-1"),
            now,
            || async {
                Ok((
                    Arc::<str>::from("https://retried.example"),
                    Duration::from_secs(60),
                ))
            },
        )
        .await?;
    assert_eq!(retry.as_ref(), "https://retried.example");
    Ok(())
}

#[tokio::test]
async fn failed_initialization_does_not_poison_the_entry() -> Result<(), Box<dyn std::error::Error>>
{
    let cache = EndpointCache::default();
    let now = Instant::now();
    let key = key("123456789012", "timestream-write", "us-east-1");
    assert!(
        cache
            .get_or_discover(key.clone(), now, || async {
                Err(SweepError::Operation("first discovery failed"))
            })
            .await
            .is_err()
    );
    let retry = cache
        .get_or_discover(key, now, || async {
            Ok((
                Arc::<str>::from("https://recovered.example"),
                Duration::from_secs(60),
            ))
        })
        .await?;
    assert_eq!(retry.as_ref(), "https://recovered.example");
    Ok(())
}

#[tokio::test]
async fn cache_cap_does_not_evict_active_initializers() -> Result<(), Box<dyn std::error::Error>> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::sync::Barrier;

    let cache = Arc::new(EndpointCache::default());
    let started = Arc::new(AtomicUsize::new(0));
    let gate = Arc::new(Barrier::new(MAX_LEASES));
    let now = Instant::now();
    let mut tasks = Vec::new();
    for index in 0..MAX_LEASES {
        let cache = Arc::clone(&cache);
        let started = Arc::clone(&started);
        let gate = Arc::clone(&gate);
        tasks.push(tokio::spawn(async move {
            let service = format!("service-{index}");
            cache
                .get_or_discover(
                    key("123456789012", &service, "us-east-1"),
                    now,
                    || async move {
                        started.fetch_add(1, Ordering::SeqCst);
                        gate.wait().await;
                        Ok((
                            Arc::<str>::from("https://active.example"),
                            Duration::from_secs(60),
                        ))
                    },
                )
                .await
        }));
    }
    tokio::time::timeout(Duration::from_secs(5), async {
        while started.load(Ordering::SeqCst) != MAX_LEASES {
            tokio::task::yield_now().await;
        }
    })
    .await?;
    let overflow = cache
        .get_or_discover(
            key("123456789012", "overflow", "us-east-1"),
            now,
            || async {
                Ok((
                    Arc::<str>::from("https://overflow.example"),
                    Duration::from_secs(60),
                ))
            },
        )
        .await?;
    assert_eq!(overflow.as_ref(), "https://overflow.example");
    assert_eq!(cache.0.lock().await.len(), MAX_LEASES);
    gate.wait().await;
    for task in tasks {
        task.await??;
    }
    Ok(())
}

#[tokio::test]
async fn full_cache_evicts_the_earliest_expiring_entry() -> Result<(), Box<dyn std::error::Error>> {
    let cache = EndpointCache::default();
    let now = Instant::now();
    for index in 0..MAX_LEASES {
        let service = format!("service-{index}");
        cache
            .get_or_discover(
                key("123456789012", &service, "us-east-1"),
                now,
                || async move {
                    Ok((
                        Arc::<str>::from("https://cached.example"),
                        Duration::from_secs(index as u64 + 1),
                    ))
                },
            )
            .await?;
    }
    cache
        .get_or_discover(
            key("123456789012", "overflow", "us-east-1"),
            now,
            || async {
                Ok((
                    Arc::<str>::from("https://new.example"),
                    Duration::from_secs(600),
                ))
            },
        )
        .await?;
    let cache = cache.0.lock().await;
    assert_eq!(cache.len(), MAX_LEASES);
    assert!(!cache.contains_key(&key("123456789012", "service-0", "us-east-1")));
    assert!(cache.contains_key(&key("123456789012", "service-1", "us-east-1")));
    Ok(())
}
#[test]
fn endpoint_leases_require_bounded_count_ttl_and_every_trusted_address()
-> Result<(), Box<dyn std::error::Error>> {
    use inventory_core::record::{FieldId, Key, Value};
    let endpoints = FieldId::new(1)?;
    let address = FieldId::new(2)?;
    let minutes = FieldId::new(3)?;
    let suffix = ".timestream.us-east-1.amazonaws.com";
    let item = |host: &str, ttl| {
        Value::Map(BTreeMap::from([
            (Key::Field(address), Value::Text(host.to_owned())),
            (Key::Field(minutes), Value::Int(ttl)),
        ]))
    };
    let response = |items| {
        Record::encode(&Value::Map(BTreeMap::from([(
            Key::Field(endpoints),
            Value::List(items),
        )])))
    };
    let valid = "ingest-cell1.timestream.us-east-1.amazonaws.com";
    let record = response(vec![item(valid, 60)])?;
    assert_eq!(
        lease(&record, &[endpoints], &[address], &[minutes], suffix)?,
        (format!("https://{valid}"), Duration::from_secs(3600))
    );
    for ttl in [-1, 0, 1441, i64::MAX] {
        let record = response(vec![item(valid, ttl)])?;
        assert!(lease(&record, &[endpoints], &[address], &[minutes], suffix).is_err());
    }
    for count in [0, 17] {
        let record = response((0..count).map(|_| item(valid, 60)).collect())?;
        assert!(lease(&record, &[endpoints], &[address], &[minutes], suffix).is_err());
    }
    let record = response(vec![item(valid, 60), item("evil.example", 60)])?;
    assert!(lease(&record, &[endpoints], &[address], &[minutes], suffix).is_err());
    Ok(())
}
