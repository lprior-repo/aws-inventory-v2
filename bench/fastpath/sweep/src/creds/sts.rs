//! STS calls for the credential chain: AssumeRole, signed with the source credentials,
//! and AssumeRoleWithWebIdentity, which is unsigned. Both are blocking HTTPS POSTs made
//! on the credential thread, with bounded timeouts and response size. Request bodies,
//! tokens and keys never reach an error message: errors name the action and the STS
//! error code only.

use super::remote::{self, Target};
use super::{Loaded, Options, Source, parse_expiration};
use crate::{Error, Result};
use fastpath::sigv4::{self, Credentials, Header, Signer};
use std::io::Read;
use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

const API_VERSION: &str = "2011-06-15";
const CONNECT: Duration = Duration::from_secs(5);
const READ: Duration = Duration::from_secs(10);
/// Largest web identity token file. Tokens are a few kilobytes.
const MAX_TOKEN_FILE: u64 = 64 << 10;
/// Longest error code shown from an STS error body.
const MAX_CODE: usize = 64;
const FORM_TYPE: &str = "application/x-www-form-urlencoded; charset=utf-8";

/// Authenticate `credentials` with one signed GetCallerIdentity request.
pub(super) fn caller_identity(
    opts: &Options,
    region: &str,
    credentials: &Credentials,
) -> Result<String> {
    let body = form(&[("Action", "GetCallerIdentity"), ("Version", API_VERSION)]);
    let xml = call(opts, region, "GetCallerIdentity", &body, Some(credentials))?;
    let bad = || Error::Credentials("STS GetCallerIdentity returned no account".into());
    let text = std::str::from_utf8(&xml).map_err(|_| bad())?;
    let raw = element(text, "Account").ok_or_else(bad)?;
    let account = xml_text(raw).ok_or_else(bad)?;
    if account.len() != 12 || !account.bytes().all(|b| b.is_ascii_digit()) {
        return Err(bad());
    }
    Ok(account)
}

/// Credentials issued by STS, with their expiry as Unix seconds.
pub(super) struct Issued {
    pub(super) credentials: Credentials,
    pub(super) expires_at: i64,
}

impl Issued {
    pub(super) fn into_loaded(self, source: Source) -> Loaded {
        Loaded {
            credentials: self.credentials,
            source,
            expires_at: Some(self.expires_at),
        }
    }
}

/// AssumeRole, signed with `source`. `external_id` and `duration` are sent when set.
pub(super) fn assume_role(
    opts: &Options,
    region: &str,
    source: &Credentials,
    role_arn: &str,
    session: &str,
    external_id: Option<&str>,
    duration: Option<u32>,
) -> Result<Issued> {
    let duration = duration.map(|d| d.to_string());
    let mut pairs = vec![
        ("Action", "AssumeRole"),
        ("Version", API_VERSION),
        ("RoleArn", role_arn),
        ("RoleSessionName", session),
    ];
    if let Some(id) = external_id {
        pairs.push(("ExternalId", id));
    }
    if let Some(secs) = duration.as_deref() {
        pairs.push(("DurationSeconds", secs));
    }
    let body = form(&pairs);
    let xml = call(opts, region, "AssumeRole", &body, Some(source))?;
    parse_issued(&xml, "AssumeRole")
}

/// AssumeRoleWithWebIdentity. Unsigned: the token is the proof of identity.
pub(super) fn assume_role_with_web_identity(
    opts: &Options,
    region: &str,
    role_arn: &str,
    session: &str,
    token: &str,
) -> Result<Issued> {
    let body = form(&[
        ("Action", "AssumeRoleWithWebIdentity"),
        ("Version", API_VERSION),
        ("RoleArn", role_arn),
        ("RoleSessionName", session),
        ("WebIdentityToken", token),
    ]);
    let xml = call(opts, region, "AssumeRoleWithWebIdentity", &body, None)?;
    parse_issued(&xml, "AssumeRoleWithWebIdentity")
}

