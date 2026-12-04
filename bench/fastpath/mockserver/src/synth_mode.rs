//! `mockserver synth`: serves synthesized responses for the registry operations, routed by
//! the Host header, the operation named in the request, and the SigV4 scope.
//!
//! Usage: `mockserver synth --models DIR [--listen ADDR] [--cert-out PEM] [--no-tls]
//! [--resources N] [--regions-count K] [--latency-ms B] [--jitter-ms J] [--throttle P]
//! [--deny svc:Op]... [--disabled-region R]... [--seed S] [--threads T] [--stats]`.
//!
//! The first stdout line is `listening ADDR`. `GET /__expected` returns the rows a sweep must
//! load, `GET /__stats` the request counters. `--expected-out FILE` writes the same expectation
//! to a file at startup.

use crate::catalog::{ACCOUNT, Catalog, GLOBAL_REGION, Op, Scope};
use crate::faults::{FaultConfig, Faults, Stats};
use crate::reply::{
    Reply, error, region_items, replace_element_content, request_id, set_element_texts,
};
use crate::request::{self, Head, MAX_BODY, check_sigv4, parse_host};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use synth::{Protocol, SynthParams, parse_token};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};

/// Parsed command line.
#[derive(Debug)]
pub struct Config {
    pub models: PathBuf,
    pub listen: String,
    pub cert_out: Option<PathBuf>,
    pub tls: bool,
    pub resources: u64,
    pub regions: usize,
    pub faults: FaultConfig,
    pub seed: u64,
    pub threads: usize,
    pub stats: bool,
    /// Write the expected rows (`/__expected`) to this file at startup.
    pub expected_out: Option<PathBuf>,
}

/// Largest page count a request may produce (the synthesizer's own cap).
const MAX_PAGES: u64 = 10_000;

/// Parses the arguments after `synth`.
pub fn parse_args(args: &[String]) -> Result<Config, String> {
    let mut cfg = Config {
        models: PathBuf::new(),
        listen: "127.0.0.1:0".into(),
        cert_out: None,
        tls: true,
        resources: 10_000,
        regions: 17,
        faults: FaultConfig::default(),
        seed: 1,
        threads: 2,
        stats: false,
        expected_out: None,
    };
    let mut have_models = false;
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let mut value = |name: &str| -> Result<String, String> {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{name} needs a value"))
        };
        let num = |text: String, name: &str| -> Result<u64, String> {
            text.parse()
                .map_err(|_| format!("{name} must be a whole number"))
        };
        match flag.as_str() {
            "--models" => {
                cfg.models = value("--models")?.into();
                have_models = true;
            }
            "--listen" => cfg.listen = value("--listen")?,
            "--cert-out" => cfg.cert_out = Some(value("--cert-out")?.into()),
            "--no-tls" => cfg.tls = false,
            "--resources" => cfg.resources = num(value("--resources")?, "--resources")?,
            "--regions-count" => {
                cfg.regions = num(value("--regions-count")?, "--regions-count")? as usize
            }
            "--latency-ms" => cfg.faults.latency_ms = num(value("--latency-ms")?, "--latency-ms")?,
            "--jitter-ms" => cfg.faults.jitter_ms = num(value("--jitter-ms")?, "--jitter-ms")?,
            "--throttle" => {
                cfg.faults.throttle = value("--throttle")?
                    .parse()
                    .map_err(|_| "--throttle must be a number between 0 and 1".to_owned())?
            }
            "--deny" => cfg.faults.deny.push(value("--deny")?),
            "--disabled-region" => cfg.faults.disabled.push(value("--disabled-region")?),
            "--seed" => cfg.seed = num(value("--seed")?, "--seed")?,
            "--threads" => cfg.threads = num(value("--threads")?, "--threads")?.max(1) as usize,
            "--stats" => cfg.stats = true,
            "--expected-out" => cfg.expected_out = Some(value("--expected-out")?.into()),
            other => return Err(format!("unknown option {other}")),
        }
    }
    if !have_models {
        return Err("--models DIR is required".into());
    }
    if cfg.tls && cfg.cert_out.is_none() {
        return Err("TLS needs --cert-out PEM (or pass --no-tls)".into());
    }
    Ok(cfg)
}

