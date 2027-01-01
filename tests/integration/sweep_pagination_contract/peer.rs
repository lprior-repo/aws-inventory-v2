use super::*;
#[derive(Clone, Copy)]
pub(super) enum Pages {
    Advancing,
    Repeated,
    MissingRequired,
    Ec2,
}

pub(super) struct Gate {
    pub(super) arrived: oneshot::Sender<()>,
    pub(super) release: oneshot::Receiver<()>,
}

pub(super) struct Peer {
    pub(super) endpoint: String,
    pub(super) ca: PathBuf,
    shutdown: Option<oneshot::Sender<()>>,
    task: Option<JoinHandle<Result<()>>>,
    requests: Arc<std::sync::Mutex<Vec<RequestTally>>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum RequestTally {
    QueryAction(String),
    TrafficPolicy(OwnedTuple),
    Other { method: String, path: String },
}

type OwnedTuple = Option<(Option<String>, String, String)>;

impl Peer {
    pub(super) async fn start(directory: &Path, pages: Pages, gate: Option<Gate>) -> Result<Self> {
        let (acceptor, ca) = tls_acceptor(directory)?;
        let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).await?;
        let endpoint = format!("https://{}", listener.local_addr()?);
        let (shutdown, receiver) = oneshot::channel();
        let requests = Arc::new(std::sync::Mutex::new(Vec::new()));
        let task = tokio::spawn(serve(
            listener,
            acceptor,
            pages,
            gate,
            Arc::clone(&requests),
            receiver,
        ));
        Ok(Self {
            endpoint,
            ca,
            shutdown: Some(shutdown),
            task: Some(task),
            requests,
        })
    }

    pub(super) fn request_tally(&self) -> Result<Vec<RequestTally>> {
        self.requests
            .lock()
            .map(|requests| requests.clone())
            .map_err(|_| anyhow::anyhow!("peer request tally lock was poisoned"))
    }

    pub(super) async fn stop(mut self) -> Result<()> {
        if let Some(shutdown) = self.shutdown.take() {
            let _closed = shutdown.send(());
        }
        let mut task = self.task.take().context("TLS peer task missing")?;
        match tokio::time::timeout(DEADLINE, &mut task).await {
            Ok(result) => result?,
            Err(error) => {
                task.abort();
                match task.await {
                    Err(join) if join.is_cancelled() => {}
                    Err(join) => return Err(join.into()),
                    Ok(result) => result?,
                }
                Err(error.into())
            }
        }
    }
}

impl Drop for Peer {
    fn drop(&mut self) {
        if let Some(task) = &self.task {
            task.abort();
        }
    }
}

#[tokio::test(start_paused = true)]
async fn timed_out_peer_shutdown_drops_the_serving_owner_before_returning() -> Result<()> {
    let (started, running) = oneshot::channel();
    let (dropped, mut released) = oneshot::channel();
    let task = tokio::spawn(async move {
        struct Owner(Option<oneshot::Sender<()>>);
        impl Drop for Owner {
            fn drop(&mut self) {
                if let Some(dropped) = self.0.take() {
                    let _receiver_closed = dropped.send(());
                }
            }
        }
        let _owner = Owner(Some(dropped));
        started
            .send(())
            .map_err(|_| anyhow::anyhow!("owner readiness receiver closed"))?;
        std::future::pending::<Result<()>>().await
    });
    running.await?;
    let peer = Peer {
        endpoint: String::new(),
        ca: PathBuf::new(),
        shutdown: None,
        task: Some(task),
        requests: Arc::new(std::sync::Mutex::new(Vec::new())),
    };
    let Err(error) = peer.stop().await else {
        return Err(anyhow::anyhow!(
            "the pending owner must hit the shutdown deadline"
        ));
    };
    anyhow::ensure!(
        error
            .downcast_ref::<tokio::time::error::Elapsed>()
            .is_some(),
        "{error:#}"
    );
    check_eq!(released.try_recv(), Ok(()));
    Ok(())
}

