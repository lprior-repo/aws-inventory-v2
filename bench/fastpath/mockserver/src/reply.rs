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

/// How a response is framed on the wire. Chosen per request; the cache keeps one encoded
/// copy per combination.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Encoding {
    /// `Content-Encoding: gzip` (the client asked for it).
    pub gzip: bool,
    /// `Transfer-Encoding: chunked` instead of `Content-Length`.
    pub chunked: bool,
}

/// A response ready to send: body compressed and framed as its `Encoding` says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wire {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub chunked: bool,
}

impl Reply {
    /// Applies `encoding`. `seed` fixes the chunk sizes, so the same page always frames the
    /// same way.
    pub fn to_wire(&self, encoding: Encoding, seed: u64) -> Result<Wire, String> {
        let mut headers = self.headers.clone();
        let mut body = if encoding.gzip {
            headers.push(("Content-Encoding".into(), "gzip".into()));
            gzip(&self.body)?
        } else {
            self.body.clone()
        };
        if encoding.chunked {
            body = chunk_frame(&body, seed);
        }
        Ok(Wire {
            status: self.status,
            headers,
            body,
            chunked: encoding.chunked,
        })
    }
}

impl Wire {
    /// The status line and header block, through the blank line, with the framing header the
    /// body needs.
    pub fn head(&self, close: bool) -> Vec<u8> {
        let mut out = Vec::with_capacity(256);
        out.extend_from_slice(
            format!("HTTP/1.1 {} {}\r\n", self.status, reason(self.status)).as_bytes(),
        );
        for (k, v) in &self.headers {
            out.extend_from_slice(format!("{k}: {v}\r\n").as_bytes());
        }
        if self.chunked {
            out.extend_from_slice(b"Transfer-Encoding: chunked\r\n");
        } else {
            out.extend_from_slice(format!("Content-Length: {}\r\n", self.body.len()).as_bytes());
        }
        if close {
            out.extend_from_slice(b"Connection: close\r\n");
        }
        out.extend_from_slice(b"\r\n");
        out
    }
}

/// gzip of `body` at the default level.
pub fn gzip(body: &[u8]) -> Result<Vec<u8>, String> {
    use std::io::Write;
    let mut enc = flate2::write::GzEncoder::new(
        Vec::with_capacity(body.len() / 4 + 64),
        flate2::Compression::default(),
    );
    enc.write_all(body).map_err(|e| format!("gzip: {e}"))?;
    enc.finish().map_err(|e| format!("gzip: {e}"))
}

