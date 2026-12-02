use anyhow::{Context, Result, ensure};
use serde_json::json;
use tokio::{io::AsyncReadExt, net::TcpStream};

use super::super::{REGION, fixture::LOGIN_SESSION_TOKEN};
use super::{Behavior, Request, Scenario};

pub(super) enum Response {
    Bytes(String),
    Blocked {
        gate: std::sync::Arc<super::script::Gate>,
        reply: Option<String>,
    },
}

pub(super) async fn read(
    stream: &mut tokio_rustls::server::TlsStream<TcpStream>,
    scenario: &Scenario,
) -> Result<Option<Request>> {
    let mut bytes = Vec::new();
    let mut buffer = [0_u8; 1024];
    for _ in 0..32 {
        let count = match stream.read(&mut buffer).await {
            Ok(count) => count,
            Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof && bytes.is_empty() => {
                return Ok(None);
            }
            Err(error) => return Err(error.into()),
        };
        if count == 0 {
            ensure!(bytes.is_empty(), "incomplete HTTP request");
            return Ok(None);
        }
        bytes.extend_from_slice(buffer.get(..count).context("HTTP read bounds")?);
        if let Some(end) = bytes.windows(4).position(|window| window == b"\r\n\r\n") {
            let headers = std::str::from_utf8(bytes.get(..end).context("HTTP header bounds")?)?;
            let request = parse(headers, scenario)?;
            ensure!(
                bytes.len() == end.saturating_add(4),
                "unexpected GET request body or pipelining"
            );
            return Ok(Some(request));
        }
    }
    anyhow::bail!("fixture request exceeds 32 KiB")
}

fn header<'a>(headers: &'a str, name: &str) -> Option<&'a str> {
    headers
        .lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.trim())
}

fn parse(headers: &str, scenario: &Scenario) -> Result<Request> {
    let first = headers
        .lines()
        .next()
        .context("HTTP request line missing")?;
    let target = first
        .strip_prefix("GET ")
        .and_then(|line| line.strip_suffix(" HTTP/1.1"))
        .context("expected native REST-JSON GET")?;
    let uri = target.parse::<http::Uri>()?;
    let authorization = header(headers, "authorization").context("SigV4 Authorization missing")?;
    let fields = authorization
        .strip_prefix("AWS4-HMAC-SHA256 ")
        .context("request must use SigV4")?;
    let credential = fields
        .split(',')
        .find_map(|field| field.trim().strip_prefix("Credential="))
        .context("signing credential missing")?;
    let mut scope = credential.split('/');
    let key = scope.next().context("signing key missing")?;
    let account = match key.strip_prefix("ASIAFLEET") {
        Some(account) => {
            ensure!(
                header(headers, "x-amz-security-token") == Some(LOGIN_SESSION_TOKEN),
                "temporary AWS Login credentials lost their session token"
            );
            account
        }
        None => key
            .strip_prefix("AKIAFLEET")
            .context("request did not use a fixture account profile")?,
    };
    ensure!(
        scenario.accounts.contains(account),
        "unknown fixture credential account"
    );
    let date = scope.next().context("credential date missing")?;
    ensure!(
        date.len() == 8 && date.bytes().all(|byte| byte.is_ascii_digit()),
        "credential date invalid"
    );
    ensure!(scope.next() == Some(REGION), "signing region changed");
    ensure!(
        scope.next() == Some("fleetfixture"),
        "signing service changed"
    );
    ensure!(
        scope.next() == Some("aws4_request") && scope.next().is_none(),
        "signing scope invalid"
    );
    let signature = fields
        .split(',')
        .find_map(|field| field.trim().strip_prefix("Signature="))
        .context("signature missing")?;
    ensure!(
        signature.len() == 64 && signature.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "signature invalid"
    );
    let root = match uri.path() {
        "/items" => Some(0),
        path if path.starts_with("/items/") => {
            let root = path
                .strip_prefix("/items/")
                .context("probe root path")?
                .parse::<u16>()?;
            ensure!(
                root > 0 && root < scenario.roots,
                "probe root outside catalog"
            );
            Some(root)
        }
        _ => None,
    };
    let page = if let Some(root) = root {
        Some(match uri.query() {
            None => 0,
            Some(query) => {
                let token = query
                    .strip_prefix("cursor=")
                    .context("unexpected query field")?;
                let prefix = cursor_prefix(account, root);
                let page = token
                    .strip_prefix(&prefix)
                    .context("cursor belongs to another account")?
                    .parse::<u16>()?;
                ensure!(
                    page > 0 && page < scenario.pages,
                    "cursor page out of bounds"
                );
                page
            }
        })
    } else {
        ensure!(uri.query().is_none(), "bootstrap query unexpected");
        None
    };
    Ok(Request {
        account: account.to_owned(),
        path: uri.path().to_owned(),
        page,
        root,
    })
}

