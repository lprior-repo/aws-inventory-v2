//! Real loopback requests through the production Tokio/Hyper/Rustls transport.
//!
//! This is a finite, closed-loop workload. Per-request latency starts when a
//! concurrency slot admits the request; batch wall time includes all waiting.
//! The peer shares the worker process and CPU budget with the client. The suite
//! does not claim to compare runtimes, emulate WAN RTT, or exercise SDK retries.

mod client;
mod server;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::time::Instant;

use serde::{Deserialize, Serialize};

use super::{CaseMetadata, Observation, Profile, RunContext, SuiteResult};

const MAX_REQUESTS: usize = 8_192;
const MAX_CONCURRENCY: usize = 128;
const MAX_ORIGINS: usize = 16;
const MAX_PAYLOAD_BYTES: usize = 65_536;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Protocol {
    Http1,
    Https1,
    Https2,
}

impl Protocol {
    fn name(self) -> &'static str {
        match self {
            Self::Http1 => "http1",
            Self::Https1 => "https1",
            Self::Https2 => "https2",
        }
    }

    fn tls(self) -> bool {
        self != Self::Http1
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Pool {
    Warm,
    Cold,
    FreshClient,
    Reconnect,
}

impl Pool {
    fn name(self) -> &'static str {
        match self {
            Self::Warm => "warm",
            Self::Cold => "cold",
            Self::FreshClient => "fresh_client",
            Self::Reconnect => "reconnect",
        }
    }

    fn preflight(self) -> bool {
        matches!(self, Self::Warm | Self::Reconnect)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Fault {
    None,
    Throttle429,
    Unavailable503,
}

impl Fault {
    fn name(self) -> &'static str {
        match self {
            Self::None => "ok",
            Self::Throttle429 => "429",
            Self::Unavailable503 => "503",
        }
    }

    fn status(self, request: usize) -> u16 {
        if request.is_multiple_of(4) {
            match self {
                Self::None => 200,
                Self::Throttle429 => 429,
                Self::Unavailable503 => 503,
            }
        } else {
            200
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Case {
    pub protocol: Protocol,
    pub pool: Pool,
    pub fault: Fault,
    pub concurrency: usize,
    pub requests: usize,
    pub payload_bytes: usize,
    pub response_delay_ms: u64,
    pub origins: usize,
    pub connection_limit: usize,
}

impl Case {
    pub(super) fn metadata(&self) -> CaseMetadata {
        CaseMetadata {
            id: format!(
                "network/v1/{}/{}/{}/c{}/n{}/b{}/d{}/o{}/cap{}",
                self.protocol.name(), self.pool.name(), self.fault.name(),
                self.concurrency, self.requests, self.payload_bytes,
                self.response_delay_ms, self.origins, self.connection_limit,
            ),
            family: "network".into(),
            description: format!(
                "Production Tokio/Hyper/Rustls connector, {}, {} pool, {} responses; \
                 TLS 1.3 when encrypted; closed-loop loopback peer with a configured response delay, no SDK retry",
                self.protocol.name(), self.pool.name(), self.fault.name(),
            ),
            timing_boundary: match self.pool {
                Pool::Cold => "Fresh client construction through all response bodies and integrity checks; peer/fixtures/requests prepared outside timer",
                Pool::FreshClient => "Fresh client and connection per request through all response bodies and integrity checks; peer/fixtures/requests prepared outside timer",
                Pool::Warm => "After preflight through all response bodies and integrity checks; pool may expand; per-request latency starts at admission and ends at body EOF",
                Pool::Reconnect => "After preflight through fresh HTTP/1 connections and complete bodies with integrity checks; TLS resumption permitted and counted, never assumed",
            }.into(),
            unit: "requests".into(),
        }
    }

    fn validate(&self) -> SuiteResult {
        if !(1..=MAX_REQUESTS).contains(&self.requests)
            || !(1..=MAX_CONCURRENCY).contains(&self.concurrency)
            || !(1..=MAX_ORIGINS).contains(&self.origins)
            || self.requests < self.origins.max(self.concurrency)
            || self.payload_bytes > MAX_PAYLOAD_BYTES
            || self.response_delay_ms > 25
            || !(1..=256).contains(&self.connection_limit)
            || (self.pool == Pool::Reconnect && self.protocol == Protocol::Https2)
        {
            return Err("invalid or unbounded network scenario".into());
        }
        Ok(())
    }

    fn preflight_requests(&self) -> usize {
        if self.pool.preflight() {
            self.origins.max(self.concurrency)
        } else {
            0
        }
    }
}

pub(super) fn cases(profile: Profile) -> Vec<Case> {
    if profile == Profile::Smoke {
        return smoke_cases();
    }
    let extensive = matches!(profile, Profile::Full | Profile::Soak);
    let concurrencies: &[usize] = if extensive {
        &[1, 8, 32, 64, 128]
    } else {
        &[1, 8, 32]
    };
    let payloads: &[usize] = if extensive {
        &[0, 1_024, 65_536]
    } else {
        &[1_024, 65_536]
    };
    let delays: &[u64] = if extensive { &[0, 5, 25] } else { &[0, 5] };
    let origins: &[usize] = if extensive { &[1, 4, 16] } else { &[1, 4] };
    let requests = if profile == Profile::Soak {
        MAX_REQUESTS
    } else {
        256
    };
    let mut cases = Vec::new();
    for protocol in [Protocol::Http1, Protocol::Https1, Protocol::Https2] {
        for &concurrency in concurrencies {
            for &payload_bytes in payloads {
                for &origin_count in origins {
                    for &response_delay_ms in delays {
                        for pool in [Pool::Warm, Pool::Cold] {
                            cases.push(Case {
                                protocol,
                                pool,
                                fault: Fault::None,
                                concurrency,
                                requests,
                                payload_bytes,
                                response_delay_ms,
                                origins: origin_count,
                                connection_limit: 256,
                            });
                        }
                    }
                }
            }
            add_connection_cases(&mut cases, protocol, concurrency, requests);
            add_error_cases(&mut cases, protocol, concurrency, requests);
        }
    }
    if extensive {
        add_pressure_cases(&mut cases, requests);
    }
    cases
}

fn add_connection_cases(
    cases: &mut Vec<Case>,
    protocol: Protocol,
    concurrency: usize,
    requests: usize,
) {
    for pool in [Pool::FreshClient, Pool::Reconnect] {
        if pool == Pool::Reconnect && protocol == Protocol::Https2 {
            continue;
        }
        for origins in [1, 4] {
            cases.push(Case {
                protocol,
                pool,
                fault: Fault::None,
                concurrency,
                requests,
                payload_bytes: 1_024,
                response_delay_ms: 0,
                origins,
                connection_limit: 256,
            });
        }
    }
}

fn add_error_cases(cases: &mut Vec<Case>, protocol: Protocol, concurrency: usize, requests: usize) {
    for fault in [Fault::Throttle429, Fault::Unavailable503] {
        for origins in [1, 4] {
            cases.push(Case {
                protocol,
                pool: Pool::Warm,
                fault,
                concurrency,
                requests,
                payload_bytes: 1_024,
                response_delay_ms: 0,
                origins,
                connection_limit: 256,
            });
        }
    }
}

fn add_pressure_cases(cases: &mut Vec<Case>, requests: usize) {
    for protocol in [Protocol::Http1, Protocol::Https1, Protocol::Https2] {
        for concurrency in [32, 64, 128] {
            for connection_limit in [1, 8, 16] {
                for origins in [1, 16] {
                    cases.push(Case {
                        protocol,
                        pool: Pool::Cold,
                        fault: Fault::None,
                        concurrency,
                        requests,
                        payload_bytes: 1_024,
                        response_delay_ms: 5,
                        origins,
                        connection_limit,
                    });
                }
            }
        }
    }
}

fn smoke_cases() -> Vec<Case> {
    let mut cases = Vec::new();
    for protocol in [Protocol::Http1, Protocol::Https1, Protocol::Https2] {
        for pool in [Pool::Warm, Pool::Cold] {
            cases.push(Case {
                protocol,
                pool,
                fault: Fault::None,
                concurrency: 8,
                requests: 32,
                payload_bytes: 1_024,
                response_delay_ms: 0,
                origins: 2,
                connection_limit: 16,
            });
        }
    }
    for pool in [Pool::FreshClient, Pool::Reconnect] {
        cases.push(Case {
            protocol: Protocol::Https1,
            pool,
            fault: Fault::None,
            concurrency: 1,
            requests: 8,
            payload_bytes: 1_024,
            response_delay_ms: 0,
            origins: 1,
            connection_limit: 16,
        });
    }
    for fault in [Fault::Throttle429, Fault::Unavailable503] {
        cases.push(Case {
            protocol: Protocol::Https2,
            pool: Pool::Warm,
            fault,
            concurrency: 8,
            requests: 32,
            payload_bytes: 0,
            response_delay_ms: 0,
            origins: 1,
            connection_limit: 16,
        });
    }
    cases
}

#[tracing::instrument(skip_all, fields(protocol = case.protocol.name(), pool = case.pool.name()))]
pub(super) async fn run(case: &Case, context: &RunContext) -> SuiteResult<Observation> {
    case.validate()?;
    let payload = server::payload(case.payload_bytes, context.seed);
    let mut peer = server::Peer::start(case, payload.clone()).await?;
    let measured = measure(case, &peer, payload).await.map_err(|error| {
        let detailed: Box<dyn std::error::Error + Send + Sync> =
            format!("{error:?}; loopback peer: {:?}", peer.snapshot()).into();
        detailed
    });
    let stopped = peer.stop().await;
    match (measured, stopped) {
        (Ok(result), Ok(())) => Ok(result),
        (Err(error), Ok(())) | (Ok(_), Err(error)) => Err(error),
        (Err(error), Err(cleanup)) => Err(format!("{error}; peer cleanup: {cleanup}").into()),
    }
}

async fn measure(
    case: &Case,
    peer: &server::Peer,
    payload: bytes::Bytes,
) -> SuiteResult<Observation> {
    let factory = client::Factory::new(case, peer.ca_pem())?;
    let requests = client::requests(peer.addresses(), case, false)?;
    let mut connector = None;
    if case.pool.preflight() {
        let ready = factory.build()?;
        client::execute(
            client::requests(peer.addresses(), case, true)?,
            case,
            &factory,
            Some(&ready),
            &payload,
        )
        .await?;
        connector = Some(ready);
    }
    let before = peer.snapshot();
    let started = Instant::now();
    if case.pool == Pool::Cold {
        connector = Some(factory.build()?);
    }
    let samples = client::execute(requests, case, &factory, connector.as_ref(), &payload).await?;
    let elapsed_ns = u64::try_from(started.elapsed().as_nanos())?;
    let after = peer.snapshot();
    let operations = u64::try_from(case.requests)?;
    let bytes = operations
        .checked_mul(u64::try_from(case.payload_bytes)?)
        .ok_or("network byte counter overflow")?;
    let mut counters = BTreeMap::new();
    after.record_delta(&before, &mut counters)?;
    counters.insert(
        "preflight_requests".into(),
        u64::try_from(case.preflight_requests())?,
    );
    counters.insert("preflight_connections".into(), before.connections);
    counters.insert("response_delay_ms".into(), case.response_delay_ms);
    counters.insert(
        "connection_limit".into(),
        u64::try_from(case.connection_limit)?,
    );
    counters.insert("sdk_retries".into(), 0);
    let expected_errors = (0..case.requests)
        .filter(|id| case.fault.status(*id) != 200)
        .count();
    let actual_requests = after
        .requests
        .checked_sub(before.requests)
        .ok_or("peer counter moved backwards")?;
    let actual_errors = after
        .errors
        .checked_sub(before.errors)
        .ok_or("peer counter moved backwards")?;
    if actual_requests != operations || actual_errors != u64::try_from(expected_errors)? {
        return Err("loopback peer request/error counts do not match the exact workload".into());
    }
    validate_connection_mode(case, &counters, operations)?;
    Ok(Observation {
        elapsed_ns,
        operations,
        bytes,
        checks: operations
            .checked_mul(4)
            .and_then(|n| n.checked_add(4))
            .ok_or("check counter overflow")?,
        latencies_ns: samples,
        counters,
    })
}

fn validate_connection_mode(
    case: &Case,
    counters: &BTreeMap<String, u64>,
    operations: u64,
) -> SuiteResult {
    let connections = counters
        .get("tcp_connections")
        .copied()
        .ok_or("connection count missing")?;
    if matches!(case.pool, Pool::FreshClient | Pool::Reconnect) && connections != operations {
        return Err(
            "fresh connection scenario did not establish exactly one connection per request".into(),
        );
    }
    // With spare socket capacity Hyper may race a fresh connection against an
    // asynchronous pool return. Warm means preflight completed, not that such
    // expansion is forbidden. A one-socket sequential pool must reuse it.
    if case.pool == Pool::Warm
        && case.concurrency == 1
        && case.origins == 1
        && case.connection_limit == 1
        && connections != 0
    {
        return Err("sequential warm scenario unexpectedly opened another connection".into());
    }
    if case.pool != Pool::Reconnect && counters.get("tls_resumed_handshakes") != Some(&0) {
        return Err("TLS resumption occurred in a scenario requiring full handshakes".into());
    }
    Ok(())
}
