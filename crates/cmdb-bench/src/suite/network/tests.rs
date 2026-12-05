use std::collections::BTreeSet;
use std::path::PathBuf;

use super::*;
use crate::suite::check;

#[test]
fn matrix_has_distinct_meaningful_bounded_scenarios() -> SuiteResult {
    for (profile, expected) in [
        (Profile::Smoke, 10),
        (Profile::Standard, 210),
        (Profile::Full, 974),
        (Profile::Soak, 974),
    ] {
        let cases = cases(profile);
        let ids: BTreeSet<_> = cases.iter().map(|case| case.metadata().id).collect();
        check(cases.len() == expected, "unexpected network matrix size")?;
        check(ids.len() == cases.len(), "duplicated benchmark scenario")?;
        for case in cases {
            case.validate()?;
        }
    }
    Ok(())
}

#[test]
fn invalid_network_cases_fail_before_io() -> SuiteResult {
    let base = smoke_cases()
        .into_iter()
        .next()
        .ok_or("smoke matrix is empty")?;
    for invalid in [
        Case {
            concurrency: 0,
            ..base.clone()
        },
        Case {
            requests: MAX_REQUESTS.saturating_add(1),
            ..base.clone()
        },
        Case {
            origins: 0,
            ..base.clone()
        },
        Case {
            payload_bytes: MAX_PAYLOAD_BYTES.saturating_add(1),
            ..base.clone()
        },
        Case {
            connection_limit: 0,
            ..base.clone()
        },
        Case {
            protocol: Protocol::Https2,
            pool: Pool::Reconnect,
            ..base.clone()
        },
    ] {
        check(invalid.validate().is_err(), "invalid network case accepted")?;
    }
    Ok(())
}

#[test]
fn fixture_is_seeded_and_exact_size() {
    let first = server::payload(1_024, 1);
    assert_eq!(first.len(), 1_024);
    assert_eq!(first, server::payload(1_024, 1));
    assert_ne!(first, server::payload(1_024, 2));
    assert!(server::payload(0, 1).is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_transport_smoke_verifies_protocol_body_counts_and_pool_modes() -> SuiteResult {
    let directory = tempfile::tempdir()?;
    let context = RunContext {
        seed: 42,
        catalog: PathBuf::new(),
        postgres_admin: None,
        scratch: directory.path().into(),
    };
    for case in smoke_cases() {
        let observation = run(&case, &context)
            .await
            .map_err(|error| format!("{}: {error}", case.metadata().id))?;
        check(
            observation.operations == u64::try_from(case.requests)?,
            "observed operations must match requested count",
        )?;
        check(
            observation.latencies_ns.len() == case.requests,
            "each request must produce one latency sample",
        )?;
        check(
            observation.elapsed_ns > 0,
            "observed duration must be positive",
        )?;
        check(
            observation.checks > observation.operations,
            "each operation must have multiple conformance checks",
        )?;
        if case.pool == Pool::FreshClient {
            check(
                observation.counters.get("tls_full_handshakes") == Some(&observation.operations),
                "fresh TLS clients must perform one full handshake per request",
            )?;
        }
        if case.pool == Pool::Reconnect {
            check(
                observation
                    .counters
                    .get("tls_resumed_handshakes")
                    .is_some_and(|count| *count > 0),
                "reconnect smoke must observe TLS resumption",
            )?;
        }
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sequential_pool_reuse_and_small_connection_budget_complete() -> SuiteResult {
    let directory = tempfile::tempdir()?;
    let context = RunContext {
        seed: 7,
        catalog: PathBuf::new(),
        postgres_admin: None,
        scratch: directory.path().into(),
    };
    for protocol in [Protocol::Http1, Protocol::Https1, Protocol::Https2] {
        let warm = Case {
            protocol,
            pool: Pool::Warm,
            fault: Fault::None,
            concurrency: 1,
            requests: 16,
            payload_bytes: 65_536,
            response_delay_ms: 0,
            origins: 1,
            connection_limit: 1,
        };
        let observed = run(&warm, &context)
            .await
            .map_err(|error| format!("{}: {error}", warm.metadata().id))?;
        check(
            observed.counters.get("tcp_connections") == Some(&0),
            "sequential requests must reuse the single warm connection",
        )?;
        let pressure = Case {
            pool: Pool::Cold,
            concurrency: 8,
            origins: 4,
            payload_bytes: 1_024,
            response_delay_ms: 1,
            ..warm
        };
        let observed = run(&pressure, &context)
            .await
            .map_err(|error| format!("{}: {error}", pressure.metadata().id))?;
        check(observed.operations == 16, "small budget lost requests")?;
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn connection_budget_controls_separate_reuse_and_origin_eviction() -> SuiteResult {
    let directory = tempfile::tempdir()?;
    let context = RunContext {
        seed: 7,
        catalog: PathBuf::new(),
        postgres_admin: None,
        scratch: directory.path().into(),
    };
    for (concurrency, origins, connection_limit) in [(1, 4, 1), (8, 1, 1), (8, 4, 4)] {
        let case = Case {
            protocol: Protocol::Http1,
            pool: Pool::Cold,
            fault: Fault::None,
            concurrency,
            requests: 16,
            payload_bytes: 1_024,
            response_delay_ms: 1,
            origins,
            connection_limit,
        };
        let observed = run(&case, &context)
            .await
            .map_err(|error| format!("{}: {error}", case.metadata().id))?;
        check(observed.operations == 16, "budget control lost requests")?;
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn http2_origin_pool_rotation_preserves_requests_under_socket_pressure() -> SuiteResult {
    let directory = tempfile::tempdir()?;
    let context = RunContext {
        seed: 7,
        catalog: PathBuf::new(),
        postgres_admin: None,
        scratch: directory.path().into(),
    };
    // These exact full-matrix cases exposed a stale shared HTTP/2 sender
    // after idle eviction. Repeat the real workload to vary task interleaving;
    // each execution still requires all 256 distinct responses without retry.
    for concurrency in [32, 64] {
        let case = Case {
            protocol: Protocol::Https2,
            pool: Pool::Cold,
            fault: Fault::None,
            concurrency,
            requests: 256,
            payload_bytes: 1_024,
            response_delay_ms: 5,
            origins: 16,
            connection_limit: 8,
        };
        for repetition in 0..8 {
            let observed = run(&case, &context).await.map_err(|error| {
                format!("{} repetition {repetition}: {error}", case.metadata().id)
            })?;
            check(observed.operations == 256, "pool rotation lost requests")?;
        }
    }
    Ok(())
}
