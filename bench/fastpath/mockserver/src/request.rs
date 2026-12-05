//! Request head and body reading: the fields the mock routes on, SigV4 format checks, host
//! parsing and pagination parameters.

use crate::catalog::Wire;

/// Largest request body the mock reads. Real list requests are a few hundred bytes.
pub const MAX_BODY: usize = 1 << 20;

/// The request fields the mock uses. Owned, so the read buffer can be reused.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Head {
    pub method: String,
    /// Request target: path, then `?` and the query string.
    pub target: String,
    pub host: Option<String>,
    pub x_amz_target: Option<String>,
    pub authorization: Option<String>,
    pub amz_date: Option<String>,
    pub content_type: Option<String>,
    pub content_sha256: bool,
    /// `Accept-Encoding` lists gzip (and does not refuse it with `q=0`).
    pub accept_gzip: bool,
    pub content_length: usize,
    pub close: bool,
    pub chunked: bool,
}

/// Parses a complete request head from `buf`. Returns the head and its length.
pub fn parse_head(buf: &[u8]) -> Result<Option<(Head, usize)>, String> {
    let mut headers = [httparse::EMPTY_HEADER; 48];
    let mut req = httparse::Request::new(&mut headers);
    match req.parse(buf) {
        Ok(httparse::Status::Partial) => Ok(None),
        Err(e) => Err(format!("malformed request head: {e}")),
        Ok(httparse::Status::Complete(len)) => {
            let mut head = Head {
                method: req.method.unwrap_or("").to_owned(),
                target: req.path.unwrap_or("/").to_owned(),
                close: req.version == Some(0),
                ..Head::default()
            };
            for h in req.headers.iter() {
                let value = std::str::from_utf8(h.value).unwrap_or("").trim();
                let name = h.name;
                if name.eq_ignore_ascii_case("host") {
                    head.host = Some(value.to_owned());
                } else if name.eq_ignore_ascii_case("x-amz-target") {
                    head.x_amz_target = Some(value.to_owned());
                } else if name.eq_ignore_ascii_case("authorization") {
                    head.authorization = Some(value.to_owned());
                } else if name.eq_ignore_ascii_case("x-amz-date") {
                    head.amz_date = Some(value.to_owned());
                } else if name.eq_ignore_ascii_case("content-type") {
                    head.content_type = Some(value.to_owned());
                } else if name.eq_ignore_ascii_case("x-amz-content-sha256") {
                    head.content_sha256 = true;
                } else if name.eq_ignore_ascii_case("accept-encoding") {
                    head.accept_gzip = accepts_gzip(value);
                } else if name.eq_ignore_ascii_case("content-length") {
                    head.content_length = value
                        .parse()
                        .map_err(|_| "Content-Length is not a number".to_owned())?;
                } else if name.eq_ignore_ascii_case("connection") {
                    head.close |= value.eq_ignore_ascii_case("close");
                } else if name.eq_ignore_ascii_case("transfer-encoding") {
                    head.chunked = true;
                }
            }
            Ok(Some((head, len)))
        }
    }
}

/// Whether an `Accept-Encoding` value offers gzip: a `gzip` coding that is not `q=0`.
pub fn accepts_gzip(value: &str) -> bool {
    value.split(',').any(|item| {
        let mut parts = item.split(';');
        let coding = parts.next().unwrap_or("").trim();
        coding.eq_ignore_ascii_case("gzip")
            && !parts.any(|p| {
                let p = p.trim().replace(' ', "");
                p.eq_ignore_ascii_case("q=0") || p.eq_ignore_ascii_case("q=0.0")
            })
    })
}

/// The fields of a SigV4 `Authorization` header and `X-Amz-Date` that the mock checks.
#[derive(Debug, PartialEq, Eq)]
pub struct Signature {
    pub access_key: String,
    pub region: String,
    pub service: String,
    pub signed_headers: Vec<String>,
}