/// One STS POST to the root path. With `signer` set the request is SigV4-signed for
/// service `sts` in `region`; otherwise it is sent unsigned. Returns the 200 body.
fn call(
    opts: &Options,
    region: &str,
    action: &str,
    body: &str,
    signer: Option<&Credentials>,
) -> Result<Vec<u8>> {
    let (target, dial, tls) = endpoint(opts, region)?;
    let host = remote::host_header(&target);
    let amz = sigv4::amz_date(super::now_unix());
    let amz_text = std::str::from_utf8(&amz)
        .map_err(|_| Error::Credentials("the signing date is not ASCII".into()))?;
    let payload = sigv4::hex_sha256(body.as_bytes());
    let mut headers: Vec<(&str, &str)> =
        vec![("content-type", FORM_TYPE), ("x-amz-date", amz_text)];
    // Signed values live as long as this function; the wire headers borrow them.
    let authorization: String;
    let mut session_token = None;
    if let Some(creds) = signer {
        let token = creds.session_token.as_deref();
        let mut signed = vec![
            Header {
                name: "content-type",
                value: FORM_TYPE.as_bytes(),
            },
            Header {
                name: "host",
                value: host.as_bytes(),
            },
            Header {
                name: "x-amz-date",
                value: amz_text.as_bytes(),
            },
        ];
        if let Some(token) = token {
            signed.push(Header {
                name: "x-amz-security-token",
                value: token.as_bytes(),
            });
        }
        let mut signer_state = Signer::new(copy_credentials(creds), region, "sts");
        let mut out = Vec::with_capacity(256);
        signer_state.authorization("POST", &target.path, "", &signed, &payload, &amz, &mut out);
        authorization = String::from_utf8(out)
            .map_err(|_| Error::Credentials("the signature is not ASCII".into()))?;
        session_token = token;
        headers.push(("authorization", authorization.as_str()));
    }
    if let Some(token) = session_token {
        headers.push(("x-amz-security-token", token));
    }
    let reply = remote::request_with_authority(
        &target,
        dial.as_ref(),
        "POST",
        &headers,
        body.as_bytes(),
        tls.as_ref(),
        CONNECT,
        READ,
    )
    .map_err(|e| Error::Credentials(format!("STS {action} request failed: {e}")))?;
    if reply.status != 200 {
        return Err(Error::Credentials(format!(
            "STS {action} was refused: {} (HTTP {})",
            error_code(&reply.body),
            reply.status
        )));
    }
    Ok(reply.body)
}

fn copy_credentials(c: &Credentials) -> Credentials {
    Credentials {
        access_key_id: c.access_key_id.clone(),
        secret_access_key: c.secret_access_key.clone(),
        session_token: c.session_token.clone(),
    }
}

/// The regional STS endpoint, or the test override. The override is `http://` or
/// `https://` (the latter needs `Options::tls`); production always uses HTTPS.
fn endpoint(
    opts: &Options,
    region: &str,
) -> Result<(Target, Option<Target>, Option<Arc<rustls::ClientConfig>>)> {
    let Some(url) = &opts.sts_endpoint else {
        let tls = match &opts.tls {
            Some(config) => Arc::clone(config),
            None => default_tls()?,
        };
        let target = Target {
            host: format!("sts.{region}.amazonaws.com"),
            port: 443,
            path: "/".to_owned(),
        };
        let dial = opts
            .sts_connect_authority
            .as_ref()
            .map(|authority| {
                remote::parse_http(&format!("http://{authority}"))
                    .ok_or_else(|| Error::Endpoint("the STS dial authority is invalid".into()))
            })
            .transpose()?;
        let tls = if opts.sts_override_tls == Some(false) {
            None
        } else {
            Some(tls)
        };
        return Ok((target, dial, tls));
    };
    let (tls, plain, explicit_port) = match url.strip_prefix("https://") {
        Some(rest) => (true, format!("http://{rest}"), endpoint_has_port(rest)),
        None => match url.strip_prefix("http://") {
            Some(rest) => (false, url.clone(), endpoint_has_port(rest)),
            None => {
                return Err(Error::Endpoint(
                    "the STS test endpoint is not a valid URL".into(),
                ));
            }
        },
    };
    let mut target = remote::parse_http(&plain)
        .ok_or_else(|| Error::Endpoint("the STS test endpoint is not a valid URL".into()))?;
    if tls && !explicit_port {
        target.port = 443;
    }
    if target.path != "/" {
        return Err(Error::Endpoint(
            "the STS test endpoint must use the root path".into(),
        ));
    }
    let config = match (tls, &opts.tls) {
        (false, _) => None,
        (true, Some(config)) => Some(Arc::clone(config)),
        (true, None) => {
            return Err(Error::Endpoint(
                "an https STS test endpoint needs TLS roots".into(),
            ));
        }
    };
    Ok((target, None, config))
}

