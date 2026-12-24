use std::net::SocketAddr;
use std::time::{Duration, Instant};

use aws_smithy_runtime_api::client::{
    http::{HttpClient, HttpConnector, HttpConnectorSettings, SharedHttpConnector},
    orchestrator::HttpRequest,
    runtime_components::{RuntimeComponents, RuntimeComponentsBuilder},
};
use bytes::Bytes;
use futures_util::{StreamExt, TryStreamExt, stream};
use http_body_util::{BodyExt, Limited};
use inventory_sdk_runtime::{HttpClientOptions, shared_http_client};

use super::{Case, Pool, Protocol, SuiteResult};

pub(super) struct Factory {
    options: HttpClientOptions,
    components: RuntimeComponents,
    settings: HttpConnectorSettings,
}

impl Factory {
    pub(super) fn new(case: &Case, ca_pem: Option<&[u8]>) -> SuiteResult<Self> {
        // The raw connector requires Smithy components but does not consult
        // orchestrator/auth/retry providers. Prepare fixture plumbing outside
        // every timed client-construction path.
        let components = RuntimeComponentsBuilder::for_tests()
            .with_time_source(Some(aws_smithy_async::time::SystemTimeSource::new()))
            .build()?;
        Ok(Self {
            options: HttpClientOptions {
                native_roots: false,
                extra_ca_pem: ca_pem.map(<[u8]>::to_vec),
                max_connections: Some(case.connection_limit),
                max_idle_per_host: super::MAX_CONCURRENCY,
                connect_timeout: Duration::from_secs(10),
                ..HttpClientOptions::default()
            },
            components,
            settings: HttpConnectorSettings::builder().build(),
        })
    }

    pub(super) fn build(&self) -> SuiteResult<SharedHttpConnector> {
        let client = shared_http_client(self.options.clone())?;
        Ok(client.http_connector(&self.settings, &self.components))
    }
}

pub(super) struct Request {
    request: HttpRequest,
    status: u16,
    id: String,
}

pub(super) fn requests(
    addresses: &[SocketAddr],
    case: &Case,
    warmup: bool,
) -> SuiteResult<Vec<Request>> {
    let count = if warmup {
        case.preflight_requests()
    } else {
        case.requests
    };
    let mut requests = Vec::new();
    requests.try_reserve_exact(count)?;
    let scheme = if case.protocol.tls() { "https" } else { "http" };
    let phase = if warmup { "warmup" } else { "measure" };
    for id in 0..count {
        let origin = id.checked_rem(addresses.len()).ok_or("empty origin set")?;
        let address = addresses.get(origin).ok_or("origin index out of bounds")?;
        requests.push(Request {
            request: HttpRequest::get(format!("{scheme}://{address}/{phase}/{id}"))?,
            status: if warmup { 200 } else { case.fault.status(id) },
            id: id.to_string(),
        });
    }
    Ok(requests)
}

pub(super) async fn execute(
    requests: Vec<Request>,
    case: &Case,
    factory: &Factory,
    connector: Option<&SharedHttpConnector>,
    payload: &Bytes,
) -> SuiteResult<Vec<u64>> {
    let mut latencies = Vec::new();
    latencies.try_reserve_exact(requests.len())?;
    stream::iter(requests)
        .map(|request| send(request, case, factory, connector, payload))
        .buffer_unordered(case.concurrency)
        .try_fold(latencies, |mut latencies, latency| async move {
            latencies.push(latency);
            Ok(latencies)
        })
        .await
}

async fn send(
    request: Request,
    case: &Case,
    factory: &Factory,
    connector: Option<&SharedHttpConnector>,
    payload: &Bytes,
) -> SuiteResult<u64> {
    send_timed(
        request,
        case,
        factory,
        connector,
        payload,
        async |received, status, id, protocol, payload| {
            validate(received, status, id, protocol, payload)
        },
    )
    .await
}

// The timed window spans connection acquisition, the full response body, and
// every conformance check, so validation cost is charged to latency exactly as
// the declared timing boundary requires.
async fn send_timed(
    request: Request,
    case: &Case,
    factory: &Factory,
    connector: Option<&SharedHttpConnector>,
    payload: &Bytes,
    verify: impl AsyncFnOnce(Received, u16, &str, Protocol, &Bytes) -> SuiteResult,
) -> SuiteResult<u64> {
    let started = Instant::now();
    let fresh;
    let connector = if case.pool == Pool::FreshClient {
        fresh = factory.build()?;
        &fresh
    } else {
        connector.ok_or("network client was not initialized")?
    };
    let received =
        tokio::time::timeout(Duration::from_secs(30), receive(connector, request.request))
            .await??;
    verify(received, request.status, &request.id, case.protocol, payload).await?;
    Ok(u64::try_from(started.elapsed().as_nanos())?)
}