/// Everything a connection needs, shared by all of them.
struct State {
    catalog: Catalog,
    faults: Faults,
    stats: Stats,
    seed: u64,
    requests: AtomicU64,
}

/// Runs the synth-driven mock until SIGINT or SIGTERM.
pub fn run(args: &[String]) -> Result<(), String> {
    let cfg = parse_args(args)?;
    let catalog = Catalog::load(&cfg.models, cfg.regions, cfg.resources)?;
    let faults = Faults::new(&cfg.faults, cfg.seed)?;
    if let Some(path) = &cfg.expected_out {
        let text = catalog.expected().to_string();
        std::fs::write(path, text + "\n").map_err(|e| format!("write {}: {e}", path.display()))?;
    }
    let acceptor = if cfg.tls {
        let path = cfg.cert_out.clone().unwrap_or_default();
        let prefixes: Vec<&str> = catalog.services.iter().map(|s| s.prefix.as_str()).collect();
        Some(tls_acceptor(&prefixes, &catalog.regions, &path)?)
    } else {
        None
    };
    let state = Arc::new(State {
        catalog,
        faults,
        stats: Stats::default(),
        seed: cfg.seed,
        requests: AtomicU64::new(0),
    });
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(cfg.threads)
        .enable_all()
        .build()
        .map_err(|e| format!("runtime: {e}"))?;
    let print_stats = cfg.stats;
    rt.block_on(async move {
        let listener = TcpListener::bind(&cfg.listen)
            .await
            .map_err(|e| format!("bind {}: {e}", cfg.listen))?;
        let local = listener.local_addr().map_err(|e| e.to_string())?;
        println!("listening {local}");
        let mut term = signal(SignalKind::terminate()).map_err(|e| e.to_string())?;
        let mut int = signal(SignalKind::interrupt()).map_err(|e| e.to_string())?;
        loop {
            tokio::select! {
                accepted = listener.accept() => match accepted {
                    Ok((sock, _)) => {
                        let _ = sock.set_nodelay(true);
                        let state = state.clone();
                        match acceptor.clone() {
                            Some(acceptor) => {
                                tokio::spawn(async move {
                                    if let Ok(tls) = acceptor.accept(sock).await {
                                        let _ = serve(tls, state).await;
                                    }
                                });
                            }
                            None => {
                                tokio::spawn(async move {
                                    let _ = serve(sock, state).await;
                                });
                            }
                        }
                    }
                    Err(_) => tokio::time::sleep(std::time::Duration::from_millis(10)).await,
                },
                _ = term.recv() => break,
                _ = int.recv() => break,
            }
        }
        if print_stats {
            eprintln!("{}", state.stats.snapshot());
        }
        Ok(())
    })
}

/// A self-signed certificate naming every host the mock serves: each `{prefix}.{region}`
/// pair, since some prefixes have two labels (`api.ecr`) that a wildcard cannot cover, and
/// each global `{prefix}.amazonaws.com`. Writes the PEM to `path` for `--ca-file`.
fn tls_acceptor(
    prefixes: &[&str],
    regions: &[String],
    path: &PathBuf,
) -> Result<tokio_rustls::TlsAcceptor, String> {
    let mut sans = vec!["localhost".to_owned(), "127.0.0.1".to_owned()];
    for prefix in prefixes {
        sans.push(format!("{prefix}.amazonaws.com"));
        sans.extend(
            regions
                .iter()
                .map(|r| format!("{prefix}.{r}.amazonaws.com")),
        );
    }
    let ck = rcgen::generate_simple_self_signed(sans).map_err(|e| format!("certificate: {e}"))?;
    std::fs::write(path, ck.cert.pem()).map_err(|e| format!("write {}: {e}", path.display()))?;
    eprintln!("certificate PEM written to {}", path.display());
    let key = rustls::pki_types::PrivateKeyDer::Pkcs8(ck.signing_key.serialize_der().into());
    let mut cfg = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(|e| format!("tls versions: {e}"))?
    .with_no_client_auth()
    .with_single_cert(vec![ck.cert.der().clone()], key)
    .map_err(|e| format!("tls certificate: {e}"))?;
    cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(tokio_rustls::TlsAcceptor::from(Arc::new(cfg)))
}

