//! Credentials from a container endpoint (ECS, EKS Pod Identity) and from the EC2
//! instance metadata service (IMDSv2), plus the blocking HTTP/1.1 client that every
//! credential call uses. Container and metadata endpoints are plain HTTP on link-local
//! or loopback addresses. STS (see `sts.rs`) is HTTPS, so the client also takes a TLS
//! configuration. Connect, read and body sizes are bounded everywhere.

use super::{Loaded, Source, parse_expiration};
use crate::{Error, Result};
use fastpath::sigv4::Credentials;
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, StreamOwned};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

/// Host of the ECS task-credential endpoint, used with `AWS_CONTAINER_CREDENTIALS_RELATIVE_URI`.
const ECS_HOST: &str = "169.254.170.2";
/// Pod Identity endpoints: IPv4 and IPv6 (`fd00:ec2::23`, reached as `[fd00:ec2::23]`).
const POD_IDENTITY_V4: &str = "169.254.170.23";
const POD_IDENTITY_V6: &str = "fd00:ec2::23";
/// Default instance metadata endpoint.
const IMDS_DEFAULT: &str = "http://169.254.169.254";
/// Fixed IMDS and container budgets. A laptop with no metadata service fails at the connect.
const CONNECT: Duration = Duration::from_secs(1);
const READ: Duration = Duration::from_secs(2);
/// Largest HTTP response read from a credential endpoint.
const MAX_RESPONSE: usize = 64 << 10;
/// Largest authorization token file.
const MAX_TOKEN_FILE: u64 = 4 << 10;

/// Where an HTTP request goes: host, port and the path to request.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Target {
    pub(super) host: String,
    pub(super) port: u16,
    pub(super) path: String,
}

/// Splits `http://host[:port][/path]`. Only plain HTTP is accepted: the endpoints
/// this module reaches are link-local or loopback.
pub(super) fn parse_http(url: &str) -> Option<Target> {
    let rest = url.strip_prefix("http://")?;
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    if url.chars().any(|c| c.is_control()) {
        return None;
    }
    if authority.is_empty() || authority.contains('@') || authority.contains(char::is_whitespace) {
        return None;
    }
    let (host, port) = if let Some(bracketed) = authority.strip_prefix('[') {
        let (host, after) = bracketed.split_once(']')?;
        let port = match after.strip_prefix(':') {
            Some(p) => p.parse().ok()?,
            None if after.is_empty() => 80,
            None => return None,
        };
        (host.to_owned(), port)
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) => (h.to_owned(), p.parse().ok()?),
            None => (authority.to_owned(), 80),
        }
    };
    if host.is_empty() {
        return None;
    }
    Some(Target {
        host,
        port,
        path: path.to_owned(),
    })
}

/// The `Host` header for a target: the bare host for the default ports 80 and 443, with
/// brackets around IPv6 literals. SigV4 signs this exact value.
pub(super) fn host_header(target: &Target) -> String {
    let host = if target.host.contains(':') {
        format!("[{}]", target.host)
    } else {
        target.host.clone()
    };
    if target.port == 80 || target.port == 443 {
        host
    } else {
        format!("{host}:{}", target.port)
    }
}

/// Whether a container endpoint may receive the authorization token: the link-local
/// ECS and Pod Identity addresses (IPv4 and the Pod Identity IPv6 one), or loopback for
/// local testing.
fn container_host_allowed(host: &str) -> bool {
    matches!(
        host,
        ECS_HOST | POD_IDENTITY_V4 | POD_IDENTITY_V6 | "localhost" | "127.0.0.1" | "::1"
    )
}

/// One response: status and body, with chunked framing removed.
#[derive(Debug)]
pub(super) struct Reply {
    pub(super) status: u16,
    pub(super) body: Vec<u8>,
}