fn endpoint_has_port(rest: &str) -> bool {
    let authority = rest.split('/').next().unwrap_or_default();
    if let Some(after) = authority.strip_prefix('[') {
        return after
            .split_once(']')
            .is_some_and(|(_, tail)| tail.starts_with(':'));
    }
    authority
        .rsplit_once(':')
        .is_some_and(|(_, port)| !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()))
}

/// TLS for production STS calls: the system roots, loaded once per process.
fn default_tls() -> Result<Arc<rustls::ClientConfig>> {
    static SYSTEM: OnceLock<std::result::Result<Arc<rustls::ClientConfig>, String>> =
        OnceLock::new();
    SYSTEM
        .get_or_init(|| {
            let mut roots = rustls::RootCertStore::empty();
            roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
            if roots.is_empty() {
                return Err("the system has no usable root certificates".to_owned());
            }
            fastpath::http::tls_config(roots).map_err(|e| e.to_string())
        })
        .clone()
        .map_err(|m| Error::Credentials(format!("TLS for STS: {m}")))
}

/// Reads the web identity token from its file, bounded, and trimmed. The file is read
/// on every call so that a rotated token is picked up. The token is never printed.
pub(super) fn read_token_file(path: &Path) -> Result<String> {
    let file = std::fs::File::open(path).map_err(|e| {
        Error::Credentials(format!(
            "cannot open the web identity token file {}: {}",
            path.display(),
            e.kind()
        ))
    })?;
    let mut text = String::new();
    file.take(MAX_TOKEN_FILE + 1)
        .read_to_string(&mut text)
        .map_err(|e| {
            Error::Credentials(format!(
                "cannot read the web identity token file: {}",
                e.kind()
            ))
        })?;
    if text.len() as u64 > MAX_TOKEN_FILE {
        return Err(Error::Credentials(
            "the web identity token file is larger than 64 KiB".into(),
        ));
    }
    let token = text.trim();
    if token.is_empty() {
        return Err(Error::Credentials(
            "the web identity token file is empty".into(),
        ));
    }
    Ok(token.to_owned())
}

/// `application/x-www-form-urlencoded` as the STS query API takes it: RFC 3986
/// percent-encoding, so a space is `%20` and `+` is `%2B`.
pub(super) fn form(pairs: &[(&str, &str)]) -> String {
    let mut out = String::new();
    for (i, (key, value)) in pairs.iter().enumerate() {
        if i > 0 {
            out.push('&');
        }
        percent_encode(key, &mut out);
        out.push('=');
        percent_encode(value, &mut out);
    }
    out
}

fn percent_encode(text: &str, out: &mut String) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else {
            out.push('%');
            out.push(char::from(HEX[usize::from(b >> 4)]));
            out.push(char::from(HEX[usize::from(b & 15)]));
        }
    }
}

/// Reads the `<Credentials>` block of an AssumeRole or AssumeRoleWithWebIdentity answer.
/// All four fields are required; `SessionToken` may be absent.
fn parse_issued(body: &[u8], action: &str) -> Result<Issued> {
    let bad = |what: &str| Error::Credentials(format!("STS {action} returned {what}"));
    let text = std::str::from_utf8(body).map_err(|_| bad("a body that is not UTF-8"))?;
    let block = element(text, "Credentials").ok_or_else(|| bad("no Credentials element"))?;
    let field = |name: &str| -> Result<String> {
        let raw = element(block, name).ok_or_else(|| bad(&format!("no {name}")))?;
        xml_text(raw).ok_or_else(|| bad(&format!("a malformed {name}")))
    };
    let access_key_id = field("AccessKeyId")?;
    let secret_access_key = field("SecretAccessKey")?;
    let expiration = field("Expiration")?;
    let session_token = match element(block, "SessionToken") {
        Some(raw) => Some(xml_text(raw).ok_or_else(|| bad("a malformed SessionToken"))?),
        None => None,
    };
    if access_key_id.is_empty() || secret_access_key.is_empty() {
        return Err(bad("empty keys"));
    }
    let expires_at =
        parse_expiration(&expiration).ok_or_else(|| bad("an unreadable Expiration"))?;
    Ok(Issued {
        credentials: Credentials {
            access_key_id,
            secret_access_key,
            session_token: session_token.filter(|t| !t.is_empty()),
        },
        expires_at,
    })
}

