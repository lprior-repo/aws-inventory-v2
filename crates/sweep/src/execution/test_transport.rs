use super::*;
use crate::credentials::TestCredentials;
use inventory_engine::inventory::{PgStore, SchemaRegistry, WorkLease};
use inventory_harness::postgres::TestDatabase;
use std::{net::SocketAddr, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

pub(super) type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

pub(super) struct Resources {
    home: RegionId,
    client: Context,
    executor: ApiExecutor,
    config: SweepConfig,
    metrics: crate::metrics::Accumulators,
    dispatch: inventory_sdk_runtime::dispatch::Gate,
    resolved: resolved_endpoints::ResolvedEndpoints,
    _ca_bundle: Option<tempfile::NamedTempFile>,
}
#[tokio::test]
async fn http_endpoint_override_is_rejected_before_any_request() -> TestResult {
    let config = SweepConfig {
        region: Some("us-east-1".to_owned()),
        max_pages: 1,
        account_execution_workers: 1,
        resume: false,
        endpoint: Some("http://127.0.0.1:1".to_owned()),
        ca_bundle: Some(std::path::PathBuf::from("unused-ca.pem")),
        regional_emulators: None,
        idle_timeout: None,
        pool_idle_per_host: None,
        slice_timeout_secs: None,
        max_page_size: None,
        catalog_loaded_ms: 0,
        phase_origin: None,
    };
    let credentials = TestCredentials::new("us-east-1");
    let result = collection::Resources::with_http_client(
        &config,
        &credentials,
        collection::ResourcesOptions {
            http_client: shared_http_client(HttpClientOptions::default())?,
            cancellation: tokio_util::sync::CancellationToken::new(),
            max_body_bytes: DEFAULT_RESPONSE_BODY_LIMIT,
            statistics: StatisticsHandle::default(),
            report_transport_statistics: false,
            executor: None,
            dispatch: inventory_sdk_runtime::dispatch::Gate::unpaced(),
        },
    )
    .await;
    assert!(matches!(
        result,
        Err(SweepError::InvalidConfig(
            "endpoint override must be HTTPS on a loopback host"
        ))
    ));
    Ok(())
}

impl Resources {
    pub(super) async fn new(home: &str) -> TestResult<Self> {
        Self::with_endpoint_options(home, None, None).await
    }

    pub(super) async fn with_endpoint(
        home: &str,
        endpoint: &str,
        ca_pem: &str,
    ) -> TestResult<Self> {
        Self::with_endpoint_options(home, Some(endpoint), Some(ca_pem)).await
    }

    async fn with_endpoint_options(
        home: &str,
        endpoint: Option<&str>,
        ca_pem: Option<&str>,
    ) -> TestResult<Self> {
        let credentials = TestCredentials::new("us-east-1");
        let ca_bundle = ca_pem
            .map(|pem| {
                let mut file = tempfile::NamedTempFile::new()?;
                std::io::Write::write_all(&mut file, pem.as_bytes())?;
                Ok::<_, std::io::Error>(file)
            })
            .transpose()?;
        let http_client = shared_http_client(HttpClientOptions {
            extra_ca_pem: ca_pem.map(|pem| pem.as_bytes().to_vec()),
            ..HttpClientOptions::default()
        })?;
        let client = Context::new(
            ContextOptions {
                region: aws_types::region::Region::new("us-east-1"),
                endpoint_url: endpoint.map(str::to_owned),
                credentials_provider: credentials.credentials_provider(),
                regional_call_scopes: Vec::new(),
                timeout: Duration::from_secs(3),
                max_body_bytes: DEFAULT_RESPONSE_BODY_LIMIT,
                cancellation: tokio_util::sync::CancellationToken::new(),
                statistics: None,
                http_client: Some(http_client),
            },
            credentials.sdk_config(),
        )
        .await?;
        Ok(Self {
            home: RegionId::parse(home)?,
            client,
            dispatch: inventory_sdk_runtime::dispatch::Gate::unpaced(),
            executor: ApiExecutor::new(ExecutorConfig {
                max_attempts: 1,
                ..ExecutorConfig::default()
            })?,
            config: SweepConfig {
                region: Some("us-east-1".to_owned()),
                max_pages: 10,
                account_execution_workers: 1,
                resume: false,
                endpoint: endpoint.map(str::to_owned),
                ca_bundle: ca_bundle.as_ref().map(|file| file.path().to_path_buf()),
                regional_emulators: None,
                idle_timeout: None,
                pool_idle_per_host: None,
                slice_timeout_secs: None,
                max_page_size: None,
                catalog_loaded_ms: 0,
                phase_origin: None,
            },
            metrics: Default::default(),
            resolved: Default::default(),
            _ca_bundle: ca_bundle,
        })
    }

    pub(super) fn bootstrap<'a, 'catalog>(
        &'a self,
        catalog: &'a RuntimeCatalog<'catalog>,
    ) -> TestResult<BootstrapContext<'a, 'catalog, TestCredentials>> {
        let services = std::sync::Arc::new(inventory_wire::Services::from_runtime(catalog)?);
        Ok(BootstrapContext {
            catalog,
            services,
            client: &self.client,
            executor: &self.executor,
            home: &self.home,
            config: &self.config,
            metrics: &self.metrics,
            dispatch: &self.dispatch,
            resolved_endpoints: &self.resolved,
            shutdown_grace: std::time::Duration::from_secs(30),
            _credential_source: std::marker::PhantomData,
            cooperative_pages: false,
            discovered_regions: std::sync::Mutex::new(None),
        })
    }

    pub(super) fn runtime<'a, 'catalog>(
        &'a self,
        catalog: &'a RuntimeCatalog<'catalog>,
        store: &'a PgStore,
        progress: &'a crate::control::Progress,
    ) -> TestResult<RuntimeContext<'a, 'catalog, TestCredentials, PgStore>> {
        self.runtime_with_evidence(catalog, store, progress, evidence::Evidence::default())
    }

    pub(super) fn runtime_with_evidence<'a, 'catalog>(
        &'a self,
        catalog: &'a RuntimeCatalog<'catalog>,
        store: &'a PgStore,
        progress: &'a crate::control::Progress,
        evidence: evidence::Evidence,
    ) -> TestResult<RuntimeContext<'a, 'catalog, TestCredentials, PgStore>> {
        Ok(RuntimeContext {
            bootstrap: self.bootstrap(catalog)?,
            store,
            account: AccountId::parse("123456789012")?,
            lease_ms: 60_000,
            endpoints: Default::default(),
            consumers: page::consumer_index::ConsumerIndex::build(catalog)?.into(),
            child_scope_census: Default::default(),
            bulk_lambda: None,
            lambda_versions: None,
            evidence,
            lead_roots: Default::default(),
            page_slots: None,
            repeat_scan: crate::repeat_scan::State::default(),
            progress,
        })
    }
}

pub(super) async fn lease(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    region: Region,
) -> TestResult<(TestDatabase, PgStore, WorkLease)> {
    let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
    let (database, store) = crate::test_store::create(registry).await?;
    let scope = ScopeKey::new(
        AccountId::parse("123456789012")?,
        region,
        ServiceId::parse(plan.service_name())?,
        OperationId::parse(plan.operation_name())?,
        None,
    )?;
    let bindings = input::root_bindings(plan, Some(scope.account()), Some(scope.region()))?;
    let sweep = SweepId::new("endpoint-call-sites".to_owned())?;
    store
        .seed_works(&[WorkSpec::new(
            sweep.clone(),
            scope,
            None,
            bindings.into_bytes(),
        )?])
        .await?;
    let lease = store
        .claim(&sweep, now_ms()?, 60_000)
        .await?
        .ok_or("lease absent")?;
    Ok((database, store, lease))
}

pub(super) struct Captured {
    headers: String,
    body: String,
}

impl Captured {
    pub(super) fn assert_route(
        &self,
        address: SocketAddr,
        region: &str,
        signing_name: &str,
    ) -> TestResult {
        let target = self
            .headers
            .lines()
            .next()
            .and_then(|line| line.split_whitespace().nth(1))
            .ok_or("request target absent")?;
        let host = header(&self.headers, "host")?;
        assert_eq!(
            format!("http://{host}{target}"),
            format!("http://{address}/{region}/")
        );
        let authorization = header(&self.headers, "authorization")?;
        let credential = authorization
            .split("Credential=")
            .nth(1)
            .and_then(|value| value.split(',').next())
            .ok_or("credential scope absent")?;
        let parts = credential.split('/').collect::<Vec<_>>();
        assert_eq!(parts.first().copied(), Some("FIXTUREKEY"));
        assert_eq!(parts.get(2).copied(), Some(region));
        assert_eq!(parts.get(3).copied(), Some(signing_name));
        assert_eq!(parts.get(4).copied(), Some("aws4_request"));
        Ok(())
    }

    pub(super) fn assert_operation(&self, service: &str, operation: &str) -> TestResult {
        let target = self.headers.lines().find_map(|line| {
            line.split_once(':')
                .filter(|(key, _)| key.eq_ignore_ascii_case("x-amz-target"))
                .map(|(_, value)| value.trim())
        });
        if let Some(value) = target {
            assert_eq!(value, format!("{service}.{operation}"));
        } else {
            assert!(
                self.body.contains(&format!("Action={operation}")),
                "body missing Action={operation}"
            );
        }
        Ok(())
    }
    pub(super) fn body(&self) -> &str {
        &self.body
    }
}

fn header<'a>(headers: &'a str, name: &str) -> TestResult<&'a str> {
    headers
        .lines()
        .find_map(|line| {
            line.split_once(':')
                .filter(|(key, _)| key.eq_ignore_ascii_case(name))
                .map(|(_, value)| value.trim())
        })
        .ok_or_else(|| format!("{name} header absent").into())
}