/// `body` as HTTP/1.1 chunked transfer coding. Chunk sizes come from a xorshift stream seeded
/// by `seed`: about a quarter of the chunks are 1 to 8 bytes, a quarter 1 to 64, the rest up
/// to 16 KiB, so both tiny and large chunks occur. The same seed gives the same framing.
pub fn chunk_frame(body: &[u8], seed: u64) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len() + body.len() / 128 + 16);
    let mut state = seed | 1;
    let mut rest = body;
    while !rest.is_empty() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let want = match state % 4 {
            0 => 1 + (state >> 8) % 8,
            1 => 1 + (state >> 8) % 64,
            _ => 1 + (state >> 8) % 16_384,
        } as usize;
        let n = want.min(rest.len());
        out.extend_from_slice(format!("{n:x}\r\n").as_bytes());
        out.extend_from_slice(&rest[..n]);
        out.extend_from_slice(b"\r\n");
        rest = &rest[n..];
    }
    out.extend_from_slice(b"0\r\n\r\n");
    out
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
/// from AWS. `service` is the endpoint prefix, used in the namespace of awsJson errors.
/// `prefixed` picks the awsJson `__type` form real services use for some errors (the
/// namespace before `#`).
///
/// restJson1 (Lambda, EKS, ...) sends the code only in the `x-amzn-ErrorType` header, as
/// `Code:http://internal.amazon.com/...`, and a body of `{"message": ...}` with no `__type`.
pub fn error(
    service: &str,
    proto: Protocol,
    status: u16,
    code: &str,
    message: &str,
    request_id: &str,
    prefixed: bool,
) -> Reply {
    match proto {
        Protocol::AwsJson10 | Protocol::AwsJson11 => {
            let content_type = match proto {
                Protocol::AwsJson10 => "application/x-amz-json-1.0",
                _ => "application/x-amz-json-1.1",
            };
            let typed = if prefixed {
                format!("com.amazonaws.{service}#{code}")
            } else {
                code.to_owned()
            };
            Reply {
                status,
                headers: vec![
                    ("Content-Type".into(), content_type.into()),
                    ("x-amzn-ErrorType".into(), code.into()),
                    ("x-amzn-RequestId".into(), request_id.into()),
                ],
                body: json!({ "__type": typed, "message": message })
                    .to_string()
                    .into_bytes(),
            }
        }
        Protocol::RestJson1 => Reply {
            status,
            headers: vec![
                ("Content-Type".into(), "application/json".into()),
                (
                    "x-amzn-ErrorType".into(),
                    format!("{code}:http://internal.amazon.com/coral/com.amazon.coral.service/"),
                ),
                ("x-amzn-RequestId".into(), request_id.into()),
            ],
            body: json!({ "message": message }).to_string().into_bytes(),
        },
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
            "x",
            Protocol::AwsJson11,
            400,
            "ThrottlingException",
            "slow down",
            "id",
            false,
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
        let q = error("x", Protocol::AwsQuery, 400, "Throttling", "m", "r", false);
        assert!(
            String::from_utf8_lossy(&q.body)
                .contains("<Error><Type>Sender</Type><Code>Throttling</Code>")
        );
        let e = error(
            "x",
            Protocol::Ec2Query,
            503,
            "RequestLimitExceeded",
            "m",
            "r",
            false,
        );
        assert!(
            String::from_utf8_lossy(&e.body)
                .contains("<Errors><Error><Code>RequestLimitExceeded</Code>")
        );
        let x = error("x", Protocol::RestXml, 403, "AccessDenied", "m", "r", false);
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

    /// Decodes chunked framing back to the payload, and returns the chunk sizes too.
    fn unchunk(framed: &[u8]) -> (Vec<u8>, Vec<usize>) {
        let mut out = Vec::new();
        let mut sizes = Vec::new();
        let mut rest = framed;
        loop {
            let line_end = rest
                .windows(2)
                .position(|w| w == b"\r\n")
                .expect("size line");
            let size = usize::from_str_radix(std::str::from_utf8(&rest[..line_end]).unwrap(), 16)
                .expect("hex size");
            rest = &rest[line_end + 2..];
            if size == 0 {
                assert_eq!(rest, b"\r\n", "terminator");
                return (out, sizes);
            }
            out.extend_from_slice(&rest[..size]);
            assert_eq!(&rest[size..size + 2], b"\r\n", "chunk end");
            sizes.push(size);
            rest = &rest[size + 2..];
        }
    }

    #[test]
    fn chunked_framing_round_trips_with_tiny_and_large_chunks() {
        let body: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        let framed = chunk_frame(&body, 7);
        let (decoded, sizes) = unchunk(&framed);
        assert_eq!(decoded, body);
        assert!(sizes.iter().any(|&n| n <= 8), "tiny chunks occur");
        assert!(sizes.iter().any(|&n| n > 4096), "large chunks occur");
        assert_eq!(chunk_frame(&body, 7), framed, "same seed, same framing");
        assert_ne!(chunk_frame(&body, 8), framed, "other seed, other framing");
        assert_eq!(unchunk(&chunk_frame(b"", 1)).0, b"");
    }

    #[test]
    fn gzip_wire_form_decodes_and_names_its_coding() {
        use std::io::Read;
        let reply = Reply::plain(200, &"row,".repeat(500));
        let wire = reply
            .to_wire(
                Encoding {
                    gzip: true,
                    chunked: true,
                },
                3,
            )
            .unwrap();
        assert!(wire.chunked);
        assert!(
            wire.headers
                .iter()
                .any(|(k, v)| k == "Content-Encoding" && v == "gzip")
        );
        let head = String::from_utf8(wire.head(false)).unwrap();
        assert!(head.contains("Transfer-Encoding: chunked\r\n"));
        assert!(!head.contains("Content-Length"));
        let (gzipped, _) = unchunk(&wire.body);
        assert!(gzipped.len() < 2000, "repetitive text compresses");
        let mut text = String::new();
        flate2::read::GzDecoder::new(&gzipped[..])
            .read_to_string(&mut text)
            .unwrap();
        assert_eq!(text, "row,".repeat(500));
    }

    #[test]
    fn plain_wire_form_keeps_content_length() {
        let wire = Reply::plain(200, "abc")
            .to_wire(
                Encoding {
                    gzip: false,
                    chunked: false,
                },
                0,
            )
            .unwrap();
        let head = String::from_utf8(wire.head(true)).unwrap();
        assert!(head.contains("Content-Length: 3\r\n"));
        assert!(!head.contains("Content-Encoding"));
        assert_eq!(wire.body, b"abc");
    }

    #[test]
    fn restjson_errors_carry_the_code_only_in_the_header() {
        let r = error(
            "lambda",
            Protocol::RestJson1,
            403,
            "AccessDeniedException",
            "not allowed",
            "id",
            true,
        );
        let header = r
            .headers
            .iter()
            .find(|(k, _)| k == "x-amzn-ErrorType")
            .map(|(_, v)| v.as_str())
            .unwrap();
        assert!(header.starts_with("AccessDeniedException:http://"));
        let body: serde_json::Value = serde_json::from_slice(&r.body).unwrap();
        assert_eq!(body, serde_json::json!({ "message": "not allowed" }));
    }

    #[test]
    fn awsjson_errors_keep_type_in_body_with_namespace_sometimes() {
        let plain = error(
            "dynamodb",
            Protocol::AwsJson10,
            400,
            "ValidationException",
            "m",
            "r",
            false,
        );
        let body: serde_json::Value = serde_json::from_slice(&plain.body).unwrap();
        assert_eq!(body["__type"], "ValidationException");
        let namespaced = error(
            "dynamodb",
            Protocol::AwsJson10,
            400,
            "ValidationException",
            "m",
            "r",
            true,
        );
        let body: serde_json::Value = serde_json::from_slice(&namespaced.body).unwrap();
        assert_eq!(body["__type"], "com.amazonaws.dynamodb#ValidationException");
    }
}