pub(super) fn respond(request: &Request, scenario: &Scenario) -> Result<Response> {
    if let Behavior::Scripted(script) = &scenario.behavior {
        return script.respond(request, scenario);
    }
    let denied = request.path == "/regions"
        || matches!(&scenario.behavior, Behavior::DenyAfterFirstPage(account)
            if account == &request.account && request.page.is_some_and(|page| page > 0));
    let (status, body) = if denied {
        (
            "403 Forbidden",
            json!({"__type":"AccessDeniedException","message":"fixture denies this scope"}),
        )
    } else {
        let body = match request.path.as_str() {
            "/identity" => {
                let account = match &scenario.behavior {
                    Behavior::IdentityMismatch(account) if account == &request.account => {
                        "999999999999"
                    }
                    _ => &request.account,
                };
                json!({"Account":account})
            }
            _ if request.root.is_some() => page(request, scenario)?,
            _ => anyhow::bail!("unexpected fixture path {}", request.path),
        };
        ("200 OK", body)
    };
    let error = denied.then_some("AccessDeniedException");
    encode(status, &body, error, None).map(Response::Bytes)
}

pub(super) fn encode(
    status: &str,
    body: &serde_json::Value,
    error: Option<&str>,
    retry_after: Option<u16>,
) -> Result<String> {
    let body = serde_json::to_string(body)?;
    let error_header =
        error.map_or_else(String::new, |name| format!("x-amzn-errortype: {name}\r\n"));
    let retry_header =
        retry_after.map_or_else(String::new, |seconds| format!("retry-after: {seconds}\r\n"));
    Ok(format!(
        "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: keep-alive\r\nx-amzn-requestid: fleet-e2e\r\n{error_header}{retry_header}\r\n{body}",
        body.len()
    ))
}

pub(super) fn page(request: &Request, scenario: &Scenario) -> Result<serde_json::Value> {
    let page = request.page.context("item page missing")?;
    let root = request.root.context("item root missing")?;
    let start = u32::from(page)
        .checked_mul(u32::from(scenario.rows))
        .context("item offset overflow")?;
    let items = (0..u32::from(scenario.rows))
        .map(|offset| {
            let item = start.checked_add(offset).context("item index overflow")?;
            Ok(json!({
                "ItemId":if root == 0 { format!("item-{item:06}") } else { format!("root-{root:02}-item-{item:06}") },
                "Value":format!("account={} payload=abcdefghijklmnopqrstuvwxyz0123456789{}", request.account, scenario.payload)
            }))
        })
        .collect::<Result<Vec<_>>>()?;
    let next = page.checked_add(1).context("page index overflow")?;
    if next < scenario.pages {
        Ok(
            json!({"Items":items,"NextToken":format!("{}{next}", cursor_prefix(&request.account, root))}),
        )
    } else {
        Ok(json!({"Items":items}))
    }
}

fn cursor_prefix(account: &str, root: u16) -> String {
    if root == 0 {
        format!("next-{account}-")
    } else {
        format!("next-{account}-root{root}-")
    }
}