/// One keep-alive connection: read a request, answer it, repeat until the client closes.
async fn serve<S>(mut sock: S, state: Arc<State>) -> std::io::Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut buf: Vec<u8> = Vec::with_capacity(16 * 1024);
    loop {
        let (head, head_len) = loop {
            match request::parse_head(&buf) {
                Ok(Some(parsed)) => break parsed,
                Ok(None) => {}
                Err(e) => return reject(&mut sock, Reply::plain(400, &e)).await,
            }
            if buf.len() > 64 * 1024 {
                return reject(&mut sock, Reply::plain(431, "request head too large")).await;
            }
            if sock.read_buf(&mut buf).await? == 0 {
                return Ok(());
            }
        };
        if head.chunked {
            return reject(
                &mut sock,
                Reply::plain(400, "chunked request bodies are not supported"),
            )
            .await;
        }
        if head.content_length > MAX_BODY {
            return reject(&mut sock, Reply::plain(413, "request body too large")).await;
        }
        let total = head_len + head.content_length;
        while buf.len() < total {
            if sock.read_buf(&mut buf).await? == 0 {
                return Ok(());
            }
        }
        let reply = handle(&state, &head, &buf[head_len..total]);
        buf.drain(..total);
        if !head.target.starts_with("/__") {
            let delay = state.faults.latency();
            if !delay.is_zero() {
                tokio::time::sleep(delay).await;
            }
        }
        sock.write_all(&reply.frame(head.close)).await?;
        if head.close {
            return Ok(());
        }
    }
}

async fn reject<S: AsyncWrite + Unpin>(sock: &mut S, reply: Reply) -> std::io::Result<()> {
    sock.write_all(&reply.frame(true)).await
}