fn tls_acceptor(directory: &Path) -> Result<(TlsAcceptor, PathBuf)> {
    let mut parameters = CertificateParams::new(vec!["127.0.0.1".to_owned()])?;
    parameters.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    let ca_key = KeyPair::generate()?;
    let ca = parameters.self_signed(&ca_key)?;
    let issuer = rcgen::Issuer::from_params(&parameters, &ca_key);
    let key = KeyPair::generate()?;
    let leaf = CertificateParams::new(vec!["127.0.0.1".to_owned()])?.signed_by(&key, &issuer)?;
    let ca_path = directory.join("pagination-ca.pem");
    std::fs::write(&ca_path, ca.pem())?;
    let provider = Arc::new(tokio_rustls::rustls::crypto::aws_lc_rs::default_provider());
    let config = tokio_rustls::rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(
            vec![leaf.der().clone()],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der())),
        )?;
    Ok((TlsAcceptor::from(Arc::new(config)), ca_path))
}

async fn serve(
    listener: TcpListener,
    acceptor: TlsAcceptor,
    pages: Pages,
    mut gate: Option<Gate>,
    requests: Arc<std::sync::Mutex<Vec<RequestTally>>>,
    mut shutdown: oneshot::Receiver<()>,
) -> Result<()> {
    for _ in 0..32 {
        let (stream, _) = tokio::select! {
            _ = &mut shutdown => return Ok(()),
            result = listener.accept() => result?,
        };
        tokio::select! {
            _ = &mut shutdown => return Ok(()),
            result = tokio::time::timeout(
                DEADLINE,
                serve_connection(stream, &acceptor, pages, &mut gate, &requests),
            ) => result??,
        }
    }
    anyhow::bail!("pagination peer exhausted its fixed 32-request budget")
}

async fn serve_connection(
    stream: TcpStream,
    acceptor: &TlsAcceptor,
    pages: Pages,
    gate: &mut Option<Gate>,
    requests: &std::sync::Mutex<Vec<RequestTally>>,
) -> Result<()> {
    let mut tls = acceptor.accept(stream).await?;
    let request = read_request(&mut tls).await?;
    let route53 =
        request.method == "GET" && request.uri.path() == "/2013-04-01/trafficpolicyinstances";
    let tuple = if route53 {
        query_tuple(&request.uri)?
    } else {
        None
    };
    requests
        .lock()
        .map_err(|_| anyhow::anyhow!("peer request tally lock was poisoned"))?
        .push(request_tally(&request, route53, tuple)?);
    if route53
        && tuple == Some((None, "same.example.", "AAAA"))
        && let Some(checkpoint) = gate.take()
    {
        checkpoint
            .arrived
            .send(())
            .map_err(|_| anyhow::anyhow!("checkpoint observer dropped"))?;
        checkpoint.release.await?;
        return Ok(());
    }
    let (status, body) = page_response(&request, tuple, pages)?;
    let reply = format!(
        "HTTP/1.1 {status}\r\ncontent-type: text/xml\r\ncontent-length: {}\r\nconnection: close\r\nx-amzn-requestid: pagination-contract\r\n\r\n{body}",
        body.len()
    );
    tls.write_all(reply.as_bytes()).await?;
    Ok(())
}

fn request_tally(request: &Request, route53: bool, tuple: Tuple<'_>) -> Result<RequestTally> {
    if route53 {
        return Ok(RequestTally::TrafficPolicy(tuple.map(
            |(zone, name, kind)| (zone.map(str::to_owned), name.to_owned(), kind.to_owned()),
        )));
    }
    if request.method == "POST"
        && let Some(action) = form_fields(&request.body)?.get("Action")
    {
        return Ok(RequestTally::QueryAction((*action).to_owned()));
    }
    Ok(RequestTally::Other {
        method: request.method.clone(),
        path: request.uri.path().to_owned(),
    })
}