struct Received {
    status: u16,
    version: Option<http::Version>,
    request_id: Option<String>,
    body: Bytes,
}

async fn receive(connector: &SharedHttpConnector, request: HttpRequest) -> SuiteResult<Received> {
    let mut response = connector.call(request).await?;
    let status = response.status().as_u16();
    let version = response.extension::<http::Version>().copied();
    let request_id = response
        .headers()
        .get("x-benchmark-request-id")
        .map(str::to_owned);
    let body = Limited::new(response.take_body(), super::MAX_PAYLOAD_BYTES)
        .collect()
        .await?
        .to_bytes();
    Ok(Received {
        status,
        version,
        request_id,
        body,
    })
}

fn validate(
    received: Received,
    status: u16,
    id: &str,
    protocol: Protocol,
    payload: &Bytes,
) -> SuiteResult {
    let version = match protocol {
        Protocol::Http1 | Protocol::Https1 => http::Version::HTTP_11,
        Protocol::Https2 => http::Version::HTTP_2,
    };
    if received.status != status {
        return Err(format!(
            "unexpected HTTP status: expected {status}, received {}",
            received.status
        )
        .into());
    }
    if received.version != Some(version) {
        return Err(format!(
            "unexpected HTTP version: expected {version:?}, received {:?}",
            received.version
        )
        .into());
    }
    if received.request_id.as_deref() != Some(id) {
        return Err("response request ID does not match the dispatched request".into());
    }
    if received.body != *payload {
        return Err("response body differs from the complete deterministic fixture".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::Fault;

    fn response() -> Received {
        Received {
            status: 200,
            version: Some(http::Version::HTTP_11),
            request_id: Some("7".into()),
            body: Bytes::from_static(b"abc"),
        }
    }

    #[test]
    fn validator_rejects_incomplete_or_wrong_work() -> SuiteResult {
        let payload = Bytes::from_static(b"abc");
        validate(response(), 200, "7", Protocol::Http1, &payload)?;
        let bad_responses = [
            Received {
                status: 503,
                ..response()
            },
            Received {
                version: Some(http::Version::HTTP_2),
                ..response()
            },
            Received {
                version: None,
                ..response()
            },
            Received {
                request_id: Some("8".into()),
                ..response()
            },
            Received {
                body: Bytes::from_static(b"ab"),
                ..response()
            },
            Received {
                body: Bytes::from_static(b"abd"),
                ..response()
            },
        ];
        for received in bad_responses {
            crate::suite::check(
                validate(received, 200, "7", Protocol::Http1, &payload).is_err(),
                "malformed network response passed conformance checks",
            )?;
        }
        validate(
            Received {
                status: 429,
                ..response()
            },
            429,
            "7",
            Protocol::Http1,
            &payload,
        )?;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn latency_boundary_includes_response_validation() -> SuiteResult {
        let case = Case {
            protocol: Protocol::Http1,
            pool: Pool::Warm,
            fault: Fault::None,
            concurrency: 1,
            requests: 1,
            payload_bytes: 1_024,
            response_delay_ms: 0,
            origins: 1,
            connection_limit: 1,
        };
        let payload = crate::suite::network::server::payload(case.payload_bytes, 11);
        let mut peer = crate::suite::network::server::Peer::start(&case, payload.clone()).await?;
        let factory = Factory::new(&case, peer.ca_pem())?;
        let connector = factory.build()?;
        let address = peer
            .addresses()
            .first()
            .ok_or("loopback peer bound no address")?;
        let request = requests(std::slice::from_ref(address), &case, false)?
            .into_iter()
            .next()
            .ok_or("no measured request built")?;
        let latency = send_timed(
            request,
            &case,
            &factory,
            Some(&connector),
            &payload,
            async |received, status, id, protocol, payload| {
                tokio::time::sleep(Duration::from_millis(40)).await;
                validate(received, status, id, protocol, payload)
            },
        )
        .await?;
        peer.stop().await?;
        crate::suite::check(
            latency >= 40_000_000,
            "latency must include the validation delay",
        )?;
        Ok(())
    }
}
