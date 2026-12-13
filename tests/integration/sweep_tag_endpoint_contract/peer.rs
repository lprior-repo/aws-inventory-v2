use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::{Mutex, Notify, oneshot},
    task::JoinHandle,
};
use tokio_rustls::{
    TlsAcceptor,
    rustls::{
        self,
        pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer},
    },
};

#[derive(Clone, Copy, Debug)]
pub(super) enum Mode {
    Complete,
    MapComplete,
    MissingKey,
    MissingValue,
    MixedMissingValue,
    CommentMissingValue,
    MissingCompletion,
    NullEntry,
    MixedNullEntry,
    NullMap,
    MixedNullMap,
    Absent,
    Empty,
    Repeat,
    Denied,
    Gate,
}
#[derive(Default)]
struct State {
    tags: AtomicUsize,
    roots: AtomicUsize,
    arrived: AtomicBool,
    resumed: AtomicBool,
    gate: Notify,
    failures: Mutex<Vec<String>>,
}
pub(super) struct Peer {
    pub endpoint: String,
    pub ca: PathBuf,
    state: Arc<State>,
    shutdown: Option<oneshot::Sender<()>>,
    task: Option<JoinHandle<Result<()>>>,
}
impl Peer {
    pub async fn start(root: &Path, mode: Mode) -> Result<Self> {
        let mut parameters = rcgen::CertificateParams::new(vec!["signed-tag-fixture-ca".into()])?;
        parameters.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
        let authority_key = rcgen::KeyPair::generate()?;
        let authority = parameters.self_signed(&authority_key)?;
        let issuer = rcgen::Issuer::from_params(&parameters, &authority_key);
        let key = rcgen::KeyPair::generate()?;
        let leaf = rcgen::CertificateParams::new(vec!["localhost".into(), "127.0.0.1".into()])?
            .signed_by(&key, &issuer)?;
        let ca = root.join("tags-ca.pem");
        std::fs::write(&ca, authority.pem())?;
        let private_key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
        let provider = rustls::crypto::aws_lc_rs::default_provider();
        let config = rustls::ServerConfig::builder_with_provider(Arc::new(provider))
            .with_safe_default_protocol_versions()?
            .with_no_client_auth()
            .with_single_cert(vec![leaf.der().clone()], private_key)?;
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let endpoint = format!("https://localhost:{}", listener.local_addr()?.port());
        let acceptor = TlsAcceptor::from(Arc::new(config));
        let state = Arc::new(State::default());
        let serving = Arc::clone(&state);
        let (shutdown, mut stop) = oneshot::channel();
        let task = tokio::spawn(async move {
            let mut handlers = tokio::task::JoinSet::new();
            let mut requests: u32 = 0;
            loop {
                let socket = tokio::select! { _ = &mut stop => break, accepted = listener.accept() => accepted?.0 };
                requests = requests.saturating_add(1);
                anyhow::ensure!(
                    requests <= 32,
                    "TLS tag fixture exhausted its fixed request budget"
                );
                let acceptor = acceptor.clone();
                let state = Arc::clone(&serving);
                handlers.spawn(async move {
                    let result = tokio::time::timeout(DEADLINE, async {
                        let mut socket = acceptor.accept(socket).await?;
                        let mut bytes = Vec::new();
                        let mut buffer = [0; 2048];
                        let header_end = loop {
                            let count = socket.read(&mut buffer).await?;
                            anyhow::ensure!(count != 0, "request ended before headers");
                            bytes.extend_from_slice(buffer.get(..count).ok_or_else(|| anyhow::anyhow!("read length"))?);
                            anyhow::ensure!(bytes.len() < 32_768, "oversized fixture request");
                            if let Some(offset) = bytes.windows(4).position(|part| part == b"\r\n\r\n") {
                                break offset.checked_add(4).ok_or_else(|| anyhow::anyhow!("header delimiter offset overflow"))?;
                            }
                        };
                        let headers = std::str::from_utf8(bytes.get(..header_end).ok_or_else(|| anyhow::anyhow!("headers missing"))?)?;
                        let content_length = match headers.lines().find_map(|line| {
                            line.split_once(':')
                                .filter(|(name, _)| name.eq_ignore_ascii_case("content-length"))
                                .map(|(_, value)| value.trim())
                        }) {
                            Some(value) => value.parse::<usize>()?,
                            None => 0,
                        };
                        let required = header_end.checked_add(content_length).ok_or_else(|| anyhow::anyhow!("request length overflow"))?;
                        while bytes.len() < required {
                            let count = socket.read(&mut buffer).await?;
                            anyhow::ensure!(count != 0, "request ended before body");
                            bytes.extend_from_slice(buffer.get(..count).ok_or_else(|| anyhow::anyhow!("read length"))?);
                            anyhow::ensure!(bytes.len() <= 32_768, "oversized fixture request");
                        }
                        let request = std::str::from_utf8(bytes.get(..required).ok_or_else(|| anyhow::anyhow!("request body missing"))?)?;
                        let (header_text, body) = request.split_once("\r\n\r\n").ok_or_else(|| anyhow::anyhow!("request headers missing"))?;
                        let first = header_text.lines().next().ok_or_else(|| anyhow::anyhow!("request line missing"))?;
                        let mut fields = first.split_whitespace();
                        let method = fields.next().ok_or_else(|| anyhow::anyhow!("request method"))?;
                        let target = fields.next().ok_or_else(|| anyhow::anyhow!("request target"))?;
                        anyhow::ensure!(fields.next() == Some("HTTP/1.1"), "wrong HTTP version");
                        let authorization = header_text
                            .lines()
                            .find_map(|line| {
                                line.split_once(':')
                                    .filter(|(name, _)| name.eq_ignore_ascii_case("authorization"))
                                    .map(|(_, value)| value.trim())
                            })
                            .ok_or_else(|| anyhow::anyhow!("unsigned request"))?;
                        let Some((status, content_type, payload)) =
                            respond(method, target, body, authorization, mode, &state, &mut socket).await?
                        else {
                            return Ok(());
                        };
                        let header = format!(
                            "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            payload.len()
                        );
                        let result = async {
                            socket.write_all(header.as_bytes()).await?;
                            socket.write_all(&payload).await?;
                            socket.shutdown().await
                        }
                        .await;
                        if let Err(error) = result
                            && !(matches!(mode, Mode::Repeat)
                                && body.contains("Marker=next")
                                && state.tags.load(Ordering::SeqCst) == 3
                                && matches!(
                                    error.kind(),
                                    std::io::ErrorKind::BrokenPipe
                                        | std::io::ErrorKind::ConnectionReset
                                        | std::io::ErrorKind::UnexpectedEof
                                ))
                        {
                            return Err(error.into());
                        }
                        Result::<()>::Ok(())
                    })
                    .await;
                    match result {
                        Ok(Ok(())) => {}
                        Ok(Err(error)) => state.failures.lock().await.push(format!("{error:#}")),
                        Err(error) => state.failures.lock().await.push(format!("TLS request deadline: {error}")),
                    }
                });
            }
            while let Some(result) = handlers.join_next().await {
                result?;
            }
            Ok(())
        });
        Ok(Self {
            endpoint,
            ca,
            state,
            shutdown: Some(shutdown),
            task: Some(task),
        })
    }
    pub async fn wait_for_checkpoint(&self) -> Result<()> {
        let result = tokio::time::timeout(DEADLINE, async {
            while !self.state.arrived.load(Ordering::SeqCst) {
                let notified = self.state.gate.notified();
                tokio::pin!(notified);
                notified.as_mut().enable();
                if !self.state.arrived.load(Ordering::SeqCst) {
                    notified.await;
                }
            }
        })
        .await;
        if let Err(error) = result {
            anyhow::bail!(
                "checkpoint wait failed: {error}; peer diagnostics: {}",
                self.diagnostics().await
            );
        }
        Ok(())
    }
    async fn diagnostics(&self) -> String {
        let failures = self.state.failures.lock().await;
        if failures.is_empty() {
            "none".into()
        } else {
            failures.join("; ")
        }
    }
    pub fn allow_resume(&self) {
        self.state.resumed.store(true, Ordering::SeqCst);
    }
    pub fn tag_calls(&self) -> usize {
        self.state.tags.load(Ordering::SeqCst)
    }
    pub fn root_calls(&self) -> usize {
        self.state.roots.load(Ordering::SeqCst)
    }
    pub async fn stop(mut self) -> Result<()> {
        if let Some(shutdown) = self.shutdown.take() {
            match shutdown.send(()) {
                Ok(()) | Err(()) => {}
            }
        }
        let mut task = self.task.take().context("TLS peer task missing")?;
        match tokio::time::timeout(DEADLINE, &mut task).await {
            Ok(result) => result??,
            Err(error) => {
                task.abort();
                match task.await {
                    Ok(_) => {}
                    Err(join) if join.is_cancelled() => {}
                    Err(join) => eprintln!("TLS peer task failed during abort: {join}"),
                }
                return Err(error.into());
            }
        }
        let failures = self.state.failures.lock().await;
        anyhow::ensure!(
            failures.is_empty(),
            "TLS peer contract failures: {failures:?}"
        );
        Ok(())
    }
}