pub(super) async fn serve(listener: TcpListener, body: &str) -> TestResult<Captured> {
    let (mut socket, _) = listener.accept().await?;
    let (headers, request_body) = read_request(&mut socket).await?;
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/x-amz-json-1.1\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    socket.write_all(response.as_bytes()).await?;
    socket.shutdown().await?;
    Ok(Captured {
        headers,
        body: request_body,
    })
}
pub(super) async fn serve_task_definition_pages(
    listener: TcpListener,
    request_count: usize,
) -> TestResult<Vec<Captured>> {
    let mut captures = Vec::with_capacity(request_count);
    for _ in 0..request_count {
        let (mut socket, _) = listener.accept().await?;
        let (headers, request_body) = read_request(&mut socket).await?;
        let response_body = task_definition_response(&request_body)?;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/x-amz-json-1.1\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response_body}",
            response_body.len()
        );
        socket.write_all(response.as_bytes()).await?;
        socket.shutdown().await?;
        captures.push(Captured {
            headers,
            body: request_body,
        });
    }
    Ok(captures)
}

fn task_definition_response(request_body: &str) -> TestResult<String> {
    let request: serde_json::Value = serde_json::from_str(request_body)?;
    let status = request
        .get("status")
        .and_then(serde_json::Value::as_str)
        .ok_or("task-definition status absent")?;
    let token = request.get("nextToken").and_then(serde_json::Value::as_str);
    let (arn, next_token) = match (status, token) {
        ("ACTIVE", None) => (
            "arn:aws:ecs:us-east-1:123456789012:task-definition/web:7",
            Some("active-page-2"),
        ),
        ("ACTIVE", Some("active-page-2")) => (
            "arn:aws:ecs:us-east-1:123456789012:task-definition/web:8",
            None,
        ),
        ("INACTIVE", None) => (
            "arn:aws:ecs:us-east-1:123456789012:task-definition/legacy:2",
            Some("inactive-page-2"),
        ),
        ("INACTIVE", Some("inactive-page-2")) => (
            "arn:aws:ecs:us-east-1:123456789012:task-definition/legacy:1",
            None,
        ),
        ("DELETE_IN_PROGRESS", None) => (
            "arn:aws:ecs:us-east-1:123456789012:task-definition/pending-removal:3",
            Some("deleting-page-2"),
        ),
        ("DELETE_IN_PROGRESS", Some("deleting-page-2")) => (
            "arn:aws:ecs:us-east-1:123456789012:task-definition/pending-removal:2",
            None,
        ),
        _ => return Err(format!("unexpected task-definition request: {request_body}").into()),
    };
    let response = match next_token {
        Some(present_token) => {
            serde_json::json!({"taskDefinitionArns":[arn], "nextToken":present_token})
        }
        None => serde_json::json!({"taskDefinitionArns":[arn]}),
    };
    Ok(response.to_string())
}

async fn read_request(socket: &mut TcpStream) -> TestResult<(String, String)> {
    let mut bytes = Vec::new();
    let mut buffer = [0; 2048];
    for _ in 0..16 {
        let count = socket.read(&mut buffer).await?;
        if count == 0 {
            return Err("request ended before body".into());
        }
        bytes.extend_from_slice(buffer.get(..count).ok_or("read exceeds buffer")?);
        let Some(end) = bytes.windows(4).position(|part| part == b"\r\n\r\n") else {
            continue;
        };
        let resolved_end = end.checked_add(4).ok_or("header offset overflow")?;
        let (headers, body) = bytes
            .split_at_checked(resolved_end)
            .ok_or("header exceeds request")?;
        let resolved_headers = std::str::from_utf8(headers)?;
        let length = header(resolved_headers, "content-length")?.parse::<usize>()?;
        if body.len() == length {
            let body_str = std::str::from_utf8(body)?.to_owned();
            return Ok((resolved_headers.to_owned(), body_str));
        }
    }
    Err("request exceeds fixed read budget".into())
}