/// One HTTP/1.1 GET or PUT over plain HTTP, with no body. See [`request_with`].
fn request(
    target: &Target,
    method: &str,
    headers: &[(&str, &str)],
    connect: Duration,
    read: Duration,
) -> std::io::Result<Reply> {
    request_with(target, method, headers, &[], None, connect, read)
}

/// One HTTP/1.1 request with `Connection: close`. With `tls` set the connection is
/// TLS, verified against that configuration's roots; the server name is `target.host`.
/// The timeouts apply to the connect and to each read and write, which covers the
/// handshake. Errors carry no request or response text.
pub(super) fn request_with(
    target: &Target,
    method: &str,
    headers: &[(&str, &str)],
    body: &[u8],
    tls: Option<&Arc<ClientConfig>>,
    connect: Duration,
    read: Duration,
) -> std::io::Result<Reply> {
    request_with_authority(target, None, method, headers, body, tls, connect, read)
}

/// As [`request_with`], with an optional dial authority while preserving the target's
/// Host header, TLS server name and request signature.
pub(super) fn request_with_authority(
    target: &Target,
    authority: Option<&Target>,
    method: &str,
    headers: &[(&str, &str)],
    body: &[u8],
    tls: Option<&Arc<ClientConfig>>,
    connect: Duration,
    read: Duration,
) -> std::io::Result<Reply> {
    check_head(target, headers)?;
    let mut tcp = connect_tcp(authority.unwrap_or(target), connect)?;
    tcp.set_read_timeout(Some(read))?;
    tcp.set_write_timeout(Some(read))?;
    match tls {
        None => exchange(&mut tcp, target, method, headers, body),
        Some(config) => {
            let name = ServerName::try_from(target.host.clone())
                .map_err(|_| std::io::Error::other("invalid TLS server name"))?;
            let conn = ClientConnection::new(Arc::clone(config), name)
                .map_err(|_| std::io::Error::other("TLS setup failed"))?;
            let mut stream = StreamOwned::new(conn, tcp);
            exchange(&mut stream, target, method, headers, body)
        }
    }
}

/// Refuses a path or header that a line break could split. The message names no value.
fn check_head(target: &Target, headers: &[(&str, &str)]) -> std::io::Result<()> {
    let line_break = |s: &str| s.bytes().any(|b| b == b'\r' || b == b'\n');
    if line_break(&target.path)
        || headers
            .iter()
            .any(|(name, value)| line_break(name) || line_break(value))
    {
        return Err(std::io::Error::other("header with a line break refused"));
    }
    Ok(())
}

/// Opens a TCP connection, trying every resolved address in order: `localhost` may
/// resolve to ::1 first while the endpoint listens only on 127.0.0.1 (or the reverse).
fn connect_tcp(target: &Target, connect: Duration) -> std::io::Result<TcpStream> {
    let unreachable = |what: std::io::ErrorKind| {
        std::io::Error::new(std::io::ErrorKind::NotConnected, format!("connect: {what}"))
    };
    let mut last = std::io::ErrorKind::NotFound;
    for addr in (target.host.as_str(), target.port)
        .to_socket_addrs()
        .map_err(|e| unreachable(e.kind()))?
    {
        match TcpStream::connect_timeout(&addr, connect) {
            Ok(stream) => return Ok(stream),
            Err(e) => last = e.kind(),
        }
    }
    Err(unreachable(last))
}