async fn respond(
    method: &str,
    target: &str,
    body: &str,
    authorization: &str,
    mode: Mode,
    state: &Arc<State>,
    socket: &mut tokio_rustls::server::TlsStream<TcpStream>,
) -> Result<Option<(&'static str, &'static str, Vec<u8>)>> {
    let service = if body.contains("Action=GetCallerIdentity") {
        "sts"
    } else if body.contains("Action=DescribeRegions") {
        "ec2"
    } else if body.contains("Action=ListRoles") || body.contains("Action=ListRoleTags") {
        "iam"
    } else {
        "servicecatalog"
    };
    verify_sigv4_scope(authorization, service)?;
    if service == "sts" {
        anyhow::ensure!(
            method == "POST" && target == "/",
            "STS Query operation must be POST /"
        );
        anyhow::ensure!(
            body.contains("Version=2011-06-15"),
            "wrong official STS Query version"
        );
        let xml = "<GetCallerIdentityResponse xmlns=\"https://sts.amazonaws.com/doc/2011-06-15/\"><GetCallerIdentityResult><Account>123456789012</Account><Arn>arn:aws:iam::123456789012:role/tag-contract</Arn><UserId>AROATAGCONTRACT</UserId></GetCallerIdentityResult><ResponseMetadata><RequestId>fixture</RequestId></ResponseMetadata></GetCallerIdentityResponse>";
        return Ok(Some(("200 OK", "text/xml", xml.as_bytes().to_vec())));
    }
    if service == "ec2" {
        anyhow::ensure!(
            method == "POST" && target == "/",
            "EC2 Query operation must be POST /"
        );
        anyhow::ensure!(
            body.contains("Version=2016-11-15"),
            "wrong official EC2 Query version"
        );
        let xml = "<DescribeRegionsResponse xmlns=\"http://ec2.amazonaws.com/doc/2016-11-15/\"><regionInfo><item><regionName>us-east-1</regionName><endpoint>ec2.us-east-1.amazonaws.com</endpoint></item></regionInfo></DescribeRegionsResponse>";
        return Ok(Some(("200 OK", "text/xml", xml.as_bytes().to_vec())));
    }
    if service == "iam" {
        anyhow::ensure!(
            method == "POST" && target == "/",
            "IAM Query operation must be POST /"
        );
        anyhow::ensure!(
            body.contains("Version=2010-05-08"),
            "wrong official IAM Query version"
        );
        return iam_response(body, mode, state, socket).await;
    }
    anyhow::ensure!(method == "GET", "AppRegistry operation must use GET");
    appregistry_response(target, mode, state)
}