/// Checks that the request carries a well-formed SigV4 signature. The signature itself is
/// not verified: the mock has no secret to check it against.
pub fn check_sigv4(head: &Head) -> Result<Signature, String> {
    let auth = head
        .authorization
        .as_deref()
        .ok_or("request is not signed: no Authorization header")?;
    let rest = auth
        .strip_prefix("AWS4-HMAC-SHA256 ")
        .ok_or("Authorization is not AWS4-HMAC-SHA256")?;
    let (mut credential, mut signed, mut signature) = (None, None, None);
    for part in rest.split(',') {
        let part = part.trim();
        if let Some(v) = part.strip_prefix("Credential=") {
            credential = Some(v);
        } else if let Some(v) = part.strip_prefix("SignedHeaders=") {
            signed = Some(v);
        } else if let Some(v) = part.strip_prefix("Signature=") {
            signature = Some(v);
        }
    }
    let credential = credential.ok_or("Authorization has no Credential")?;
    let signed = signed.ok_or("Authorization has no SignedHeaders")?;
    let signature = signature.ok_or("Authorization has no Signature")?;

    let scope: Vec<&str> = credential.split('/').collect();
    let [access_key, date, region, service, terminator] = scope.as_slice() else {
        return Err("Credential scope does not have five parts".into());
    };
    if access_key.is_empty() || *terminator != "aws4_request" {
        return Err("Credential scope is malformed".into());
    }
    let amz_date = head
        .amz_date
        .as_deref()
        .ok_or("request has no X-Amz-Date")?;
    if !valid_amz_date(amz_date) || !amz_date.starts_with(date) {
        return Err("X-Amz-Date does not match the credential scope date".into());
    }
    if signature.len() != 64
        || !signature
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err("Signature is not 64 lowercase hex digits".into());
    }
    let signed_headers: Vec<String> = signed.split(';').map(|h| h.to_ascii_lowercase()).collect();
    if !signed_headers.iter().any(|h| h == "host") {
        return Err("SignedHeaders does not cover host".into());
    }
    if !signed_headers.iter().any(|h| h == "x-amz-date") {
        return Err("SignedHeaders does not cover x-amz-date".into());
    }
    Ok(Signature {
        access_key: (*access_key).to_owned(),
        region: (*region).to_owned(),
        service: (*service).to_owned(),
        signed_headers,
    })
}

/// `YYYYMMDDTHHMMSSZ`.
fn valid_amz_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 16
        && b[8] == b'T'
        && b[15] == b'Z'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 8 || i == 15 || c.is_ascii_digit())
}

/// Where a request's endpoint points: the endpoint prefix, and the region when the host has one.
#[derive(Debug, PartialEq, Eq)]
pub struct Endpoint {
    pub prefix: String,
    pub region: Option<String>,
}

/// `{prefix}.amazonaws.com` (global) or `{prefix}.{region}.amazonaws.com`, where the prefix
/// may have dots (`api.ecr`). A port is ignored.
pub fn parse_host(host: &str) -> Option<Endpoint> {
    let name = host.rsplit_once(':').map_or(host, |(h, _)| h);
    let stem = name.strip_suffix(".amazonaws.com")?;
    match stem.rsplit_once('.') {
        None if !stem.is_empty() => Some(Endpoint {
            prefix: stem.to_owned(),
            region: None,
        }),
        Some((prefix, region)) if !prefix.is_empty() && !region.is_empty() => Some(Endpoint {
            prefix: prefix.to_owned(),
            region: Some(region.to_owned()),
        }),
        _ => None,
    }
}

/// Form-encoded `key=value` pairs of a body, decoded.
pub fn form_value(body: &[u8], key: &str) -> Option<String> {
    body.split(|&c| c == b'&').find_map(|pair| {
        let (k, v) = split_once(pair, b'=')?;
        (percent_decode(k, true)? == key).then(|| percent_decode(v, true))?
    })
}

/// A query-string parameter, decoded.
pub fn query_value(target: &str, key: &str) -> Option<String> {
    let (_, query) = target.split_once('?')?;
    query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        (percent_decode(k.as_bytes(), false)? == key)
            .then(|| percent_decode(v.as_bytes(), false))?
    })
}

/// The value of a pagination or page-size parameter, wherever the protocol puts it.
pub fn param(head: &Head, body: &[u8], wire: &Wire) -> Result<Option<String>, String> {
    match wire {
        Wire::Query(name) => Ok(query_value(&head.target, name)),
        Wire::Form(name) => Ok(form_value(body, name)),
        Wire::Json(name) => {
            if body.is_empty() {
                return Ok(None);
            }
            let v: serde_json::Value =
                serde_json::from_slice(body).map_err(|e| format!("body is not JSON: {e}"))?;
            Ok(match v.get(name) {
                Some(serde_json::Value::String(s)) => Some(s.clone()),
                Some(serde_json::Value::Number(n)) => Some(n.to_string()),
                _ => None,
            })
        }
    }
}

/// `Action` of a form-encoded request, when the body is one.
pub fn form_action(head: &Head, body: &[u8]) -> Option<String> {
    let is_form = head
        .content_type
        .as_deref()
        .is_some_and(|t| t.starts_with("application/x-www-form-urlencoded"));
    if is_form {
        form_value(body, "Action")
    } else {
        None
    }
}

fn split_once(s: &[u8], sep: u8) -> Option<(&[u8], &[u8])> {
    let at = s.iter().position(|&c| c == sep)?;
    Some((&s[..at], &s[at + 1..]))
}

