//! Responses the mock sends: protocol-correct error bodies, values the model cannot choose
//! (real region names, the account id), and the HTTP/1.1 framing.

use serde_json::json;
use synth::Protocol;

/// One HTTP response, before framing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn plain(status: u16, message: &str) -> Self {
        Self {
            status,
            headers: vec![("Content-Type".into(), "text/plain".into())],
            body: message.as_bytes().to_vec(),
        }
    }

    pub fn json(status: u16, body: &serde_json::Value) -> Self {
        Self {
            status,
            headers: vec![("Content-Type".into(), "application/json".into())],
            body: body.to_string().into_bytes(),
        }
    }

    /// Serializes the response with `Content-Length`. `close` adds `Connection: close`.
    pub fn frame(&self, close: bool) -> Vec<u8> {
        let mut out = self.head(close);
        out.extend_from_slice(&self.body);
        out
    }

    /// The status line and header block, through the blank line. The body is not included, so
    /// a shared body can be written after it without a copy.
    pub fn head(&self, close: bool) -> Vec<u8> {
        let mut out = Vec::with_capacity(256);
        out.extend_from_slice(
            format!("HTTP/1.1 {} {}\r\n", self.status, reason(self.status)).as_bytes(),
        );
        for (k, v) in &self.headers {
            out.extend_from_slice(format!("{k}: {v}\r\n").as_bytes());
        }
        out.extend_from_slice(format!("Content-Length: {}\r\n", self.body.len()).as_bytes());
        if close {
            out.extend_from_slice(b"Connection: close\r\n");
        }
        out.extend_from_slice(b"\r\n");
        out
    }
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        413 => "Payload Too Large",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        _ => "Status",
    }
}

/// An AWS error in the protocol's own format, so the client parses the code it would see
/// from AWS: JSON `__type`, awsQuery `<Error><Code>`, ec2Query `<Errors>`, restXml `<Error>`.
pub fn error(proto: Protocol, status: u16, code: &str, message: &str, request_id: &str) -> Reply {
    match proto {
        Protocol::AwsJson10 | Protocol::AwsJson11 | Protocol::RestJson1 => {
            let content_type = match proto {
                Protocol::AwsJson10 => "application/x-amz-json-1.0",
                Protocol::AwsJson11 => "application/x-amz-json-1.1",
                _ => "application/json",
            };
            Reply {
                status,
                headers: vec![
                    ("Content-Type".into(), content_type.into()),
                    ("x-amzn-ErrorType".into(), code.into()),
                    ("x-amzn-RequestId".into(), request_id.into()),
                ],
                body: json!({ "__type": code, "message": message })
                    .to_string()
                    .into_bytes(),
            }
        }
        Protocol::AwsQuery => xml(
            status,
            format!(
                "<ErrorResponse xmlns=\"https://iam.amazonaws.com/doc/2010-05-08/\"><Error>\
                 <Type>Sender</Type><Code>{code}</Code><Message>{message}</Message></Error>\
                 <RequestId>{request_id}</RequestId></ErrorResponse>"
            ),
        ),
        Protocol::Ec2Query => xml(
            status,
            format!(
                "<Response><Errors><Error><Code>{code}</Code><Message>{message}</Message>\
                 </Error></Errors><RequestID>{request_id}</RequestID></Response>"
            ),
        ),
        Protocol::RestXml => xml(
            status,
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Error><Code>{code}</Code>\
                 <Message>{message}</Message><RequestId>{request_id}</RequestId></Error>"
            ),
        ),
    }
}

fn xml(status: u16, text: String) -> Reply {
    Reply {
        status,
        headers: vec![("Content-Type".into(), "text/xml".into())],
        body: text.into_bytes(),
    }
}

