mod series;
#[cfg(test)]
mod sim_tests;
#[cfg(test)]
mod tests;
mod transport;
use super::{
    args::ProxySpec,
    collector::{self, Finished},
};
use futures_util::{StreamExt, TryStreamExt, stream};
use inventory_harness::proxy::{Config, Proxy, ScopeFilter, SharedAdmission, SnapshotHandle};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::{net::TcpListener, task::JoinHandle, time::Instant};
use tokio_util::sync::CancellationToken;
const SEED: u64 = 0xB5_04_50_20;
pub(crate) type Extra = Vec<(&'static str, Option<u64>)>;

#[derive(Clone)]
pub(crate) struct RegionUpstream {
    pub region: String,
    pub endpoint: String,
    pub ca: PathBuf,
    pub credentials: PathBuf,
}

async fn cleanup_error(error: String, fronts: Vec<Front>) -> String {
    match shutdown_all(fronts).await {
        Ok(()) => error,
        Err(cleanup) => format!("{error}; cleanup: {cleanup}"),
    }
}
async fn shutdown_all(fronts: Vec<Front>) -> Result<(), String> {
    let mut failures = Vec::new();
    for result in futures_util::stream::iter(fronts)
        .then(|front| async move { front.shutdown().await })
        .collect::<Vec<_>>()
        .await
    {
        if let Err(error) = result {
            failures.push(error);
        }
    }
    match failures.len() {
        0 => Ok(()),
        1 => Err(failures.remove(0)),
        _ => Err(failures.join("; ")),
    }
}

pub(crate) async fn collect_regional<T>(
    upstreams: &[RegionUpstream],
    home: &str,
    spec: ProxySpec,
    work: &Path,
    operation: impl AsyncFnOnce(&[Front], &Path) -> Result<T, String>,
) -> Result<T, String> {
    validate_regional_upstreams(upstreams, home)?;
    tokio::fs::create_dir_all(work).await.map_err(text)?;
    let resolved_work = tokio::fs::canonicalize(work).await.map_err(text)?;
    let admission = SharedAdmission::new();
    let (fronts, credentials) =
        start_regional_fronts(upstreams, spec, &resolved_work, admission).await?;
    let route_path =
        match write_regional_routes(upstreams, home, &fronts, &credentials, &resolved_work).await {
            Ok(path) => path,
            Err(error) => return Err(cleanup_error(error, fronts).await),
        };
    let result = operation(&fronts, &route_path).await;
    let cleanup = shutdown_all(fronts).await;
    super::combine(result, cleanup)
}

fn validate_regional_upstreams(upstreams: &[RegionUpstream], home: &str) -> Result<(), String> {
    if upstreams.is_empty() {
        return Err("regional proxy requires emulator routes".into());
    }
    if upstreams.iter().any(|route| {
        !route.ca.is_file()
            || !route.credentials.is_file()
            || !route.endpoint.starts_with("https://")
    }) {
        return Err("regional proxy route input is missing or invalid".into());
    }
    let mut regions = std::collections::BTreeSet::new();
    for upstream in upstreams {
        inventory_core::inventory::RegionId::parse(&upstream.region)
            .map_err(|error| error.to_string())?;
        if !regions.insert(upstream.region.as_str()) {
            return Err("regional proxy contains duplicate region routes".into());
        }
    }
    if !regions.contains(home) {
        return Err("regional proxy home route is missing".into());
    }
    Ok(())
}

async fn start_regional_fronts(
    upstreams: &[RegionUpstream],
    spec: ProxySpec,
    work: &Path,
    admission: SharedAdmission,
) -> Result<(Vec<Front>, Vec<PathBuf>), String> {
    let mut fronts = Vec::new();
    let mut credentials = Vec::new();
    for upstream in upstreams {
        let directory = work.join(&upstream.region);
        if let Err(error) = tokio::fs::create_dir_all(&directory).await.map_err(text) {
            return Err(cleanup_error(error, fronts).await);
        }
        match Front::start_shared(
            &upstream.endpoint,
            &upstream.ca,
            spec,
            &directory,
            admission.clone(),
        )
        .await
        {
            Ok(front) => fronts.push(front),
            Err(error) => return Err(cleanup_error(error, fronts).await),
        }
        let path = directory.join("emulator-credentials");
        if let Err(error) = tokio::fs::copy(&upstream.credentials, &path)
            .await
            .map_err(text)
        {
            return Err(cleanup_error(error, fronts).await);
        }
        credentials.push(path);
    }
    Ok((fronts, credentials))
}

async fn write_regional_routes(
    upstreams: &[RegionUpstream],
    home: &str,
    fronts: &[Front],
    credentials: &[PathBuf],
    work: &Path,
) -> Result<PathBuf, String> {
    let routes = std::iter::once(format!("home\t{home}\n"))
        .chain(
            upstreams
                .iter()
                .zip(fronts.iter())
                .zip(credentials.iter())
                .map(|((upstream, front), item_credentials)| {
                    format!(
                        "{}\t{}\t{}\t{}\n",
                        upstream.region,
                        front.endpoint(),
                        front.ca_bundle().display(),
                        item_credentials.display(),
                    )
                }),
        )
        .collect::<String>();
    let route_path = work.join("regional-emulators.tsv");
    tokio::fs::write(&route_path, routes).await.map_err(text)?;
    Ok(route_path)
}
pub(super) fn seed_header() -> String {
    format!("{SEED:#x}")
}
pub(super) async fn collect<T>(
    upstream: &str,
    ca: &Path,
    spec: ProxySpec,
    work: &Path,
    operation: impl AsyncFnOnce(&Front) -> Result<T, String>,
) -> Result<T, String> {
    collect_with_admission(upstream, ca, spec, work, SharedAdmission::new(), operation).await
}

pub(super) async fn collect_with_admission<T>(
    upstream: &str,
    ca: &Path,
    spec: ProxySpec,
    work: &Path,
    admission: SharedAdmission,
    operation: impl AsyncFnOnce(&Front) -> Result<T, String>,
) -> Result<T, String> {
    tokio::fs::create_dir_all(work).await.map_err(text)?;
    let front = Front::start_shared(upstream, ca, spec, work, admission).await?;
    let result = operation(&front).await;
    let cleanup = front.shutdown().await.map(|_| ());
    super::combine(result, cleanup)
}
pub(crate) struct Front {
    proxy: Option<Proxy>,
    endpoint: String,
    ca: PathBuf,
    cancel: CancellationToken,
    listener: Option<JoinHandle<Result<transport::Report, String>>>,
    spec: ProxySpec,
    observer: SnapshotHandle,
}
impl Front {
    #[cfg(test)]
    pub(crate) async fn start(
        upstream: &str,
        ca: &Path,
        spec: ProxySpec,
        work: &Path,
    ) -> Result<Self, String> {
        Self::start_shared(upstream, ca, spec, work, SharedAdmission::new()).await
    }

    pub(super) async fn start_shared(
        upstream: &str,
        ca: &Path,
        spec: ProxySpec,
        work: &Path,
        admission: SharedAdmission,
    ) -> Result<Self, String> {
        tokio::fs::create_dir_all(work).await.map_err(text)?;
        let acceptor = transport::certificate(work).await?;
        let listener = TcpListener::bind("127.0.0.1:0").await.map_err(text)?;
        let endpoint = format!("https://{}", listener.local_addr().map_err(text)?);
        let mut config = Config::new(upstream, SEED)
            .with_shared_rate_limit(spec.rps)
            .with_shared_admission(admission.clone());
        config.ca_bundle = Some(ca.into());
        config.latency = vec![(
            ScopeFilter::default(),
            Duration::from_millis(spec.latency_ms),
        )];
        config.log_capacity = 1;
        let proxy = Proxy::start(config).await.map_err(text)?;
        let observer = proxy.snapshot_handle();
        let cancel = CancellationToken::new();
        let inner_listener = tokio::spawn(transport::serve::<transport::Kernel>(
            listener,
            acceptor,
            proxy.address(),
            cancel.clone(),
        ));
        Ok(Self {
            proxy: Some(proxy),
            endpoint,
            ca: work.join("proxy-ca.pem"),
            cancel,
            listener: Some(inner_listener),
            spec,
            observer,
        })
    }
    pub(crate) fn endpoint(&self) -> &str {
        &self.endpoint
    }
    pub(crate) fn ca_bundle(&self) -> &Path {
        &self.ca
    }
    pub(crate) fn snapshot_handle(&self) -> SnapshotHandle {
        self.observer.clone()
    }

    pub(crate) async fn sweep_regional(
        fronts: &[Front],
        command: tokio::process::Command,
        log: &Path,
        shutdown: &CancellationToken,
        complete_window: bool,
    ) -> Result<(Finished, Extra), String> {
        let observers = fronts
            .iter()
            .map(Front::snapshot_handle)
            .collect::<Vec<_>>();
        if observers.is_empty() {
            return Err("regional proxy has no fronts".into());
        }
        let cancel = CancellationToken::new();
        let collect = async {
            let started = Instant::now();
            let outcome = collector::sweep(command, log, shutdown).await;
            if complete_window && outcome.is_ok() {
                tokio::select! {
                    () = shutdown.cancelled() => (),
                    () = tokio::time::sleep_until(
                        started
                            .checked_add(Duration::from_millis(10_100))
                            .unwrap_or_else(Instant::now),
                    ) => (),
                }
            }
            cancel.cancel();
            outcome
        };
        let (finished, samples) = tokio::join!(collect, record_all(observers, cancel.clone()));
        let resolved_samples = samples?;
        tokio::fs::write(log.with_extension("proxy.tsv"), render(&resolved_samples))
            .await
            .map_err(text)?;
        let quota = fronts
            .first()
            .map(|front| front.spec.rps)
            .ok_or("regional proxy has no fronts")?;
        if fronts.iter().any(|front| front.spec.rps != quota) {
            return Err("regional proxy quotas disagree".into());
        }
        Ok((finished?, series::measurements(&resolved_samples, quota)?))
    }
    pub(crate) async fn sweep(
        &self,
        command: tokio::process::Command,
        log: &Path,
        shutdown: &CancellationToken,
        complete_window: bool,
    ) -> Result<(Finished, Extra), String> {
        let proxy = self.proxy.as_ref().ok_or("proxy missing")?;
        let cancel = CancellationToken::new();
        let collect = async {
            let started = Instant::now();
            let outcome = collector::sweep(command, log, shutdown).await;
            if complete_window && outcome.is_ok() {
                tokio::select! {
                    () = shutdown.cancelled() => (),
                    () = tokio::time::sleep_until(
                        started
                            .checked_add(Duration::from_millis(10_100))
                            .unwrap_or_else(Instant::now),
                    ) => (),
                }
            }
            cancel.cancel();
            outcome
        };
        let (finished, samples) = tokio::join!(collect, record(proxy, cancel.clone()));
        let resolved_samples = samples?;
        tokio::fs::write(log.with_extension("proxy.tsv"), render(&resolved_samples))
            .await
            .map_err(text)?;
        Ok((
            finished?,
            series::measurements(&resolved_samples, self.spec.rps)?,
        ))
    }
    pub(crate) async fn shutdown(mut self) -> Result<transport::Report, String> {
        self.cancel.cancel();
        let listener = match self.listener.take() {
            Some(owner) => owner.await.map_err(text).and_then(|result| result),
            None => Err("proxy listener missing".into()),
        };
        let proxy = self
            .proxy
            .take()
            .ok_or("proxy missing")?
            .shutdown()
            .await
            .map_err(text);
        let report = proxy?;
        let mut resolved_listener = listener?;
        resolved_listener.connection_failures = resolved_listener
            .connection_failures
            .checked_add(report.failed)
            .ok_or("connection failure counter overflow")?;
        if report.aborted != 0 || report.panicked != 0 {
            return Err(format!("proxy drain failed: {report:?}"));
        }
        Ok(resolved_listener)
    }
}
impl Drop for Front {
    fn drop(&mut self) {
        self.cancel.cancel();
        if let Some(owner) = &self.listener {
            owner.abort();
        }
    }
}
async fn record(proxy: &Proxy, cancel: CancellationToken) -> Result<Vec<series::Sample>, String> {
    record_all(vec![proxy.snapshot_handle()], cancel).await
}

async fn record_all(
    observers: Vec<SnapshotHandle>,
    cancel: CancellationToken,
) -> Result<Vec<series::Sample>, String> {
    let started = Instant::now();
    let (_, responses, throttles) = capture_all(&observers, started)?;
    let ticks = stream::unfold(
        (tokio::time::interval(Duration::from_millis(100)), cancel),
        |(mut interval, item_cancel)| async move {
            tokio::select! {
                biased;
                () = item_cancel.cancelled() => None,
                _ = interval.tick() => Some(((), (interval, item_cancel))),
            }
        },
    );
    let mut samples = ticks
        .take(36_001)
        .map(|()| capture_all(&observers, started))
        .try_fold(
            vec![(0, responses, throttles)],
            |mut samples, sample| async move {
                append(&mut samples, sample)?;
                Ok(samples)
            },
        )
        .await?;
    append(&mut samples, capture_all(&observers, started)?)?;
    Ok(samples)
}
fn capture_all(observers: &[SnapshotHandle], started: Instant) -> Result<series::Sample, String> {
    let (requests, throttles) = observers
        .iter()
        .try_fold((0_u64, 0_u64), |totals, observer| {
            let snapshot = observer.snapshot().map_err(text)?;
            Ok::<_, String>((
                totals
                    .0
                    .checked_add(snapshot.counters.requests)
                    .ok_or("proxy request total overflow")?,
                totals
                    .1
                    .checked_add(snapshot.counters.rate_limited)
                    .ok_or("proxy throttle total overflow")?,
            ))
        })?;
    let elapsed = u64::try_from(started.elapsed().as_millis()).map_err(text)?;
    Ok((elapsed, requests, throttles))
}
pub(super) fn append(
    samples: &mut Vec<series::Sample>,
    sample: series::Sample,
) -> Result<(), String> {
    if let Some(last) = samples.last_mut() {
        if last.0 == sample.0 {
            *last = sample;
            return Ok(());
        }
        if last.0 > sample.0 {
            return Err("proxy sample clock moved backwards".into());
        }
    }
    samples.try_reserve(1).map_err(text)?;
    samples.push(sample);
    Ok(())
}
fn render(samples: &[series::Sample]) -> String {
    samples.iter().fold(
        "elapsed_ms\tresponses\tthrottles\n".into(),
        |mut output, (time, responses, throttles)| {
            output.push_str(&format!("{time}\t{responses}\t{throttles}\n"));
            output
        },
    )
}
fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}