pub(super) fn assert_repeated_request_sequence(requests: &[RequestTally]) -> Result<u64> {
    const ZONE: &str = "Z0123456789ABCDEF";
    let prefix = vec![
        RequestTally::QueryAction("GetCallerIdentity".to_owned()),
        RequestTally::QueryAction("DescribeRegions".to_owned()),
        RequestTally::TrafficPolicy(None),
        RequestTally::TrafficPolicy(Some((
            Some(ZONE.to_owned()),
            "same.example.".to_owned(),
            "A".to_owned(),
        ))),
    ];
    let maximum = prefix
        .len()
        .checked_add(1)
        .context("request sequence bound overflow")?;
    ensure!(
        requests.len() >= prefix.len() && requests.len() <= maximum,
        "repeated-marker request count was outside the bounded 4..=5 sequence"
    );
    ensure!(
        requests.starts_with(&prefix),
        "repeated-marker peer observed an unexpected operation or marker sequence"
    );
    if requests.len() == maximum {
        ensure!(
            requests.get(prefix.len())
                == Some(&RequestTally::TrafficPolicy(Some((
                    Some(ZONE.to_owned()),
                    "same.example.".to_owned(),
                    "A".to_owned(),
                )))),
            "speculative request did not repeat the complete marker tuple"
        );
    }
    Ok(u64::try_from(requests.len())?)
}

struct Request {
    method: String,
    uri: http::Uri,
    body: String,
}

async fn read_request(stream: &mut tokio_rustls::server::TlsStream<TcpStream>) -> Result<Request> {
    let mut bytes = Vec::new();
    let mut buffer = [0_u8; 1024];
    for _ in 0..64 {
        let read = stream.read(&mut buffer).await?;
        ensure!(read > 0, "incomplete HTTP request");
        bytes.extend_from_slice(buffer.get(..read).context("HTTP read length overflow")?);
        if let Some(header_end) = bytes.windows(4).position(|window| window == b"\r\n\r\n")
            && let Some(request) = parse_request(&bytes, header_end)?
        {
            return Ok(request);
        }
    }
    anyhow::bail!("request exceeds the fixed 64-KiB bound")
}

fn parse_request(bytes: &[u8], header_end: usize) -> Result<Option<Request>> {
    let headers = std::str::from_utf8(
        bytes
            .get(..header_end)
            .context("HTTP headers out of bounds")?,
    )?;
    ensure!(
        headers.lines().any(|line| line
            .to_ascii_lowercase()
            .starts_with("authorization: aws4-hmac-sha256 ")),
        "unsigned request reached pagination service"
    );
    let line = headers.lines().next().context("missing request line")?;
    let mut parts = line.split_whitespace();
    let method = parts.next().context("missing HTTP method")?.to_owned();
    let target = parts.next().context("missing request target")?;
    ensure!(
        parts.next() == Some("HTTP/1.1") && parts.next().is_none(),
        "unexpected HTTP request version"
    );
    let content_length = headers
        .lines()
        .find_map(|item_line| {
            let (name, value) = item_line.split_once(':')?;
            name.eq_ignore_ascii_case("content-length")
                .then(|| value.trim().parse::<usize>())
        })
        .transpose()?;
    let inner_content_length = match content_length {
        Some(length) => length,
        None if matches!(method.as_str(), "GET" | "HEAD") => 0,
        None => anyhow::bail!("{method} request omitted Content-Length"),
    };
    let body_start = header_end
        .checked_add(4)
        .context("HTTP header length overflow")?;
    let body_end = body_start
        .checked_add(inner_content_length)
        .context("HTTP body length overflow")?;
    if bytes.len() < body_end {
        return Ok(None);
    }
    let body = std::str::from_utf8(
        bytes
            .get(body_start..body_end)
            .context("HTTP body out of bounds")?,
    )?
    .to_owned();
    Ok(Some(Request {
        method,
        uri: target.parse()?,
        body,
    }))
}

type Tuple<'a> = Option<(Option<&'a str>, &'a str, &'a str)>;

fn query_tuple(uri: &http::Uri) -> Result<Tuple<'_>> {
    let query = uri.query().context("Route 53 pagination query missing")?;
    let mut entries = query
        .split('&')
        .map(|pair| pair.split_once('=').context("malformed query pair"))
        .collect::<Result<BTreeMap<_, _>>>()?;
    ensure!(
        entries.remove("maxitems") == Some("5"),
        "Route 53 MaxItems request was not 5"
    );
    let zone = entries.remove("hostedzoneid");
    match (
        zone,
        entries.remove("trafficpolicyinstancename"),
        entries.remove("trafficpolicyinstancetype"),
    ) {
        (None, None, None) if entries.is_empty() => Ok(None),
        (matched_zone, Some(name), Some(kind)) if entries.is_empty() => {
            Ok(Some((matched_zone, name, kind)))
        }
        _ => anyhow::bail!("Route 53 request had an incomplete or unexpected marker tuple"),
    }
}