/// Writes the request on `stream` and reads the whole response, bounded by `MAX_RESPONSE`.
fn exchange<S: Read + Write>(
    stream: &mut S,
    target: &Target,
    method: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> std::io::Result<Reply> {
    let mut head = format!(
        "{method} {} HTTP/1.1\r\nHost: {}\r\nAccept: application/json\r\nConnection: close\r\nContent-Length: {}\r\n",
        target.path,
        host_header(target),
        body.len()
    );
    for (name, value) in headers {
        head.push_str(name);
        head.push_str(": ");
        head.push_str(value);
        head.push_str("\r\n");
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()?;
    // Read until the framing says the response is complete, not until the server closes.
    let mut raw = Vec::new();
    let mut chunk = [0_u8; 4096];
    loop {
        if response_complete(&raw) {
            break;
        }
        if raw.len() > MAX_RESPONSE {
            return Err(std::io::Error::other("response too large"));
        }
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => raw.extend_from_slice(&chunk[..n]),
            // A TLS peer that closes without close_notify ends a close-delimited body.
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof && !raw.is_empty() => break,
            Err(e) => return Err(e),
        }
    }
    if raw.len() > MAX_RESPONSE {
        return Err(std::io::Error::other("response too large"));
    }
    parse_reply(&raw)
}

/// Whether `raw` holds a whole response: the head, then either `Content-Length` bytes
/// or the final chunk. Without either, the response ends when the server closes.
fn response_complete(raw: &[u8]) -> bool {
    let Some(split) = raw.windows(4).position(|w| w == b"\r\n\r\n") else {
        return false;
    };
    let body = &raw[split + 4..];
    match framing(&raw[..split]) {
        Framing::Length(n) => body.len() >= n,
        // `dechunk` succeeds only once the zero-size last chunk has arrived.
        Framing::Chunked => dechunk(body).is_some(),
        Framing::Close => false,
    }
}

enum Framing {
    Length(usize),
    Chunked,
    Close,
}

/// The body framing named by a response head. `Transfer-Encoding: chunked` wins over
/// `Content-Length`, as RFC 9112 requires.
fn framing(head: &[u8]) -> Framing {
    let Ok(head) = std::str::from_utf8(head) else {
        return Framing::Close;
    };
    let mut length = None;
    let mut chunked = false;
    for line in head.lines().skip(1) {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        if name.eq_ignore_ascii_case("transfer-encoding")
            && value.to_ascii_lowercase().contains("chunked")
        {
            chunked = true;
        } else if name.eq_ignore_ascii_case("content-length") {
            length = value.parse::<usize>().ok().or(length);
        }
    }
    match (chunked, length) {
        (true, _) => Framing::Chunked,
        (false, Some(n)) => Framing::Length(n),
        (false, None) => Framing::Close,
    }
}

fn parse_reply(raw: &[u8]) -> std::io::Result<Reply> {
    let bad = || std::io::Error::other("malformed HTTP response");
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(bad)?;
    let head = std::str::from_utf8(&raw[..split]).map_err(|_| bad())?;
    let status: u16 = head
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|s| s.parse().ok())
        .ok_or_else(bad)?;
    let body = &raw[split + 4..];
    let body = match framing(&raw[..split]) {
        Framing::Chunked => dechunk(body).ok_or_else(bad)?,
        Framing::Length(n) if n <= body.len() => body[..n].to_vec(),
        Framing::Length(_) => return Err(bad()),
        Framing::Close => body.to_vec(),
    };
    Ok(Reply { status, body })
}

/// Decodes a chunked body. `None` when the framing is broken.
fn dechunk(mut rest: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let line_end = rest.windows(2).position(|w| w == b"\r\n")?;
        let size_text = std::str::from_utf8(&rest[..line_end]).ok()?;
        let size = usize::from_str_radix(size_text.split(';').next()?.trim(), 16).ok()?;
        rest = &rest[line_end + 2..];
        if size == 0 {
            return Some(out);
        }
        if rest.len() < size + 2 || out.len() + size > MAX_RESPONSE {
            return None;
        }
        out.extend_from_slice(&rest[..size]);
        rest = &rest[size + 2..];
    }
}