fn verify_sigv4_scope(authorization: &str, expected_service: &str) -> Result<()> {
    let fields = authorization
        .strip_prefix("AWS4-HMAC-SHA256 ")
        .context("request must use SigV4")?;
    let credential = fields
        .split(',')
        .find_map(|field| field.trim().strip_prefix("Credential="))
        .context("SigV4 credential missing")?;
    let mut scope = credential.split('/');
    anyhow::ensure!(
        scope.next() == Some("AKIATAGCONTRACT"),
        "wrong fixture access key"
    );
    let date = scope.next().context("SigV4 date missing")?;
    anyhow::ensure!(
        date.len() == 8 && date.bytes().all(|byte| byte.is_ascii_digit()),
        "SigV4 date must be YYYYMMDD"
    );
    anyhow::ensure!(scope.next() == Some(REGION), "wrong SigV4 region");
    anyhow::ensure!(
        scope.next() == Some(expected_service),
        "wrong SigV4 service"
    );
    anyhow::ensure!(
        scope.next() == Some("aws4_request") && scope.next().is_none(),
        "malformed SigV4 credential scope"
    );
    let signature = fields
        .split(',')
        .find_map(|field| field.trim().strip_prefix("Signature="))
        .context("SigV4 signature missing")?;
    anyhow::ensure!(
        signature.len() == 64 && signature.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "malformed SigV4 signature"
    );
    Ok(())
}