/// Replaces the text of the n-th `<tag>` element with the n-th of `values`. Elements beyond
/// `values` keep their text. Used for the account id, which the model can only synthesize.
pub fn set_element_texts(body: &[u8], tag: &str, values: &[String]) -> Vec<u8> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let mut out = Vec::with_capacity(body.len());
    let mut rest = body;
    let mut n = 0;
    while let Some(at) = memchr::memmem::find(rest, open.as_bytes()) {
        let start = at + open.len();
        let Some(end) = memchr::memmem::find(&rest[start..], close.as_bytes()) else {
            break;
        };
        out.extend_from_slice(&rest[..start]);
        match values.get(n) {
            Some(v) => out.extend_from_slice(xml_escape(v).as_bytes()),
            None => out.extend_from_slice(&rest[start..start + end]),
        }
        out.extend_from_slice(close.as_bytes());
        rest = &rest[start + end + close.len()..];
        n += 1;
    }
    out.extend_from_slice(rest);
    out
}

/// The `regionInfo` items of a DescribeRegions response: one complete item per region, with
/// the endpoint AWS would report. The synthesized items may omit optional members, so the
/// list is written out whole.
pub fn region_items(regions: &[String]) -> String {
    regions
        .iter()
        .map(|r| {
            format!(
                "<item><regionName>{r}</regionName><regionEndpoint>ec2.{r}.amazonaws.com</regionEndpoint>\
                 <optInStatus>opt-in-not-required</optInStatus></item>"
            )
        })
        .collect()
}

/// Replaces the content of the first `<tag>` element with `inner`. Bodies without the element
/// are returned unchanged.
pub fn replace_element_content(body: &[u8], tag: &str, inner: &str) -> Vec<u8> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let Some(at) = memchr::memmem::find(body, open.as_bytes()) else {
        return body.to_vec();
    };
    let start = at + open.len();
    let Some(end) = memchr::memmem::find(&body[start..], close.as_bytes()) else {
        return body.to_vec();
    };
    let mut out = Vec::with_capacity(body.len() + inner.len());
    out.extend_from_slice(&body[..start]);
    out.extend_from_slice(inner.as_bytes());
    out.extend_from_slice(&body[start + end..]);
    out
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// A request id that looks like AWS's: 36 characters, from a counter.
pub fn request_id(counter: u64) -> String {
    format!(
        "{:08x}-0000-4000-8000-{:012x}",
        counter as u32,
        counter & 0xffff_ffff_ffff
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_error_carries_type_and_header() {
        let r = error(
            Protocol::AwsJson11,
            400,
            "ThrottlingException",
            "slow down",
            "id",
        );
        assert_eq!(r.status, 400);
        let v: serde_json::Value = serde_json::from_slice(&r.body).unwrap();
        assert_eq!(v["__type"], "ThrottlingException");
        assert!(
            r.headers
                .iter()
                .any(|(k, v)| k == "x-amzn-ErrorType" && v == "ThrottlingException")
        );
    }

    #[test]
    fn xml_errors_follow_each_protocol() {
        let q = error(Protocol::AwsQuery, 400, "Throttling", "m", "r");
        assert!(
            String::from_utf8_lossy(&q.body)
                .contains("<Error><Type>Sender</Type><Code>Throttling</Code>")
        );
        let e = error(Protocol::Ec2Query, 503, "RequestLimitExceeded", "m", "r");
        assert!(
            String::from_utf8_lossy(&e.body)
                .contains("<Errors><Error><Code>RequestLimitExceeded</Code>")
        );
        let x = error(Protocol::RestXml, 403, "AccessDenied", "m", "r");
        assert!(String::from_utf8_lossy(&x.body).contains("<Code>AccessDenied</Code>"));
    }

    #[test]
    fn element_texts_are_replaced_in_order_and_escaped() {
        let body = b"<r><regionName>x</regionName><regionName>y</regionName></r>";
        let out = set_element_texts(body, "regionName", &["us-east-1".into(), "a&b".into()]);
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "<r><regionName>us-east-1</regionName><regionName>a&amp;b</regionName></r>"
        );
    }

    #[test]
    fn frame_has_length_and_close() {
        let r = Reply::plain(403, "no");
        let framed = String::from_utf8(r.frame(true)).unwrap();
        assert!(framed.starts_with("HTTP/1.1 403 Forbidden\r\n"));
        assert!(framed.contains("Content-Length: 2\r\n"));
        assert!(framed.contains("Connection: close\r\n"));
        assert!(framed.ends_with("\r\n\r\nno"));
    }
}
