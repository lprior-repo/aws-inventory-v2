use super::*;
use rustls_pki_types::{CertificateDer, ServerName, pem::PemObject};
use std::{
    error::Error,
    future::Future,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};
use tokio_rustls::{
    TlsConnector,
    rustls::{ClientConfig, RootCertStore},
};
type TestResult<T = ()> = Result<T, Box<dyn Error>>;
const REQUEST: &[u8] = b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n";
const RESPONSE: &[u8] =
    b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\nConnection: close\r\n\r\ncountedbody";
const HOME_RESPONSE: &[u8] =
    b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\nConnection: close\r\n\r\nhomebody---";
const WEST_RESPONSE: &[u8] =
    b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\nConnection: close\r\n\r\nwestbody---";
struct Upstream {
    endpoint: String,
    ca: PathBuf,
    count: Arc<AtomicU64>,
    cancel: CancellationToken,
    owner: Option<JoinHandle<crate::error::BenchResult>>,
}
impl Upstream {
    async fn start(work: &Path) -> TestResult<Self> {
        Self::start_with_response(work, RESPONSE).await
    }

    async fn start_with_response(work: &Path, response: &'static [u8]) -> TestResult<Self> {
        tokio::fs::create_dir(work).await?;
        let acceptor = transport::certificate(work).await?;
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let endpoint = format!("https://{}", listener.local_addr()?);
        let count = Arc::new(AtomicU64::new(0));
        let cancel = CancellationToken::new();
        let owner = tokio::spawn(upstream(
            listener,
            acceptor,
            response,
            count.clone(),
            cancel.clone(),
        ));
        Ok(Self {
            endpoint,
            ca: work.join("proxy-ca.pem"),
            count,
            cancel,
            owner: Some(owner),
        })
    }
    async fn finish(mut self) -> TestResult {
        self.cancel.cancel();
        self.owner.take().ok_or("upstream owner missing")?.await??;
        Ok(())
    }
}
impl Drop for Upstream {
    fn drop(&mut self) {
        self.cancel.cancel();
        if let Some(owner) = &self.owner {
            owner.abort();
        }
    }
}
async fn upstream(
    listener: TcpListener,
    acceptor: tokio_rustls::TlsAcceptor,
    response: &'static [u8],
    count: Arc<AtomicU64>,
    cancel: CancellationToken,
) -> crate::error::BenchResult {
    let incoming = stream::try_unfold(
        (listener, cancel),
        |(inner_listener, inner_cancel)| async move {
            tokio::select! {
                () = inner_cancel.cancelled() => Ok(None),
                accepted = inner_listener.accept() => {
                    let (socket, _) = accepted.map_err(text)?;
                    Ok::<_, crate::error::BenchError>(Some((socket, (inner_listener, inner_cancel))))
                }
            }
        },
    );
    incoming
        .take(64)
        .map_ok(|socket| respond(socket, acceptor.clone(), response, count.clone()))
        .try_buffer_unordered(8)
        .try_collect::<()>()
        .await
}
async fn respond(
    socket: TcpStream,
    acceptor: tokio_rustls::TlsAcceptor,
    response: &'static [u8],
    count: Arc<AtomicU64>,
) -> crate::error::BenchResult {
    let mut resolved_socket = acceptor.accept(socket).await.map_err(text)?;
    let mut bytes = vec![0; REQUEST.len()];
    resolved_socket.read_exact(&mut bytes).await.map_err(text)?;
    if bytes != REQUEST {
        return Err("upstream request was changed".into());
    }
    count.fetch_add(1, Ordering::Relaxed);
    resolved_socket.write_all(response).await.map_err(text)?;
    resolved_socket.shutdown().await.map_err(text)
}
async fn within<T, E>(future: impl Future<Output = Result<T, E>>) -> TestResult<T>
where
    E: Into<Box<dyn Error>>,
{
    tokio::select! {
        result = future => result.map_err(Into::into),
        () = stream::iter(0..1_000_000).for_each(|_| async { tokio::task::yield_now().await }) => Err("bounded I/O poll budget exhausted".into()),
    }
}
async fn validate_regional_route_file(
    fronts: &[Front],
    upstreams: &[RegionUpstream],
    path: &Path,
) -> crate::error::BenchResult {
    let contents = tokio::fs::read_to_string(path).await.map_err(text)?;
    let mut lines = contents.lines();
    if lines.next() != Some("home\tus-east-1") || fronts.len() != upstreams.len() {
        return Err("regional route file header or route count differs".into());
    }
    for (upstream, front) in upstreams.iter().zip(fronts) {
        let line = lines.next().ok_or("regional route row is missing")?;
        let mut fields = line.split('\t');
        let (Some(region), Some(endpoint), Some(ca), Some(credentials)) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            return Err("regional route row has the wrong field count".into());
        };
        if fields.next().is_some()
            || region != upstream.region.as_str()
            || endpoint != front.endpoint()
            || ca != front.ca_bundle().to_string_lossy().as_ref()
            || !Path::new(ca).is_file()
            || !Path::new(credentials).is_file()
            || tokio::fs::read(credentials).await.map_err(text)?
                != tokio::fs::read(&upstream.credentials).await.map_err(text)?
        {
            return Err("regional route file does not bind its route assets".into());
        }
    }
    if lines.next().is_some() {
        return Err("regional route file contains extra routes".into());
    }
    Ok(())
}