/// The credentials JSON both services return: `AccessKeyId`, `SecretAccessKey`,
/// optional `Token`, optional `Expiration`, and (IMDS) `Code`, which must be `Success`.
fn parse_credentials(body: &[u8], source: Source) -> Result<Loaded> {
    let bad = |what: &str| Error::Credentials(format!("{source} returned {what}"));
    let value: serde_json::Value =
        serde_json::from_slice(body).map_err(|_| bad("unusable JSON"))?;
    if let Some(code) = value.get("Code").and_then(serde_json::Value::as_str)
        && code != "Success"
    {
        return Err(bad("a non-success code"));
    }
    let field = |k: &str| {
        value
            .get(k)
            .and_then(serde_json::Value::as_str)
            .filter(|v| !v.is_empty())
            .map(str::to_owned)
    };
    let access_key_id = field("AccessKeyId").ok_or_else(|| bad("no AccessKeyId"))?;
    let secret_access_key = field("SecretAccessKey").ok_or_else(|| bad("no SecretAccessKey"))?;
    let expires_at = match field("Expiration") {
        Some(text) => Some(parse_expiration(&text).ok_or_else(|| bad("an unreadable Expiration"))?),
        None => None,
    };
    Ok(Loaded {
        credentials: Credentials {
            access_key_id,
            secret_access_key,
            session_token: field("Token"),
        },
        source,
        expires_at,
    })
}

/// The relative-URI endpoint for ECS: `http://169.254.170.2` plus the path. The
/// path must start with `/` and hold no whitespace.
fn relative_target(path: &str) -> Option<Target> {
    if !path.starts_with('/') || path.contains(char::is_whitespace) {
        return None;
    }
    parse_http(&format!("http://{ECS_HOST}{path}"))
}

/// Reads the bearer token from `AWS_CONTAINER_AUTHORIZATION_TOKEN`, or from the file
/// named by `AWS_CONTAINER_AUTHORIZATION_TOKEN_FILE`. Never printed.
fn authorization_token(get: &dyn Fn(&str) -> Option<String>) -> Result<Option<String>> {
    if let Some(token) = get("AWS_CONTAINER_AUTHORIZATION_TOKEN") {
        return Ok(Some(token));
    }
    let Some(path) = get("AWS_CONTAINER_AUTHORIZATION_TOKEN_FILE") else {
        return Ok(None);
    };
    let file = std::fs::File::open(&path).map_err(|e| {
        Error::Credentials(format!(
            "cannot open the container token file: {}",
            e.kind()
        ))
    })?;
    let mut text = String::new();
    file.take(MAX_TOKEN_FILE + 1)
        .read_to_string(&mut text)
        .map_err(|e| {
            Error::Credentials(format!(
                "cannot read the container token file: {}",
                e.kind()
            ))
        })?;
    if text.len() as u64 > MAX_TOKEN_FILE {
        return Err(Error::Credentials(
            "the container token file is too large".into(),
        ));
    }
    Ok(Some(text.trim().to_owned()))
}

/// ECS and EKS Pod Identity. `AWS_CONTAINER_CREDENTIALS_RELATIVE_URI` (ECS) wins over
/// `AWS_CONTAINER_CREDENTIALS_FULL_URI`. `None` when neither is set.
pub fn container_credentials(get: &dyn Fn(&str) -> Option<String>) -> Result<Option<Loaded>> {
    let target = if let Some(path) = get("AWS_CONTAINER_CREDENTIALS_RELATIVE_URI") {
        relative_target(&path).ok_or_else(|| {
            Error::Credentials(
                "AWS_CONTAINER_CREDENTIALS_RELATIVE_URI must be a path starting with /".into(),
            )
        })?
    } else if let Some(url) = get("AWS_CONTAINER_CREDENTIALS_FULL_URI") {
        if url.starts_with("https://") {
            return Err(Error::Credentials(
                "https container credential endpoints are not supported; use http on a link-local or loopback address".into(),
            ));
        }
        let target = parse_http(&url).ok_or_else(|| {
            Error::Credentials("AWS_CONTAINER_CREDENTIALS_FULL_URI is not an http URL".into())
        })?;
        if !container_host_allowed(&target.host) {
            return Err(Error::Credentials(
                "AWS_CONTAINER_CREDENTIALS_FULL_URI must name a link-local or loopback host".into(),
            ));
        }
        target
    } else {
        return Ok(None);
    };
    let source = Source::Container;
    let token = authorization_token(get)?;
    let headers: Vec<(&str, &str)> = token
        .as_deref()
        .map(|t| vec![("Authorization", t)])
        .unwrap_or_default();
    let reply = request(&target, "GET", &headers, CONNECT, READ)
        .map_err(|e| Error::Credentials(format!("container credentials endpoint: {}", e.kind())))?;
    if reply.status != 200 {
        return Err(Error::Credentials(format!(
            "container credentials endpoint returned HTTP {}",
            reply.status
        )));
    }
    parse_credentials(&reply.body, source).map(Some)
}