async fn iam_response(
    request: &str,
    mode: Mode,
    state: &Arc<State>,
    socket: &mut tokio_rustls::server::TlsStream<TcpStream>,
) -> Result<Option<(&'static str, &'static str, Vec<u8>)>> {
    if request.contains("Action=ListRoles") {
        state.roots.fetch_add(1, Ordering::SeqCst);
        let body = "<ListRolesResponse xmlns=\"https://iam.amazonaws.com/doc/2010-05-08/\"><ListRolesResult><Roles><member><Path>/</Path><RoleName>same-id</RoleName><RoleId>AROATAGCONTRACT</RoleId><Arn>arn:aws:iam::123456789012:role/same-id</Arn><CreateDate>2026-01-01T00:00:00Z</CreateDate></member></Roles><IsTruncated>false</IsTruncated></ListRolesResult><ResponseMetadata><RequestId>fixture</RequestId></ResponseMetadata></ListRolesResponse>";
        return Ok(Some(("200 OK", "text/xml", body.as_bytes().to_vec())));
    }
    anyhow::ensure!(
        request.contains("Action=ListRoleTags")
            && request.contains("Version=2010-05-08")
            && request.contains("RoleName=same-id"),
        "unexpected IAM Query request: {request}"
    );
    let earlier_tag_calls = state.tags.fetch_add(1, Ordering::SeqCst);
    if request.contains("Marker=next") {
        if matches!(mode, Mode::Gate) && !state.resumed.load(Ordering::SeqCst) {
            if !state.arrived.swap(true, Ordering::SeqCst) {
                state.gate.notify_waiters();
            }
            let mut byte = [0];
            match socket.read(&mut byte).await {
                Ok(0) => {}
                Ok(_) => anyhow::bail!("canceled IAM request sent extra bytes"),
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::UnexpectedEof
                    ) => {}
                Err(error) => return Err(error.into()),
            }
            return Ok(None);
        }
        // A speculative third request receives a successful terminal page.
        // The collector must discard it when the repeated marker commits.
        if matches!(mode, Mode::Repeat) && earlier_tag_calls == 1 {
            return Ok(Some((
                "200 OK",
                "text/xml",
                iam_tags(
                    "<member><Key>beta</Key><Value>two</Value></member>",
                    "next",
                    true,
                ),
            )));
        }
        if matches!(mode, Mode::Denied) {
            let xml = "<ErrorResponse xmlns=\"https://iam.amazonaws.com/doc/2010-05-08/\"><Error><Type>Sender</Type><Code>AccessDenied</Code><Message>not allowed</Message></Error><RequestId>fixture</RequestId></ErrorResponse>";
            return Ok(Some(("403 Forbidden", "text/xml", xml.as_bytes().to_vec())));
        }
        return Ok(Some((
            "200 OK",
            "text/xml",
            iam_tags(
                "<member><Key>omega</Key><Value></Value></member>",
                "",
                false,
            ),
        )));
    }
    Ok(Some(("200 OK", "text/xml", first_iam_page(mode)?)))
}