fn page_response(
    request: &Request,
    tuple: Tuple<'_>,
    pages: Pages,
) -> Result<(&'static str, String)> {
    if request.method == "POST" {
        let fields = form_fields(&request.body)?;
        return Ok(match fields.get("Action").copied() {
            Some("GetCallerIdentity") => ("200 OK", caller_identity()),
            Some("DescribeRegions") => ("200 OK", regions()),
            Some("DescribeInstances") => ec2_response(&fields, pages),
            _ => ("400 Bad Request", query_error("InvalidAction")),
        });
    }
    if request.method == "GET" && request.uri.path() == "/2013-04-01/trafficpolicyinstances" {
        return Ok(route53_response(tuple, pages));
    }
    Ok(("400 Bad Request", query_error("InvalidAction")))
}

fn form_fields(body: &str) -> Result<BTreeMap<&str, &str>> {
    let mut fields = BTreeMap::new();
    for entry in body.split('&') {
        let Some((key, value)) = entry.split_once('=') else {
            continue;
        };
        ensure!(
            fields.insert(key, value).is_none(),
            "duplicate form key {key}"
        );
    }
    Ok(fields)
}

fn caller_identity() -> String {
    format!(
        "<GetCallerIdentityResponse xmlns=\"https://sts.amazonaws.com/doc/2011-06-15/\"><GetCallerIdentityResult><Arn>arn:aws:iam::{ACCOUNT}:user/e2e</Arn><UserId>e2e</UserId><Account>{ACCOUNT}</Account></GetCallerIdentityResult><ResponseMetadata><RequestId>pagination-contract</RequestId></ResponseMetadata></GetCallerIdentityResponse>"
    )
}

fn regions() -> String {
    format!(
        "<DescribeRegionsResponse xmlns=\"http://ec2.amazonaws.com/doc/2016-11-15/\"><requestId>pagination-contract</requestId><regionInfo><item><regionName>{REGION}</regionName><endpoint>ec2.{REGION}.amazonaws.com</endpoint><optInStatus>opt-in-not-required</optInStatus></item></regionInfo></DescribeRegionsResponse>"
    )
}

fn route53_response(tuple: Tuple<'_>, pages: Pages) -> (&'static str, String) {
    let (instances, truncated, next) = match (tuple, pages) {
        (None, Pages::MissingRequired) => (
            vec![traffic_policy_instance(
                "tpi-not-committed",
                "must-not-commit.example.",
                "A",
            )],
            true,
            (Some("Z0123456789ABCDEF"), Some("incomplete.example."), None),
        ),
        (None, _) => (
            vec![
                traffic_policy_instance("tpi-alpha", "alpha.example.", "A"),
                traffic_policy_instance("tpi-beta", "beta.example.", "A"),
            ],
            true,
            (Some("Z0123456789ABCDEF"), Some("same.example."), Some("A")),
        ),
        (Some((Some("Z0123456789ABCDEF"), "same.example.", "A")), Pages::Repeated) => (
            vec![traffic_policy_instance("tpi-same-a", "same.example.", "A")],
            true,
            (Some("Z0123456789ABCDEF"), Some("same.example."), Some("A")),
        ),
        (Some((Some("Z0123456789ABCDEF"), "same.example.", "A")), _) => (
            vec![traffic_policy_instance("tpi-same-a", "same.example.", "A")],
            true,
            (None, Some("same.example."), Some("AAAA")),
        ),
        (Some((None, "same.example.", "AAAA")), _) => (
            vec![
                traffic_policy_instance("tpi-same-aaaa", "same.example.", "AAAA"),
                traffic_policy_instance("tpi-same-mx", "same.example.", "MX"),
            ],
            true,
            (Some("Z0123456789ABCDEF"), Some("zeta.example."), Some("A")),
        ),
        (Some((Some("Z0123456789ABCDEF"), "zeta.example.", "A")), _) => (
            vec![traffic_policy_instance("tpi-zeta", "zeta.example.", "A")],
            false,
            (None, None, None),
        ),
        _ => return ("400 Bad Request", route53_error("InvalidInput")),
    };
    let body = traffic_policy_page(&instances, truncated, next);
    ("200 OK", body)
}