/// The text between `<name>` and `</name>`. Attributes are not expected on these
/// elements, and the first closing tag ends the element.
fn element<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let start = text.find(&open)? + open.len();
    let end = text[start..].find(&close)? + start;
    Some(&text[start..end])
}

/// Decodes the five predefined XML entities and numeric character references. A raw `<`
/// means the text is not a leaf value, so the whole field is refused.
fn xml_text(raw: &str) -> Option<String> {
    if raw.contains('<') {
        return None;
    }
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        let semi = after.find(';').filter(|&i| i <= 12)?;
        out.push(entity(&after[..semi])?);
        rest = &after[semi + 1..];
    }
    out.push_str(rest);
    Some(out)
}

fn entity(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => {
            let digits = name.strip_prefix('#')?;
            let code = match digits.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => digits.parse::<u32>().ok()?,
            };
            char::from_u32(code)
        }
    }
}

/// The `Code` of an STS error body, when it is a short alphanumeric token. Anything
/// else is reported as `UnknownError`, so a hostile body cannot reach the message.
fn error_code(body: &[u8]) -> String {
    let text = String::from_utf8_lossy(body);
    let raw = element(&text, "Code").unwrap_or("");
    let plausible = !raw.is_empty()
        && raw.len() <= MAX_CODE
        && raw.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.');
    if plausible {
        raw.to_owned()
    } else {
        "UnknownError".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caller_identity_is_one_signed_sts_request() {
        let server = crate::creds::testkit::serve(|_| {
            (
                200,
                "<GetCallerIdentityResponse><GetCallerIdentityResult><Account>123456789012</Account></GetCallerIdentityResult></GetCallerIdentityResponse>".to_owned(),
            )
        });
        let credentials = Credentials {
            access_key_id: "AKIAEXAMPLE".to_owned(),
            secret_access_key: "secret".to_owned(),
            session_token: Some("session".to_owned()),
        };
        let opts = Options {
            sts_endpoint: Some(server.url.clone()),
            ..Options::default()
        };
        assert_eq!(
            caller_identity(&opts, "us-east-1", &credentials).expect("identity"),
            "123456789012"
        );
        let requests = server.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(
            requests[0].param("Action").as_deref(),
            Some("GetCallerIdentity")
        );
        assert!(requests[0].header("authorization").is_some());
        assert_eq!(requests[0].header("x-amz-security-token"), Some("session"));
    }

    #[test]
    fn form_values_are_rfc3986_encoded() {
        assert_eq!(
            form(&[("RoleArn", "arn:aws:iam::1:role/a b+c~d"), ("X", "é")]),
            "RoleArn=arn%3Aaws%3Aiam%3A%3A1%3Arole%2Fa%20b%2Bc~d&X=%C3%A9"
        );
    }

    #[test]
    fn xml_entities_and_numeric_references_are_decoded() {
        assert_eq!(xml_text("<nested/>"), None, "a raw '<' is not a leaf value");
        assert_eq!(
            xml_text("a&amp;b&quot;&apos;&#x2B;&#47;&#x1F600;").as_deref(),
            Some("a&b\"'+/\u{1F600}")
        );
        assert_eq!(xml_text("&nope;"), None);
        assert_eq!(xml_text("&#xD800;"), None);
    }

    #[test]
    fn error_codes_are_short_tokens_or_unknown() {
        assert_eq!(
            error_code(b"<ErrorResponse><Error><Code>AccessDenied</Code></Error></ErrorResponse>"),
            "AccessDenied"
        );
        assert_eq!(
            error_code(b"<Error><Code>a b\nc</Code></Error>"),
            "UnknownError"
        );
        assert_eq!(error_code(b"not xml"), "UnknownError");
    }
}