async fn regional_collection_traffic(
    fronts: &[Front],
) -> crate::error::BenchResult<Vec<series::Sample>> {
    if fronts.len() != 2 {
        return Err("regional collection must expose both routes".into());
    }
    let home_observer = fronts
        .first()
        .ok_or("home observer missing")?
        .snapshot_handle();
    let west_observer = fronts
        .get(1)
        .ok_or("west observer missing")?
        .snapshot_handle();
    let observers = vec![home_observer.clone(), west_observer.clone()];
    let cancel = CancellationToken::new();
    let traffic = async {
        let home = fronts.first().ok_or("home route missing")?;
        let west = fronts.get(1).ok_or("west route missing")?;
        assert_eq!(within(exchange(home)).await.map_err(text)?, HOME_RESPONSE);
        let throttled = within(exchange(west)).await.map_err(text)?;
        if !String::from_utf8(throttled)
            .map_err(text)?
            .contains("ThrottlingException")
        {
            return Err("regional shared quota did not throttle the second request".into());
        }
        tokio::time::advance(Duration::from_secs(1)).await;
        assert_eq!(within(exchange(west)).await.map_err(text)?, WEST_RESPONSE);
        Ok::<_, crate::error::BenchError>(())
    };
    let collect = async {
        let result = traffic.await;
        cancel.cancel();
        result
    };
    let (result, samples) = tokio::join!(collect, record_all(observers, cancel.clone()));
    result?;
    let resolved_samples = samples?;
    let home_snapshot = home_observer.snapshot().map_err(text)?;
    let west_snapshot = west_observer.snapshot().map_err(text)?;
    if home_snapshot.counters.requests != 1
        || west_snapshot.counters.requests != 2
        || home_snapshot.counters.rate_limited != 0
        || west_snapshot.counters.rate_limited != 1
    {
        return Err("regional front observer counters differ from interleaved traffic".into());
    }
    Ok(resolved_samples)
}
#[tokio::test(start_paused = true)]
async fn regional_collection_builds_per_region_fronts_with_one_shared_quota() -> TestResult {
    let directory = tempfile::tempdir()?;
    let home = within(Upstream::start_with_response(
        &directory.path().join("home-upstream"),
        HOME_RESPONSE,
    ))
    .await?;
    let west = within(Upstream::start_with_response(
        &directory.path().join("west-upstream"),
        WEST_RESPONSE,
    ))
    .await?;
    let home_credentials = directory.path().join("home-credentials");
    let west_credentials = directory.path().join("west-credentials");
    let home_credential_text =
        b"[default]\naws_access_key_id = home-emulator\naws_secret_access_key = home-secret\n";
    let west_credential_text =
        b"[default]\naws_access_key_id = west-emulator\naws_secret_access_key = west-secret\n";
    let home_ca = home.ca.clone();
    let west_ca = west.ca.clone();
    tokio::fs::write(&home_credentials, home_credential_text).await?;
    tokio::fs::write(&west_credentials, west_credential_text).await?;
    let upstreams = [
        RegionUpstream {
            region: "us-east-1".into(),
            endpoint: home.endpoint.clone(),
            ca: home_ca.clone(),
            credentials: home_credentials,
        },
        RegionUpstream {
            region: "us-west-2".into(),
            endpoint: west.endpoint.clone(),
            ca: west_ca.clone(),
            credentials: west_credentials,
        },
    ];
    let work = directory.path().join("regional-proxy");
    let upstreams_for_operation = upstreams.clone();
    let result = within(collect_regional(
        &upstreams,
        "us-east-1",
        ProxySpec {
            latency_ms: 0,
            rps: 1,
        },
        &work,
        async |fronts, route_file| {
            validate_regional_route_file(fronts, &upstreams_for_operation, route_file).await?;
            let samples = regional_collection_traffic(fronts).await?;
            if samples.first() != Some(&(0, 0, 0))
                || samples.last().map(|sample| (sample.1, sample.2)) != Some((3, 1))
            {
                return Err("regional proxy did not report its shared request window".into());
            }
            Ok(())
        },
    ))
    .await;
    let home_count = home.count.clone();
    let west_count = west.count.clone();
    let home_stopped = within(home.finish()).await;
    let west_stopped = within(west.finish()).await;
    result?;
    home_stopped?;
    west_stopped?;
    assert_eq!(home_count.load(Ordering::Relaxed), 1);
    assert_eq!(west_count.load(Ordering::Relaxed), 1);
    let routes = tokio::fs::read_to_string(work.join("regional-emulators.tsv")).await?;
    assert!(routes.contains("home\tus-east-1\n"));
    for upstream in &upstreams {
        let copied = work.join(&upstream.region).join("emulator-credentials");
        let expected_credentials = if upstream.region == "us-east-1" {
            home_credential_text.as_slice()
        } else {
            west_credential_text.as_slice()
        };
        assert_eq!(tokio::fs::read(copied).await?, expected_credentials);
    }
    assert!(home_ca.is_file());
    assert!(west_ca.is_file());
    Ok(())
}
async fn exchange(front: &Front) -> TestResult<Vec<u8>> {
    let pem = tokio::fs::read(front.ca_bundle()).await?;
    let certificate = CertificateDer::from_pem_slice(&pem)?;
    let mut roots = RootCertStore::empty();
    roots.add(certificate)?;
    let mut config = ClientConfig::builder_with_provider(Arc::new(
        tokio_rustls::rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()?
    .with_root_certificates(roots)
    .with_no_client_auth();
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    let connector = TlsConnector::from(Arc::new(config));
    let address = front
        .endpoint()
        .strip_prefix("https://")
        .ok_or("HTTPS endpoint missing")?;
    let tcp = TcpStream::connect(address).await?;
    let mut socket = connector
        .connect(ServerName::try_from("127.0.0.1")?, tcp)
        .await?;
    if socket.get_ref().1.alpn_protocol() != Some(&b"http/1.1"[..]) {
        return Err("proxy did not negotiate HTTP/1.1 by default".into());
    }
    socket.write_all(REQUEST).await?;
    let mut bytes = Vec::new();
    (&mut socket).take(65_536).read_to_end(&mut bytes).await?;
    socket.shutdown().await?;
    Ok(bytes)
}

#[tokio::test(start_paused = true)]
async fn bad_tls_connection_does_not_stop_later_round_trip_or_shutdown() -> TestResult {
    let directory = tempfile::tempdir()?;
    assert_eq!(super::seed_header(), "0xb5045020");
    let upstream = within(Upstream::start(&directory.path().join("upstream"))).await?;
    let front = within(Front::start(
        &upstream.endpoint,
        &upstream.ca,
        ProxySpec {
            latency_ms: 0,
            rps: 2,
        },
        directory.path(),
    ))
    .await?;
    let result = within(async {
        let address = front
            .endpoint()
            .strip_prefix("https://")
            .ok_or("endpoint")?;
        let mut bad = TcpStream::connect(address).await?;
        bad.write_all(b"not a TLS handshake").await?;
        bad.shutdown().await?;
        let body = exchange(&front).await?;
        assert_eq!(body, RESPONSE);
        assert_eq!(upstream.count.load(Ordering::Relaxed), 1);
        Ok::<_, Box<dyn Error>>(())
    })
    .await;
    let drained = within(front.shutdown()).await;
    let stopped = within(upstream.finish()).await;
    result?;
    assert_eq!(drained?.connection_failures, 1);
    stopped?;
    Ok(())
}
#[tokio::test(start_paused = true)]
async fn two_live_fronts_share_one_quota_after_one_front_drains() -> TestResult {
    let directory = tempfile::tempdir()?;
    let upstream = within(Upstream::start(&directory.path().join("upstream"))).await?;
    let admission = inventory_harness::proxy::SharedAdmission::new();
    let spec = ProxySpec {
        latency_ms: 0,
        rps: 2,
    };
    let first = within(Front::start_shared(
        &upstream.endpoint,
        &upstream.ca,
        spec,
        &directory.path().join("first"),
        admission.clone(),
    ))
    .await?;
    let second = within(Front::start_shared(
        &upstream.endpoint,
        &upstream.ca,
        spec,
        &directory.path().join("second"),
        admission,
    ))
    .await?;
    let first_observer = first.snapshot_handle();
    let second_observer = second.snapshot_handle();
    let observers = vec![first_observer.clone(), second_observer.clone()];
    let cancel = CancellationToken::new();
    let traffic = async {
        let (first_response, second_response) =
            tokio::join!(within(exchange(&first)), within(exchange(&second)),);
        assert_eq!(first_response?, RESPONSE);
        assert_eq!(second_response?, RESPONSE);
        let throttled = within(exchange(&second)).await?;
        assert!(String::from_utf8(throttled)?.contains("ThrottlingException"));
        assert_eq!(upstream.count.load(Ordering::Relaxed), 2);
        let drained = within(first.shutdown()).await?;
        assert_eq!(drained.connection_failures, 0);
        let still_throttled = within(exchange(&second)).await?;
        assert!(String::from_utf8(still_throttled)?.contains("ThrottlingException"));
        tokio::time::advance(Duration::from_millis(500)).await;
        assert_eq!(within(exchange(&second)).await?, RESPONSE);
        assert_eq!(upstream.count.load(Ordering::Relaxed), 3);
        let first_snapshot = first_observer.snapshot()?;
        let second_snapshot = second_observer.snapshot()?;
        assert_eq!(first_snapshot.counters.requests, 1);
        assert_eq!(second_snapshot.counters.requests, 4);
        assert_eq!(first_snapshot.counters.rate_limited, 0,);
        assert_eq!(second_snapshot.counters.rate_limited, 2,);
        Ok::<_, Box<dyn Error>>(())
    };
    let collect = async {
        let result = traffic.await;
        cancel.cancel();
        result
    };
    let (result, samples) = tokio::join!(collect, record_all(observers, cancel.clone()));
    let drained_second = within(second.shutdown()).await;
    let stopped = within(upstream.finish()).await;
    result?;
    let resolved_samples = samples?;
    drained_second?;
    stopped?;
    assert_eq!(resolved_samples.first(), Some(&(0, 0, 0)));
    assert_eq!(
        resolved_samples.last().map(|sample| (sample.1, sample.2)),
        Some((5, 2))
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn interleaved_two_front_traffic_records_one_shared_quota_window() -> TestResult {
    let directory = tempfile::tempdir()?;
    let upstream = within(Upstream::start(&directory.path().join("upstream"))).await?;
    let admission = inventory_harness::proxy::SharedAdmission::new();
    let spec = ProxySpec {
        latency_ms: 0,
        rps: 4,
    };
    let east = within(Front::start_shared(
        &upstream.endpoint,
        &upstream.ca,
        spec,
        &directory.path().join("east"),
        admission.clone(),
    ))
    .await?;
    let west = within(Front::start_shared(
        &upstream.endpoint,
        &upstream.ca,
        spec,
        &directory.path().join("west"),
        admission,
    ))
    .await?;
    let cancel = CancellationToken::new();
    let traffic = async {
        assert_eq!(within(exchange(&east)).await?, RESPONSE);
        assert_eq!(within(exchange(&west)).await?, RESPONSE);
        assert_eq!(within(exchange(&east)).await?, RESPONSE);
        assert_eq!(within(exchange(&west)).await?, RESPONSE);
        for front in [&east, &west] {
            let body = within(exchange(front)).await?;
            assert!(String::from_utf8(body)?.contains("ThrottlingException"));
        }
        tokio::time::advance(Duration::from_millis(250)).await;
        assert_eq!(within(exchange(&west)).await?, RESPONSE);
        assert_eq!(upstream.count.load(Ordering::Relaxed), 5);
        Ok::<_, Box<dyn Error>>(())
    };
    let collect = async {
        let result = traffic.await;
        cancel.cancel();
        result
    };
    let (result, samples) = tokio::join!(
        collect,
        record_all(
            vec![east.snapshot_handle(), west.snapshot_handle()],
            cancel.clone(),
        )
    );
    let drained_east = within(east.shutdown()).await;
    let drained_west = within(west.shutdown()).await;
    let stopped = within(upstream.finish()).await;
    result?;
    let resolved_samples = samples?;
    drained_east?;
    drained_west?;
    stopped?;
    assert_eq!(resolved_samples.first(), Some(&(0, 0, 0)));
    assert_eq!(
        resolved_samples.last().map(|sample| (sample.1, sample.2)),
        Some((7, 2))
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn two_per_second_bucket_throttles_and_recording_observes_responses() -> TestResult {
    let directory = tempfile::tempdir()?;
    let upstream = within(Upstream::start(&directory.path().join("upstream"))).await?;
    let front = within(Front::start(
        &upstream.endpoint,
        &upstream.ca,
        ProxySpec {
            latency_ms: 0,
            rps: 2,
        },
        directory.path(),
    ))
    .await?;
    let proxy = front.proxy.as_ref().ok_or("proxy missing")?;
    let cancel = CancellationToken::new();
    let started = Instant::now();
    let traffic = async {
        assert_eq!(within(exchange(&front)).await?, RESPONSE);
        assert_eq!(within(exchange(&front)).await?, RESPONSE);
        let throttled = within(exchange(&front)).await?;
        assert!(String::from_utf8(throttled)?.contains("ThrottlingException"));
        assert_eq!(started.elapsed(), Duration::ZERO);
        assert_eq!(upstream.count.load(Ordering::Relaxed), 2);
        tokio::time::advance(Duration::from_millis(500)).await;
        assert_eq!(within(exchange(&front)).await?, RESPONSE);
        let snapshot = proxy.snapshot()?;
        assert_eq!(snapshot.counters.rate_limited, 1);
        assert_eq!(upstream.count.load(Ordering::Relaxed), 3);
        Ok::<_, Box<dyn Error>>(())
    };
    let collect = async {
        let result = traffic.await;
        cancel.cancel();
        result
    };
    let (result, samples) = tokio::join!(collect, record(proxy, cancel.clone()));
    let resolved_samples = samples?;
    let drained = within(front.shutdown()).await;
    let stopped = within(upstream.finish()).await;
    result?;
    drained?;
    stopped?;
    assert_eq!(resolved_samples.first(), Some(&(0, 0, 0)));
    assert_eq!(resolved_samples.last(), Some(&(500, 4, 1)));
    Ok(())
}
#[tokio::test(start_paused = true)]
async fn consecutive_collections_each_start_with_a_full_bucket() -> TestResult {
    let directory = tempfile::tempdir()?;
    let upstream = within(Upstream::start(&directory.path().join("upstream"))).await?;
    let spec = ProxySpec {
        latency_ms: 0,
        rps: 2,
    };
    let check = async |front: &Front| {
        assert_eq!(within(exchange(front)).await.map_err(text)?, RESPONSE);
        assert_eq!(within(exchange(front)).await.map_err(text)?, RESPONSE);
        assert!(
            String::from_utf8(within(exchange(front)).await.map_err(text)?)
                .map_err(text)?
                .contains("ThrottlingException")
        );
        Ok::<_, crate::error::BenchError>(())
    };
    let first = within(super::collect(
        &upstream.endpoint,
        &upstream.ca,
        spec,
        &directory.path().join("first"),
        check,
    ))
    .await;
    let second = within(super::collect(
        &upstream.endpoint,
        &upstream.ca,
        spec,
        &directory.path().join("second"),
        check,
    ))
    .await;
    let count = upstream.count.load(Ordering::Relaxed);
    let stopped = within(upstream.finish()).await;
    first?;
    second?;
    stopped?;
    assert_eq!(count, 4);
    Ok(())
}