/// Answers one request. Pure apart from the counters: the caller applies the latency.
fn handle(st: &State, head: &Head, body: &[u8]) -> Reply {
    let path = head.target.split('?').next().unwrap_or("");
    if head.method == "GET" && path == "/__stats" {
        return Reply::json(200, &st.stats.snapshot());
    }
    if head.method == "GET" && path == "/__expected" {
        return Reply::json(200, &st.catalog.expected());
    }
    let counter = st.requests.fetch_add(1, Ordering::Relaxed);
    let rid = request_id(counter);
    let sig = match check_sigv4(head) {
        Ok(sig) => sig,
        Err(e) => {
            st.stats.unsigned.fetch_add(1, Ordering::Relaxed);
            return Reply::plain(403, &format!("mockserver: {e}"));
        }
    };
    let Some(ep) = head.host.as_deref().and_then(parse_host) else {
        return Reply::plain(404, "mockserver: Host is not an AWS endpoint");
    };
    let Some(svc) = st.catalog.service(&ep.prefix) else {
        return Reply::plain(404, "mockserver: no service for this host");
    };
    let model = &st.catalog.services[svc].model;
    let proto = model.protocol();
    let action = request::form_action(head, body);
    let op = match model.operation_for_request(
        &head.method,
        &head.target,
        head.x_amz_target.as_deref(),
        action.as_deref(),
    ) {
        Ok(op) => op.name.clone(),
        Err(e) => return Reply::plain(400, &format!("mockserver: {e}")),
    };
    let Some(idx) = st.catalog.find(&ep.prefix, &op) else {
        return Reply::plain(400, &format!("mockserver: {op} is not a served operation"));
    };
    let entry = &st.catalog.ops[idx];
    st.stats.count_op(&format!("{}:{}", ep.prefix, op));

    let scope = if entry.global {
        Scope::Global
    } else {
        let Some(label) = ep.region.as_deref() else {
            return error(
                proto,
                400,
                "InvalidParameterValue",
                "a regional operation needs a regional endpoint",
                &rid,
            );
        };
        match st.catalog.regions.iter().position(|r| r == label) {
            Some(i) => Scope::Region(i),
            None => return Reply::plain(404, "mockserver: region is not served"),
        }
    };
    let (region_label, signing_region) = match scope {
        Scope::Global => (GLOBAL_REGION, "us-east-1".to_owned()),
        Scope::Region(i) => (
            st.catalog.regions[i].as_str(),
            st.catalog.regions[i].clone(),
        ),
    };
    if sig.service != model.signing_name() || sig.region != signing_region {
        return Reply::plain(403, "mockserver: SigV4 scope does not match the endpoint");
    }
    if let Scope::Region(_) = scope
        && st.faults.disabled.contains(region_label)
    {
        st.stats.disabled.fetch_add(1, Ordering::Relaxed);
        let code = if proto == Protocol::Ec2Query {
            "AuthFailure"
        } else {
            "UnrecognizedClientException"
        };
        return error(
            proto,
            403,
            code,
            "the region is not enabled for this account",
            &rid,
        );
    }
    if st.faults.denied(&ep.prefix, &op) {
        st.stats.denied.fetch_add(1, Ordering::Relaxed);
        return error(proto, 403, "AccessDenied", "injected denial", &rid);
    }
    if st.faults.throttled() {
        st.stats.throttled.fetch_add(1, Ordering::Relaxed);
        return match proto {
            Protocol::Ec2Query => error(
                proto,
                503,
                "RequestLimitExceeded",
                "Request limit exceeded.",
                &rid,
            ),
            Protocol::AwsQuery | Protocol::RestXml => {
                error(proto, 400, "Throttling", "Rate exceeded", &rid)
            }
            _ => error(proto, 400, "ThrottlingException", "Rate exceeded", &rid),
        };
    }

    let total = st.catalog.items(entry, scope);
    let page = match paginate(head, body, entry, total) {
        Ok(page) => page,
        Err(e) => return error(proto, 400, "InvalidParameterValue", &e, &rid),
    };
    let seed = mix(st.seed, fnv(entry.table) ^ fnv(region_label) ^ fnv(&op));
    let params = SynthParams {
        items: page.items as usize,
        page: page.index as usize,
        pages: page.pages as usize,
        seed,
        items_path_override: entry.items_path,
    };
    let resp = match synth::respond(model, &op, &params) {
        Ok(resp) => resp,
        Err(e) => return Reply::plain(500, &format!("mockserver: synthesis failed: {e}")),
    };
    let body = match (ep.prefix.as_str(), op.as_str()) {
        ("ec2", "DescribeRegions") => {
            replace_element_content(&resp.body, "regionInfo", &region_items(&st.catalog.regions))
        }
        ("sts", "GetCallerIdentity") => {
            set_element_texts(&resp.body, "Account", &[ACCOUNT.to_owned()])
        }
        _ => resp.body,
    };
    Reply {
        status: resp.status,
        headers: resp.headers,
        body,
    }
}

/// The slice of a result set one response holds.
#[derive(Debug, PartialEq, Eq)]
struct Page {
    index: u64,
    pages: u64,
    items: u64,
}

/// Page the request asks for and how many items it holds. Non-paginated operations return
/// everything at once.
fn paginate(head: &Head, body: &[u8], op: &Op, total: u64) -> Result<Page, String> {
    if !op.paginated {
        return Ok(Page {
            index: 0,
            pages: 1,
            items: total,
        });
    }
    let requested = match &op.page_size {
        Some(wire) => request::param(head, body, wire)?
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|v| *v >= 1),
        None => None,
    };
    let mut size = requested.unwrap_or(op.default_page as u64);
    if let Some(max) = op.max_page {
        size = size.min(max as u64);
    }
    let size = size.max(1);
    let pages = total.div_ceil(size).max(1);
    if pages > MAX_PAGES {
        return Err(format!(
            "{pages} pages exceed the cap; request a larger page"
        ));
    }
    let index = match &op.token {
        None => 0,
        Some(wire) => match request::param(head, body, wire)? {
            None => 0,
            Some(token) => {
                let page = parse_token(&token)
                    .ok_or("the pagination token is not one this mock issued")?;
                if page as u64 >= pages {
                    return Err("the pagination token is past the last page".into());
                }
                page as u64
            }
        },
    };
    let items = if index + 1 < pages {
        size
    } else {
        total - index * size
    };
    Ok(Page {
        index,
        pages,
        items,
    })
}

