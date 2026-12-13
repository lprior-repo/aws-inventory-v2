use super::*;

pub(super) fn request_line(line: &str) -> Result<(Method, String)> {
    let mut parts = line.split_ascii_whitespace();
    let method = Method::from_bytes(
        parts
            .next()
            .context("proxy request method is missing")?
            .as_bytes(),
    )?;
    let target = parts.next().context("proxy request target is missing")?;
    ensure!(
        target.starts_with('/')
            && !target.starts_with("//")
            && parts.next() == Some("HTTP/1.1")
            && parts.next().is_none(),
        "proxy accepts only origin-form HTTP/1.1 requests"
    );
    Ok((method, target.to_owned()))
}

pub(super) fn request_headers<'a>(lines: impl Iterator<Item = &'a str>) -> Result<HeaderMap> {
    let mut headers = HeaderMap::new();
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            anyhow::bail!("proxy request header is malformed");
        };
        let name = HeaderName::from_bytes(name.trim().as_bytes())?;
        if hop_by_hop(&name) {
            continue;
        }
        let value = HeaderValue::from_bytes(value.trim().as_bytes())?;
        headers.append(name, value);
    }
    Ok(headers)
}

pub(super) fn hop_by_hop(name: &HeaderName) -> bool {
    [
        header::CONNECTION,
        header::TRANSFER_ENCODING,
        header::UPGRADE,
    ]
    .iter()
    .any(|value| name == value)
        || name.as_str().eq_ignore_ascii_case("keep-alive")
        || name.as_str().eq_ignore_ascii_case("proxy-connection")
        || name.as_str().eq_ignore_ascii_case("te")
        || name.as_str().eq_ignore_ascii_case("trailer")
}

pub(super) fn content_length(method: &Method, headers: &HeaderMap) -> Result<usize> {
    let Some(value) = headers.get(header::CONTENT_LENGTH) else {
        // A bodyless GET or HEAD may omit Content-Length, which means a zero-length body. Any other method must declare its length.
        ensure!(
            *method == Method::GET || *method == Method::HEAD,
            "AWS {method} request omitted Content-Length"
        );
        return Ok(0);
    };
    value
        .to_str()?
        .parse()
        .context("AWS request Content-Length is invalid")
}

pub(super) fn continuation_checkpoint(body: &[u8]) -> Option<ContinuationCheckpoint> {
    let action = if contains(body, b"Action=DescribeVpcs") {
        "DescribeVpcs"
    } else if contains(body, b"Action=DescribeSubnets") {
        "DescribeSubnets"
    } else {
        return None;
    };
    let token = form_urlencoded::parse(body)
        .find_map(|(name, value)| (name == "NextToken").then_some(value))?;
    (!token.is_empty()).then(|| ContinuationCheckpoint {
        action,
        token: token.as_bytes().to_vec(),
    })
}

#[test]
fn checkpoint_decodes_the_opaque_ec2_token_once() -> Result<()> {
    let observed = continuation_checkpoint(b"Action=DescribeVpcs&NextToken=a%2Bb%2Fc%3D%2520")
        .context("missing EC2 continuation")?;
    anyhow::ensure!(
        observed.token == b"a+b/c=%20",
        "opaque EC2 token was decoded incorrectly"
    );
    Ok(())
}

pub(super) fn contains(bytes: &[u8], needle: &[u8]) -> bool {
    bytes.windows(needle.len()).any(|window| window == needle)
}

pub(super) async fn write_response(
    stream: &mut tokio_rustls::server::TlsStream<TcpStream>,
    response: &http::Response<Bytes>,
) -> Result<()> {
    let status = response.status();
    let mut head = format!(
        "HTTP/1.1 {} {}\r\n",
        status.as_u16(),
        status
            .canonical_reason()
            .context("AWS response status has no reason")?
    )
    .into_bytes();
    for (name, value) in response.headers() {
        if hop_by_hop(name) || name == header::CONTENT_LENGTH {
            continue;
        }
        head.extend_from_slice(name.as_str().as_bytes());
        head.extend_from_slice(b": ");
        head.extend_from_slice(value.as_bytes());
        head.extend_from_slice(b"\r\n");
    }
    head.extend_from_slice(
        format!(
            "content-length: {}\r\nconnection: close\r\n\r\n",
            response.body().len()
        )
        .as_bytes(),
    );
    tokio::time::timeout(Duration::from_secs(5), stream.write_all(&head)).await??;
    tokio::time::timeout(Duration::from_secs(5), stream.write_all(response.body())).await??;
    Ok(())
}