fn first_iam_page(mode: Mode) -> Result<Vec<u8>> {
    let (members, truncated, marker) = match mode {
        Mode::MissingValue => ("<member><Key>owner</Key></member>", false, ""),
        Mode::MixedMissingValue => (
            "<member><Key>owner</Key></member><member><Key>valid</Key><Value>pair</Value></member>",
            false,
            "",
        ),
        Mode::CommentMissingValue => (
            "<member><Key>owner</Key><!-- > <Value/> --></member>",
            false,
            "",
        ),
        Mode::MissingKey => ("<member><Value>owner</Value></member>", false, ""),
        Mode::MissingCompletion => ("", false, ""),
        Mode::NullEntry => ("<member/>", false, ""),
        Mode::MixedNullEntry => (
            "<member><Key>visible</Key><Value>pair</Value></member><member/>",
            false,
            "",
        ),
        Mode::Absent | Mode::Empty => ("", false, ""),
        Mode::Complete | Mode::Repeat | Mode::Denied | Mode::Gate => (
            "<member><Key>alpha</Key><Value>one</Value></member>",
            true,
            "next",
        ),
        Mode::MapComplete | Mode::NullMap | Mode::MixedNullMap => {
            anyhow::bail!("mode {mode:?} unsupported on the IAM tag path")
        }
    };
    let completion = if matches!(mode, Mode::MissingCompletion) {
        ""
    } else if truncated {
        "<IsTruncated>true</IsTruncated>"
    } else {
        "<IsTruncated>false</IsTruncated>"
    };
    let marker = if truncated {
        format!("<Marker>{marker}</Marker>")
    } else {
        String::new()
    };
    let tags = if matches!(mode, Mode::Absent) {
        String::new()
    } else {
        format!("<Tags>{members}</Tags>")
    };
    Ok(format!(
        "<ListRoleTagsResponse xmlns=\"https://iam.amazonaws.com/doc/2010-05-08/\"><ListRoleTagsResult>{tags}{completion}{marker}</ListRoleTagsResult><ResponseMetadata><RequestId>fixture</RequestId></ResponseMetadata></ListRoleTagsResponse>"
    )
    .into_bytes())
}

fn iam_tags(member: &str, marker: &str, truncated: bool) -> Vec<u8> {
    let is_truncated = if truncated { "true" } else { "false" };
    let marker = if marker.is_empty() {
        String::new()
    } else {
        format!("<Marker>{marker}</Marker>")
    };
    format!(
        "<ListRoleTagsResponse xmlns=\"https://iam.amazonaws.com/doc/2010-05-08/\"><ListRoleTagsResult><Tags>{member}</Tags><IsTruncated>{is_truncated}</IsTruncated>{marker}</ListRoleTagsResult><ResponseMetadata><RequestId>fixture</RequestId></ResponseMetadata></ListRoleTagsResponse>"
    )
    .into_bytes()
}

fn appregistry_response(
    target: &str,
    mode: Mode,
    state: &Arc<State>,
) -> Result<Option<(&'static str, &'static str, Vec<u8>)>> {
    if target.starts_with("/applications") {
        state.roots.fetch_add(1, Ordering::SeqCst);
        let body = json!({
            "applications": [{"id":"same-id","arn":"arn:aws:servicecatalog:us-east-1:123456789012:/applications/same-id","name":"same-id"}]
        });
        return Ok(Some((
            "200 OK",
            "application/json",
            serde_json::to_vec(&body)?,
        )));
    }
    anyhow::ensure!(
        target.starts_with("/tags/arn%3Aaws%3Aservicecatalog") && target.contains("same-id"),
        "unexpected AppRegistry resource ARN path: {target}"
    );
    state.tags.fetch_add(1, Ordering::SeqCst);
    let response = match mode {
        Mode::MapComplete => json!({"tags":{"alpha":"one","omega":""}}),
        Mode::Absent => json!({}),
        Mode::Empty => json!({"tags":{}}),
        Mode::NullMap => json!({"tags":{"known":null}}),
        Mode::MixedNullMap => json!({"tags":{"visible":"pair","malformed":null}}),
        Mode::Denied => {
            return Ok(Some((
                "403 Forbidden",
                "application/json",
                serde_json::to_vec(
                    &json!({"__type":"AccessDeniedException","message":"not allowed"}),
                )?,
            )));
        }
        Mode::Complete
        | Mode::MissingKey
        | Mode::MissingValue
        | Mode::MixedMissingValue
        | Mode::CommentMissingValue
        | Mode::MissingCompletion
        | Mode::NullEntry
        | Mode::MixedNullEntry
        | Mode::Repeat
        | Mode::Gate => anyhow::bail!("mode {mode:?} unsupported on the AppRegistry tag path"),
    };
    Ok(Some((
        "200 OK",
        "application/json",
        serde_json::to_vec(&response)?,
    )))
}

impl Drop for Peer {
    fn drop(&mut self) {
        if let Some(shutdown) = self.shutdown.take() {
            match shutdown.send(()) {
                Ok(()) | Err(()) => {}
            }
        }
        if let Some(task) = &self.task {
            task.abort();
        }
    }
}