/// EC2 instance metadata with IMDSv2: a session token, then the role name, then the
/// role's credentials. `None` when the metadata service is not reachable (a laptop)
/// or no role is attached. `AWS_EC2_METADATA_DISABLED=true` skips it.
pub fn instance_credentials(get: &dyn Fn(&str) -> Option<String>) -> Result<Option<Loaded>> {
    if get("AWS_EC2_METADATA_DISABLED").is_some_and(|v| v.eq_ignore_ascii_case("true")) {
        return Ok(None);
    }
    let base = get("AWS_EC2_METADATA_SERVICE_ENDPOINT").unwrap_or_else(|| IMDS_DEFAULT.to_owned());
    let base = parse_http(&format!("{}/", base.trim_end_matches('/'))).ok_or_else(|| {
        Error::Credentials("AWS_EC2_METADATA_SERVICE_ENDPOINT is not an http URL".into())
    })?;
    let at = |path: &str| Target {
        host: base.host.clone(),
        port: base.port,
        path: path.to_owned(),
    };
    // Connect failures mean there is no metadata service here: nothing to report.
    let token = match request(
        &at("/latest/api/token"),
        "PUT",
        &[("X-aws-ec2-metadata-token-ttl-seconds", "21600")],
        CONNECT,
        READ,
    ) {
        Ok(reply) if reply.status == 200 => String::from_utf8(reply.body).map_err(|_| {
            Error::Credentials("instance metadata returned a token that is not text".into())
        })?,
        Ok(reply) => {
            return Err(Error::Credentials(format!(
                "instance metadata token request returned HTTP {}",
                reply.status
            )));
        }
        Err(e) if is_unreachable(&e) => return Ok(None),
        Err(e) => {
            return Err(Error::Credentials(format!(
                "instance metadata: {}",
                e.kind()
            )));
        }
    };
    let token_header = [("X-aws-ec2-metadata-token", token.trim())];
    let role = match request(
        &at("/latest/meta-data/iam/security-credentials/"),
        "GET",
        &token_header,
        CONNECT,
        READ,
    ) {
        Ok(reply) if reply.status == 200 => {
            let text = String::from_utf8_lossy(&reply.body).into_owned();
            match text.lines().next().map(str::trim).filter(|r| !r.is_empty()) {
                Some(role) => role.to_owned(),
                None => return Ok(None),
            }
        }
        Ok(reply) if reply.status == 404 => return Ok(None),
        Ok(reply) => {
            return Err(Error::Credentials(format!(
                "instance metadata role request returned HTTP {}",
                reply.status
            )));
        }
        Err(e) => {
            return Err(Error::Credentials(format!(
                "instance metadata: {}",
                e.kind()
            )));
        }
    };
    if !role
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"+=,.@-_".contains(&b))
    {
        return Err(Error::Credentials(
            "instance metadata returned an unusable role name".into(),
        ));
    }
    let path = format!("/latest/meta-data/iam/security-credentials/{role}");
    let reply = request(&at(&path), "GET", &token_header, CONNECT, READ)
        .map_err(|e| Error::Credentials(format!("instance metadata: {}", e.kind())))?;
    if reply.status != 200 {
        return Err(Error::Credentials(format!(
            "instance metadata credentials request returned HTTP {}",
            reply.status
        )));
    }
    parse_credentials(&reply.body, Source::InstanceMetadata).map(Some)
}