/// FNV-1a over the bytes of `s`.
fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    })
}

/// Mixes two words into one seed.
fn mix(a: u64, b: u64) -> u64 {
    let mut z = a ^ b.rotate_left(29) ^ 0x9E37_79B9_7F4A_7C15;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn arguments_parse_with_defaults_and_repeats() {
        let cfg = parse_args(&args(&[
            "--models",
            "/m",
            "--no-tls",
            "--deny",
            "ec2:DescribeVolumes",
            "--deny",
            "iam:ListRoles",
            "--disabled-region",
            "ap-south-1",
            "--latency-ms",
            "50",
            "--jitter-ms",
            "20",
            "--stats",
        ]))
        .unwrap();
        assert!(!cfg.tls);
        assert_eq!(cfg.resources, 10_000);
        assert_eq!(cfg.regions, 17);
        assert_eq!(cfg.faults.deny.len(), 2);
        assert_eq!(cfg.faults.latency_ms, 50);
        assert!(cfg.stats);
    }

    #[test]
    fn bad_arguments_are_named() {
        assert!(
            parse_args(&args(&["--no-tls"]))
                .unwrap_err()
                .contains("--models")
        );
        assert!(
            parse_args(&args(&["--models", "/m"]))
                .unwrap_err()
                .contains("--cert-out")
        );
        assert!(parse_args(&args(&["--models", "/m", "--no-tls", "--bogus"])).is_err());
        assert!(parse_args(&args(&["--models", "/m", "--no-tls", "--resources", "x"])).is_err());
    }

    #[test]
    fn pages_split_items_exactly() {
        let op = Op {
            service: 0,
            name: "ListRoles".into(),
            table: "iam_list_roles",
            global: true,
            paginated: true,
            max_page: Some(1000),
            default_page: 100,
            items_path: None,
            token: Some(crate::catalog::Wire::Form("Marker".into())),
            page_size: Some(crate::catalog::Wire::Form("MaxItems".into())),
            fixed: None,
            weight: 1,
            items: Vec::new(),
            global_items: 0,
        };
        let head = Head::default();
        let first = paginate(&head, b"MaxItems=5000", &op, 2500).unwrap();
        assert_eq!(
            first,
            Page {
                index: 0,
                pages: 3,
                items: 1000
            }
        );
        let defaulted = paginate(&head, b"", &op, 2500).unwrap();
        assert_eq!(
            defaulted,
            Page {
                index: 0,
                pages: 25,
                items: 100
            }
        );
        let last = paginate(&head, b"MaxItems=1000&Marker=x", &op, 2500).unwrap_err();
        assert!(last.contains("not one this mock issued"));
        let token = synth::token_for(2);
        let body = format!("MaxItems=1000&Marker={}", percent_encode(&token));
        let page = paginate(&head, body.as_bytes(), &op, 2500).unwrap();
        assert_eq!(
            page,
            Page {
                index: 2,
                pages: 3,
                items: 500
            }
        );
        let empty = paginate(&head, b"", &op, 0).unwrap();
        assert_eq!(
            empty,
            Page {
                index: 0,
                pages: 1,
                items: 0
            }
        );
    }

    fn percent_encode(s: &str) -> String {
        s.bytes()
            .map(|b| {
                if b.is_ascii_alphanumeric() {
                    (b as char).to_string()
                } else {
                    format!("%{b:02X}")
                }
            })
            .collect()
    }

    #[test]
    fn seeds_depend_on_every_input() {
        assert_ne!(mix(1, fnv("a")), mix(1, fnv("b")));
        assert_ne!(mix(1, fnv("a")), mix(2, fnv("a")));
        assert_eq!(mix(5, fnv("x")), mix(5, fnv("x")));
    }
}