fn traffic_policy_instance(id: &str, name: &str, kind: &str) -> String {
    format!(
        "<TrafficPolicyInstance><Id>{id}</Id><HostedZoneId>Z0123456789ABCDEF</HostedZoneId><Name>{name}</Name><TTL>300</TTL><State>Applied</State><Message></Message><TrafficPolicyId>policy-123</TrafficPolicyId><TrafficPolicyVersion>1</TrafficPolicyVersion><TrafficPolicyType>{kind}</TrafficPolicyType></TrafficPolicyInstance>"
    )
}

fn traffic_policy_page(
    instances: &[String],
    truncated: bool,
    next: (Option<&str>, Option<&str>, Option<&str>),
) -> String {
    let markers = [
        ("HostedZoneIdMarker", next.0),
        ("TrafficPolicyInstanceNameMarker", next.1),
        ("TrafficPolicyInstanceTypeMarker", next.2),
    ]
    .into_iter()
    .filter_map(|(field, value)| value.map(|item_value| format!("<{field}>{item_value}</{field}>")))
    .collect::<String>();
    format!(
        "<ListTrafficPolicyInstancesResponse xmlns=\"https://route53.amazonaws.com/doc/2013-04-01/\"><TrafficPolicyInstances>{}</TrafficPolicyInstances>{markers}<IsTruncated>{truncated}</IsTruncated><MaxItems>5</MaxItems></ListTrafficPolicyInstancesResponse>",
        instances.concat()
    )
}

fn ec2_response(fields: &BTreeMap<&str, &str>, pages: Pages) -> (&'static str, String) {
    if !matches!(pages, Pages::Ec2) || fields.get("MaxResults") != Some(&"1000") {
        return ("400 Bad Request", query_error("InvalidParameterValue"));
    }
    match fields.get("NextToken").copied() {
        None => (
            "200 OK",
            format!(
                "<DescribeInstancesResponse xmlns=\"http://ec2.amazonaws.com/doc/2016-11-15/\"><requestId>pagination-contract</requestId><reservationSet><item><ownerId>{ACCOUNT}</ownerId><instancesSet><item><instanceId>i-owned-one</instanceId><tagSet><item><key>Name</key><value>owned-one</value></item></tagSet></item><item><instanceId>i-owned-two</instanceId><tagSet><item><key>Name</key><value>owned-two</value></item></tagSet></item></instancesSet></item><item><ownerId>999999999999</ownerId><instancesSet><item><instanceId>i-foreign</instanceId><tagSet><item><key>Name</key><value>foreign</value></item></tagSet></item></instancesSet></item><item><ownerId>{ACCOUNT}</ownerId><instancesSet></instancesSet></item></reservationSet><nextToken>ec2-next</nextToken></DescribeInstancesResponse>"
            ),
        ),
        Some("ec2-next") => (
            "200 OK",
            format!(
                "<DescribeInstancesResponse xmlns=\"http://ec2.amazonaws.com/doc/2016-11-15/\"><requestId>pagination-contract</requestId><reservationSet><item><ownerId>{ACCOUNT}</ownerId><instancesSet><item><instanceId>i-owned-three</instanceId><tagSet><item><key>Name</key><value>owned-three</value></item></tagSet></item></instancesSet></item></reservationSet></DescribeInstancesResponse>"
            ),
        ),
        _ => ("400 Bad Request", query_error("InvalidNextToken")),
    }
}

fn query_error(code: &str) -> String {
    format!(
        "<Response><Errors><Error><Code>{code}</Code><Message>Invalid fixture request</Message></Error></Errors><RequestID>pagination-contract</RequestID></Response>"
    )
}

fn route53_error(code: &str) -> String {
    format!(
        "<ErrorResponse xmlns=\"https://route53.amazonaws.com/doc/2013-04-01/\"><Error><Type>Sender</Type><Code>{code}</Code><Message>Invalid fixture request</Message></Error><RequestId>pagination-contract</RequestId></ErrorResponse>"
    )
}