/// A failure to connect (or resolve) means no metadata service is here. A read
/// timeout after connecting is a real error and is reported.
fn is_unreachable(e: &std::io::Error) -> bool {
    e.kind() == std::io::ErrorKind::NotConnected
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::mpsc;

    /// Serves one canned response per request on a loopback port, in order. Each request
    /// is sent to the test as its head text. Returns the port.
    fn serve(responses: Vec<&'static str>) -> (u16, mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("addr").port();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for response in responses {
                let Ok((mut sock, _)) = listener.accept() else {
                    return;
                };
                let mut buf = Vec::new();
                let mut chunk = [0_u8; 1024];
                while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
                    match sock.read(&mut chunk) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => buf.extend_from_slice(&chunk[..n]),
                    }
                }
                let _ = tx.send(String::from_utf8_lossy(&buf).into_owned());
                let _ = sock.write_all(response.as_bytes());
            }
        });
        (port, rx)
    }

    fn ok(body: &'static str) -> &'static str {
        Box::leak(
            format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .into_boxed_str(),
        )
    }

    fn fake_env(pairs: Vec<(&'static str, String)>) -> impl Fn(&str) -> Option<String> {
        move |name: &str| {
            pairs
                .iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| v.clone())
        }
    }

    const CREDS: &str = r#"{"AccessKeyId":"ASIAEXAMPLE","SecretAccessKey":"secret-x","Token":"tok-x","Expiration":"2099-01-01T00:00:00Z"}"#;

    #[test]
    fn a_response_is_complete_at_its_content_length_even_if_the_server_stays_open() {
        // The server writes a whole response and keeps the connection open. The client must
        // not wait for the close: it has the framed body already.
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("addr").port();
        std::thread::spawn(move || {
            let Ok((mut sock, _)) = listener.accept() else {
                return;
            };
            let mut buf = [0_u8; 1024];
            let _ = sock.read(&mut buf);
            let _ = sock.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: keep-alive\r\n\r\n{}",
            );
            std::thread::sleep(Duration::from_secs(4));
        });
        let target = Target {
            host: "127.0.0.1".into(),
            port,
            path: "/".into(),
        };
        let started = std::time::Instant::now();
        let reply = request(&target, "GET", &[], CONNECT, READ).expect("reply");
        assert_eq!(reply.status, 200);
        assert_eq!(reply.body, b"{}");
        assert!(
            started.elapsed() < READ,
            "waited for the close: {:?}",
            started.elapsed()
        );
    }

    #[test]
    fn header_values_with_a_line_break_are_refused_before_any_connection() {
        let target = Target {
            host: "127.0.0.1".into(),
            port: 9,
            path: "/".into(),
        };
        let bad = request(
            &target,
            "GET",
            &[("Authorization", "token\r\nX-Injected: 1")],
            CONNECT,
            READ,
        )
        .expect_err("refused");
        assert!(bad.to_string().contains("line break"), "{bad}");
        assert!(
            request(
                &Target {
                    path: "/a\nb".into(),
                    ..target
                },
                "GET",
                &[],
                CONNECT,
                READ
            )
            .is_err()
        );
    }

    #[test]
    fn the_pod_identity_addresses_are_accepted_for_the_container_token() {
        assert!(container_host_allowed("169.254.170.23"));
        assert!(container_host_allowed("fd00:ec2::23"));
        assert!(container_host_allowed("169.254.170.2"));
        assert!(!container_host_allowed("203.0.113.9"));
        assert_eq!(
            parse_http("http://[fd00:ec2::23]/v1/credentials"),
            Some(Target {
                host: "fd00:ec2::23".into(),
                port: 80,
                path: "/v1/credentials".into(),
            })
        );
    }

    #[test]
    fn urls_split_into_host_port_and_path() {
        assert_eq!(
            parse_http("http://169.254.170.2/v2/creds?x=1"),
            Some(Target {
                host: "169.254.170.2".into(),
                port: 80,
                path: "/v2/creds?x=1".into()
            })
        );
        assert_eq!(parse_http("http://[::1]:9000").unwrap().host, "::1");
        assert!(parse_http("https://169.254.170.2/").is_none());
        assert!(parse_http("http://user@host/").is_none());
        assert!(parse_http("http:///path").is_none());
    }

    #[test]
    fn container_full_uri_is_fetched_with_the_authorization_token() {
        let (port, seen) = serve(vec![ok(CREDS)]);
        let get = fake_env(vec![
            (
                "AWS_CONTAINER_CREDENTIALS_FULL_URI",
                format!("http://127.0.0.1:{port}/creds"),
            ),
            ("AWS_CONTAINER_AUTHORIZATION_TOKEN", "Bearer abc".into()),
        ]);
        let loaded = container_credentials(&get).unwrap().unwrap();
        assert_eq!(loaded.source, Source::Container);
        assert_eq!(loaded.credentials.access_key_id, "ASIAEXAMPLE");
        assert_eq!(loaded.credentials.session_token.as_deref(), Some("tok-x"));
        assert!(loaded.expires_at.is_some());
        let head = seen.recv().unwrap();
        assert!(head.starts_with("GET /creds HTTP/1.1"), "{head}");
        assert!(head.contains("Authorization: Bearer abc"), "{head}");
    }

    #[test]
    fn container_token_can_come_from_a_file_and_is_trimmed() {
        let dir = std::env::temp_dir().join(format!("fastsweep-token-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("token");
        std::fs::write(&path, "file-token\n").expect("write");
        let (port, seen) = serve(vec![ok(CREDS)]);
        let get = fake_env(vec![
            (
                "AWS_CONTAINER_CREDENTIALS_FULL_URI",
                format!("http://localhost:{port}/c"),
            ),
            (
                "AWS_CONTAINER_AUTHORIZATION_TOKEN_FILE",
                path.display().to_string(),
            ),
        ]);
        container_credentials(&get).unwrap().unwrap();
        assert!(
            seen.recv()
                .unwrap()
                .contains("Authorization: file-token\r\n")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn container_endpoints_must_be_link_local_or_loopback_http() {
        let remote = fake_env(vec![(
            "AWS_CONTAINER_CREDENTIALS_FULL_URI",
            "http://example.com/creds".into(),
        )]);
        let err = container_credentials(&remote).err().unwrap();
        assert!(err.to_string().contains("link-local"), "{err}");
        let tls = fake_env(vec![(
            "AWS_CONTAINER_CREDENTIALS_FULL_URI",
            "https://127.0.0.1/creds".into(),
        )]);
        assert!(
            container_credentials(&tls)
                .err()
                .unwrap()
                .to_string()
                .contains("https")
        );
        let bad_rel = fake_env(vec![(
            "AWS_CONTAINER_CREDENTIALS_RELATIVE_URI",
            "no-slash".into(),
        )]);
        assert!(container_credentials(&bad_rel).is_err());
        assert_eq!(
            relative_target("/v2/credentials/abc").unwrap().host,
            ECS_HOST
        );
        assert!(container_credentials(&fake_env(vec![])).unwrap().is_none());
    }

    #[test]
    fn container_errors_report_status_only() {
        let (port, _seen) = serve(vec![
            "HTTP/1.1 403 Forbidden\r\nContent-Length: 6\r\nConnection: close\r\n\r\nsecret",
        ]);
        let get = fake_env(vec![(
            "AWS_CONTAINER_CREDENTIALS_FULL_URI",
            format!("http://127.0.0.1:{port}/c"),
        )]);
        let text = container_credentials(&get).err().unwrap().to_string();
        assert!(text.contains("HTTP 403"), "{text}");
        assert!(!text.contains("secret"), "{text}");
    }

    #[test]
    fn imds_v2_fetches_a_token_then_the_role_credentials() {
        let token_reply = ok("TOKEN-1");
        let role_reply = ok("my-role\n");
        let creds_reply = ok(CREDS);
        let (port, seen) = serve(vec![token_reply, role_reply, creds_reply]);
        let get = fake_env(vec![(
            "AWS_EC2_METADATA_SERVICE_ENDPOINT",
            format!("http://127.0.0.1:{port}"),
        )]);
        let loaded = instance_credentials(&get).unwrap().unwrap();
        assert_eq!(loaded.source, Source::InstanceMetadata);
        assert_eq!(loaded.credentials.access_key_id, "ASIAEXAMPLE");
        let first = seen.recv().unwrap();
        assert!(first.starts_with("PUT /latest/api/token"), "{first}");
        assert!(
            first.contains("X-aws-ec2-metadata-token-ttl-seconds: 21600"),
            "{first}"
        );
        let second = seen.recv().unwrap();
        assert!(
            second.starts_with("GET /latest/meta-data/iam/security-credentials/ "),
            "{second}"
        );
        assert!(
            second.contains("X-aws-ec2-metadata-token: TOKEN-1"),
            "{second}"
        );
        let third = seen.recv().unwrap();
        assert!(third.contains("/security-credentials/my-role "), "{third}");
    }

    #[test]
    fn imds_without_a_role_or_when_disabled_yields_nothing() {
        let (port, _seen) = serve(vec![
            ok("TOKEN-2"),
            "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        ]);
        let get = fake_env(vec![(
            "AWS_EC2_METADATA_SERVICE_ENDPOINT",
            format!("http://127.0.0.1:{port}"),
        )]);
        assert!(instance_credentials(&get).unwrap().is_none());
        let disabled = fake_env(vec![("AWS_EC2_METADATA_DISABLED", "true".into())]);
        assert!(instance_credentials(&disabled).unwrap().is_none());
    }

    #[test]
    fn a_silent_metadata_service_is_abandoned_after_the_read_budget() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("addr").port();
        let _hold = std::thread::spawn(move || {
            let accepted = listener.accept();
            std::thread::sleep(Duration::from_secs(4));
            drop(accepted);
        });
        let get = fake_env(vec![(
            "AWS_EC2_METADATA_SERVICE_ENDPOINT",
            format!("http://127.0.0.1:{port}"),
        )]);
        let started = std::time::Instant::now();
        let err = instance_credentials(&get).err().unwrap();
        assert!(
            started.elapsed() < Duration::from_secs(4),
            "took {:?}",
            started.elapsed()
        );
        assert!(err.to_string().contains("instance metadata"), "{err}");
    }

    #[test]
    fn chunked_bodies_are_decoded_and_broken_framing_is_refused() {
        assert_eq!(
            dechunk(b"4\r\nWiki\r\n5\r\npedia\r\n0\r\n\r\n").unwrap(),
            b"Wikipedia"
        );
        assert!(dechunk(b"zz\r\n").is_none());
        assert!(dechunk(b"10\r\nshort\r\n0\r\n\r\n").is_none());
        let reply = parse_reply(
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nok\r\n0\r\n\r\n",
        )
        .unwrap();
        assert_eq!((reply.status, reply.body.as_slice()), (200, &b"ok"[..]));
    }

    #[test]
    fn a_metadata_role_name_with_odd_characters_is_refused() {
        let (port, _seen) = serve(vec![ok("TOKEN-3"), ok("bad/../role")]);
        let get = fake_env(vec![(
            "AWS_EC2_METADATA_SERVICE_ENDPOINT",
            format!("http://127.0.0.1:{port}"),
        )]);
        let err = instance_credentials(&get).err().unwrap();
        assert!(err.to_string().contains("role name"), "{err}");
    }
}