/// Percent-decodes `s`. `plus_is_space` applies form encoding. `None` on bad escapes or non-UTF-8.
pub fn percent_decode(s: &[u8], plus_is_space: bool) -> Option<String> {
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        match s[i] {
            b'%' => {
                let hex = s.get(i + 1..i + 3)?;
                let text = std::str::from_utf8(hex).ok()?;
                out.push(u8::from_str_radix(text, 16).ok()?);
                i += 3;
            }
            b'+' if plus_is_space => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATE: &str = "20261204T120000Z";

    fn signed_head(auth: &str) -> Head {
        Head {
            authorization: Some(auth.to_owned()),
            amz_date: Some(DATE.to_owned()),
            ..Head::default()
        }
    }

    fn good() -> String {
        format!(
            "AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20261204/us-east-1/ec2/aws4_request, \
             SignedHeaders=host;x-amz-date, Signature={}",
            "a".repeat(64)
        )
    }

    #[test]
    fn well_formed_signature_is_accepted_and_scope_read() {
        let sig = check_sigv4(&signed_head(&good())).unwrap();
        assert_eq!(sig.region, "us-east-1");
        assert_eq!(sig.service, "ec2");
        assert_eq!(sig.signed_headers, ["host", "x-amz-date"]);
    }

    #[test]
    fn missing_or_malformed_signatures_are_refused() {
        assert!(check_sigv4(&Head::default()).is_err());
        assert!(check_sigv4(&signed_head("Basic abc")).is_err());
        let short = good().replace(&"a".repeat(64), "abc");
        assert!(check_sigv4(&signed_head(&short)).is_err());
        let no_host = good().replace("host;", "");
        assert!(check_sigv4(&signed_head(&no_host)).is_err());
        let bad_date = Head {
            amz_date: Some("2026-12-04".into()),
            ..signed_head(&good())
        };
        assert!(check_sigv4(&bad_date).is_err());
    }

    #[test]
    fn hosts_split_into_prefix_and_region() {
        assert_eq!(
            parse_host("ec2.eu-west-1.amazonaws.com:443"),
            Some(Endpoint {
                prefix: "ec2".into(),
                region: Some("eu-west-1".into())
            })
        );
        assert_eq!(
            parse_host("route53.amazonaws.com"),
            Some(Endpoint {
                prefix: "route53".into(),
                region: None
            })
        );
        assert_eq!(parse_host("example.com"), None);
        assert_eq!(
            parse_host("api.ecr.us-east-2.amazonaws.com"),
            Some(Endpoint {
                prefix: "api.ecr".into(),
                region: Some("us-east-2".into())
            })
        );
        assert_eq!(parse_host(".amazonaws.com"), None);
    }

    #[test]
    fn parameters_come_from_form_query_and_json() {
        let form = b"Action=DescribeVolumes&NextToken=tok%2F%2B%3D%26%3C%22page-3%22&MaxResults=5";
        assert_eq!(
            form_value(form, "NextToken").as_deref(),
            Some("tok/+=&<\"page-3\"")
        );
        assert_eq!(form_value(form, "Missing"), None);
        let head = Head {
            target: "/2015-03-31/functions/?MaxItems=7&Marker=a%20b".into(),
            ..Head::default()
        };
        assert_eq!(
            param(&head, b"", &Wire::Query("MaxItems".into()))
                .unwrap()
                .as_deref(),
            Some("7")
        );
        assert_eq!(
            param(&head, b"", &Wire::Query("Marker".into()))
                .unwrap()
                .as_deref(),
            Some("a b")
        );
        let json = br#"{"NextToken":"x\"y","MaxResults":9}"#;
        let h = Head::default();
        assert_eq!(
            param(&h, json, &Wire::Json("NextToken".into()))
                .unwrap()
                .as_deref(),
            Some("x\"y")
        );
        assert_eq!(
            param(&h, json, &Wire::Json("MaxResults".into()))
                .unwrap()
                .as_deref(),
            Some("9")
        );
        assert!(param(&h, b"{", &Wire::Json("X".into())).is_err());
    }

    #[test]
    fn head_reads_routing_fields_and_partial_heads_wait() {
        let raw = b"POST / HTTP/1.1\r\nHost: ec2.us-east-1.amazonaws.com\r\nContent-Length: 4\r\nConnection: close\r\n\r\nbody";
        let (head, len) = parse_head(raw).unwrap().unwrap();
        assert_eq!(head.method, "POST");
        assert_eq!(head.content_length, 4);
        assert!(head.close);
        assert_eq!(&raw[len..], b"body");
        assert_eq!(parse_head(&raw[..20]).unwrap(), None);
    }

    #[test]
    fn accept_encoding_offers_gzip_unless_refused() {
        assert!(accepts_gzip("gzip"));
        assert!(accepts_gzip("deflate, gzip;q=0.8"));
        assert!(accepts_gzip("GZIP"));
        assert!(!accepts_gzip("identity"));
        assert!(!accepts_gzip("gzip;q=0"));
        assert!(!accepts_gzip(""));
    }
}
