use anyhow::{Context, Result, ensure};
use http::Uri;
use tokio::{io::AsyncReadExt, net::TcpStream};

use super::super::{REGION, fixture::LOGIN_SESSION_TOKEN};
use super::{Behavior, Request, Scenario, script::Phase};

const MAX_REQUEST_BYTES: usize = 32_768;
#[derive(Clone, Copy)]
pub(super) enum WireProtocol {
    Query,
    RestXml,
}

pub(super) fn wire_protocol(service: &str) -> Result<WireProtocol> {
    match service {
        "sts" | "ec2" => Ok(WireProtocol::Query),
        "s3" => Ok(WireProtocol::RestXml),
        _ => anyhow::bail!("unexpected AWS service protocol {service}"),
    }
}

fn protocol_error_document(code: &str, message: &str) -> String {
    format!(
        "<Response><Errors><Error><Code>{code}</Code><Message>{message}</Message></Error></Errors><RequestID>fleet-e2e</RequestID></Response>"
    )
}

fn rest_xml_error_document(code: &str, message: &str) -> String {
    format!(
        "<Error><Code>{code}</Code><Message>{message}</Message><RequestId>fleet-e2e</RequestId></Error>"
    )
}

fn error_document_for(protocol: WireProtocol, code: &str, message: &str) -> String {
    match protocol {
        WireProtocol::Query => protocol_error_document(code, message),
        WireProtocol::RestXml => rest_xml_error_document(code, message),
    }
}

fn response_headers(protocol: WireProtocol) -> (&'static str, &'static str) {
    match protocol {
        WireProtocol::Query => ("text/xml", "x-amzn-requestid"),
        WireProtocol::RestXml => ("application/xml", "x-amz-request-id"),
    }
}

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
    connection_id: usize,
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
            let body_start = end.checked_add(4).context("HTTP header length overflow")?;
            let headers = std::str::from_utf8(bytes.get(..end).context("HTTP header bounds")?)?;
            let body_length = match header(headers, "content-length") {
                Some(length) => length.parse::<usize>()?,
                None => 0,
            };
            let request_end = body_start
                .checked_add(body_length)
                .filter(|length| *length <= MAX_REQUEST_BYTES)
                .context("HTTP request length exceeds fixture bound")?;
            if bytes.len() >= request_end {
                ensure!(bytes.len() == request_end, "HTTP pipelining is unsupported");
                let body = std::str::from_utf8(
                    bytes
                        .get(body_start..request_end)
                        .context("HTTP body bounds")?,
                )?;
                return parse(headers, body, scenario, connection_id).map(Some);
            }
        }
        ensure!(
            bytes.len() <= MAX_REQUEST_BYTES,
            "HTTP request exceeds fixture bound"
        );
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

fn parse(headers: &str, body: &str, scenario: &Scenario, connection_id: usize) -> Result<Request> {
    let first = headers
        .lines()
        .next()
        .context("HTTP request line missing")?;
    let mut request_line = first.split_ascii_whitespace();
    let method = request_line.next().context("HTTP method missing")?;
    let target = request_line.next().context("HTTP target missing")?;
    ensure!(
        request_line.next() == Some("HTTP/1.1") && request_line.next().is_none(),
        "unexpected HTTP request version"
    );
    let uri = target.parse::<Uri>()?;
    let (account, region, service) = signing_identity(headers, scenario)?;
    let operation = operation(service.as_str(), method, &uri, body)?;
    let root = scenario.root_index(operation, region.as_str());
    ensure!(
        matches!(operation, "GetCallerIdentity" | "DescribeRegions") || root.is_some(),
        "operation outside fixture plan"
    );
    let page = root
        .map(|_| {
            page_number(
                service.as_str(),
                operation,
                region.as_str(),
                &uri,
                body,
                account.as_str(),
                scenario,
            )
        })
        .transpose()?;
    Ok(Request {
        account,
        region,
        service,
        operation: operation.to_owned(),
        connection_id,
        page,
        root,
        received: std::time::Instant::now(),
        reply_ready: None,
    })
}
fn signing_identity(headers: &str, scenario: &Scenario) -> Result<(String, String, String)> {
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
    let region = scope.next().context("signing region missing")?;
    ensure!(
        scenario.regions.iter().any(|value| value == region),
        "signing region outside fixture target"
    );
    let service = scope.next().context("signing service missing")?;
    ensure!(
        matches!(service, "sts" | "ec2" | "s3"),
        "unexpected signed AWS service"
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
    Ok((account.to_owned(), region.to_owned(), service.to_owned()))
}

fn operation(service: &str, method: &str, uri: &Uri, body: &str) -> Result<&'static str> {
    match (service, method, uri.path()) {
        ("sts", "POST", "/") if form_field(body, "Action")? == "GetCallerIdentity" => {
            ensure!(
                form_field(body, "Version")? == "2011-06-15",
                "STS API version changed"
            );
            Ok("GetCallerIdentity")
        }
        ("ec2", "POST", "/") => {
            ensure!(
                form_field(body, "Version")? == "2016-11-15",
                "EC2 API version changed"
            );
            match form_field(body, "Action")? {
                "DescribeInstances" => Ok("DescribeInstances"),
                "DescribeVolumes" => Ok("DescribeVolumes"),
                "DescribeRegions" => Ok("DescribeRegions"),
                _ => anyhow::bail!("unexpected EC2 query action"),
            }
        }
        ("s3", "GET", "/") => {
            ensure!(
                query_field(uri.query(), "x-id").is_none_or(|value| value == "ListBuckets"),
                "unexpected S3 operation"
            );
            Ok("ListBuckets")
        }
        _ => anyhow::bail!("unexpected AWS operation {service} {method} {}", uri.path()),
    }
}

fn page_number(
    service: &str,
    operation: &str,
    region: &str,
    uri: &Uri,
    body: &str,
    account: &str,
    scenario: &Scenario,
) -> Result<u16> {
    let token = match service {
        "ec2" => form_field_optional(body, "NextToken"),
        "s3" => query_field(uri.query(), "continuation-token"),
        _ => None,
    };
    let Some(token) = token else {
        return Ok(0);
    };
    let prefix = format!("next-{account}-{operation}-{region}-");
    let page = token
        .strip_prefix(&prefix)
        .context("pagination token belongs to another account, operation, or region")?
        .parse::<u16>()?;
    ensure!(
        page > 0 && page < scenario.pages,
        "pagination token out of bounds"
    );
    Ok(page)
}

fn form_field<'a>(form: &'a str, name: &str) -> Result<&'a str> {
    form_field_optional(form, name).with_context(|| format!("form field {name} missing"))
}

fn form_field_optional<'a>(form: &'a str, name: &str) -> Option<&'a str> {
    form.split('&')
        .filter_map(|field| field.split_once('='))
        .find_map(|(key, value)| (key == name).then_some(value))
}

fn query_field<'a>(query: Option<&'a str>, name: &str) -> Option<&'a str> {
    query?
        .split('&')
        .filter_map(|field| field.split_once('='))
        .find_map(|(key, value)| (key == name).then_some(value))
}

pub(super) fn respond(request: &Request, scenario: &Scenario) -> Result<Response> {
    if let Behavior::Scripted(script) = &scenario.behavior {
        return script.respond(request, scenario);
    }
    let protocol = wire_protocol(request.service.as_str())?;
    let denied = request.operation == "DescribeRegions"
        || matches!(&scenario.behavior, Behavior::DenyAfterFirstPage(account)
            if account == &request.account && request.page.is_some_and(|page| page > 0));
    let (status, body) = if denied {
        (
            "403 Forbidden",
            error_document_for(protocol, "AccessDenied", "fixture denies this scope"),
        )
    } else {
        ("200 OK", document(request, scenario, None)?)
    };
    encode(protocol, status, &body, None).map(Response::Bytes)
}

pub(super) fn document(
    request: &Request,
    scenario: &Scenario,
    phase: Option<Phase>,
) -> Result<String> {
    match request.operation.as_str() {
        "GetCallerIdentity" => {
            let account = match &scenario.behavior {
                Behavior::IdentityMismatch(mismatch) if mismatch == &request.account => {
                    "999999999999"
                }
                _ => &request.account,
            };
            Ok(format!(
                "<GetCallerIdentityResponse xmlns=\"https://sts.amazonaws.com/doc/2011-06-15/\"><GetCallerIdentityResult><Arn>arn:aws:iam::{account}:root</Arn><UserId>{account}</UserId><Account>{account}</Account></GetCallerIdentityResult><ResponseMetadata><RequestId>fleet-e2e</RequestId></ResponseMetadata></GetCallerIdentityResponse>"
            ))
        }
        "DescribeRegions" => regions_page(scenario),
        "DescribeInstances" => ec2_page(request, scenario, phase),
        "DescribeVolumes" => volume_page(request, scenario),
        "ListBuckets" => s3_page(request, scenario, phase),
        operation => anyhow::bail!("unexpected fixture operation {operation}"),
    }
}

fn regions_page(scenario: &Scenario) -> Result<String> {
    let regions = scenario
        .regions
        .iter()
        .map(|region| {
            format!(
                "<item><regionName>{region}</regionName><endpoint>ec2.{region}.amazonaws.com</endpoint><optInStatus>opt-in-not-required</optInStatus></item>"
            )
        })
        .collect::<String>();
    Ok(format!(
        "<DescribeRegionsResponse xmlns=\"http://ec2.amazonaws.com/doc/2016-11-15/\"><requestId>fleet-e2e</requestId><regionInfo>{regions}</regionInfo></DescribeRegionsResponse>"
    ))
}

fn ec2_page(request: &Request, scenario: &Scenario, phase: Option<Phase>) -> Result<String> {
    let page = request.page.context("EC2 page missing")?;
    let start = u32::from(page)
        .checked_mul(u32::from(scenario.rows))
        .context("EC2 item offset overflow")?;
    let phase = phase.filter(|_| request.account == crate::fleet_e2e::FIRST);
    let omitted = phase.is_some_and(|phase| {
        matches!(
            phase,
            Phase::ChangedMissing | Phase::DeniedMissing | Phase::SecondMiss | Phase::Blocked
        )
    });
    let changed =
        phase.is_some_and(|phase| !matches!(phase, Phase::InitialRetry | Phase::Unchanged));
    let instances = (0..u32::from(scenario.rows))
        .map(|offset| {
            let item = start.checked_add(offset).context("EC2 item index overflow")?;
            if omitted && item == 5 {
                return Ok(String::new());
            }
            let instance_id = format!("i-{item:08x}");
            let instance_type = if changed && item == 0 { "t3.small" } else { "t3.micro" };
            let tags = tag_xml(&scenario.payload);
            Ok(format!(
                "<item><instanceId>{instance_id}</instanceId><imageId>ami-00000000</imageId><instanceType>{instance_type}</instanceType><tagSet>{tags}</tagSet></item>"
            ))
        })
        .collect::<Result<String>>()?;
    let next = page.checked_add(1).context("EC2 page index overflow")?;
    let token = if next < scenario.pages {
        format!(
            "<nextToken>{}</nextToken>",
            cursor(&request.account, "DescribeInstances", &request.region, next)
        )
    } else {
        String::new()
    };
    Ok(format!(
        "<DescribeInstancesResponse xmlns=\"http://ec2.amazonaws.com/doc/2016-11-15/\"><requestId>fleet-e2e</requestId><reservationSet><item><reservationId>r-00000000</reservationId><ownerId>{}</ownerId><instancesSet>{instances}</instancesSet></item></reservationSet>{token}</DescribeInstancesResponse>",
        request.account
    ))
}
fn volume_page(request: &Request, scenario: &Scenario) -> Result<String> {
    let page = request.page.context("EC2 volume page missing")?;
    let start = u32::from(page)
        .checked_mul(u32::from(scenario.rows))
        .context("EC2 volume item offset overflow")?;
    let region_index = scenario
        .regions
        .iter()
        .position(|region| region == &request.region)
        .context("volume region missing")?;
    let volumes = (0..u32::from(scenario.rows))
        .map(|offset| {
            let item = start
                .checked_add(offset)
                .context("EC2 volume item index overflow")?;
            let volume_id = format!("vol-{region_index:02x}{item:08x}");
            let tags = tag_xml(&scenario.payload);
            Ok(format!(
                "<item><volumeId>{volume_id}</volumeId><size>8</size><snapshotId>snap-00000000</snapshotId><availabilityZone>{}a</availabilityZone><status>in-use</status><tagSet>{tags}</tagSet></item>",
                request.region
            ))
        })
        .collect::<Result<String>>()?;
    let next = page
        .checked_add(1)
        .context("EC2 volume page index overflow")?;
    let token = if next < scenario.pages {
        format!(
            "<nextToken>{}</nextToken>",
            cursor(&request.account, "DescribeVolumes", &request.region, next)
        )
    } else {
        String::new()
    };
    Ok(format!(
        "<DescribeVolumesResponse xmlns=\"http://ec2.amazonaws.com/doc/2016-11-15/\"><requestId>fleet-e2e</requestId><volumeSet>{volumes}</volumeSet>{token}</DescribeVolumesResponse>"
    ))
}

fn s3_page(request: &Request, scenario: &Scenario, _phase: Option<Phase>) -> Result<String> {
    let page = request.page.context("S3 page missing")?;
    let start = u32::from(page)
        .checked_mul(u32::from(scenario.rows))
        .context("S3 bucket offset overflow")?;
    let buckets = (0..u32::from(scenario.rows))
        .map(|offset| {
            let item = start.checked_add(offset).context("S3 bucket index overflow")?;
            Ok(format!(
                "<Bucket><Name>fleet-{}-bucket-{item:06}</Name><CreationDate>2024-01-01T00:00:00.000Z</CreationDate><BucketRegion>{REGION}</BucketRegion></Bucket>",
                request.account
            ))
        })
        .collect::<Result<String>>()?;
    let next = page.checked_add(1).context("S3 page index overflow")?;
    let token = if next < scenario.pages {
        format!(
            "<ContinuationToken>{}</ContinuationToken>",
            cursor(&request.account, "ListBuckets", &request.region, next)
        )
    } else {
        String::new()
    };
    Ok(format!(
        "<ListAllMyBucketsResult xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\"><Owner><ID>{}</ID><DisplayName>account-{}</DisplayName></Owner><Buckets>{buckets}</Buckets>{token}</ListAllMyBucketsResult>",
        request.account, request.account
    ))
}

fn tag_xml(payload: &str) -> String {
    if payload.is_empty() {
        return String::new();
    }
    format!("<item><key>fixture</key><value>{payload}</value></item>")
}

fn cursor(account: &str, operation: &str, region: &str, page: u16) -> String {
    format!("next-{account}-{operation}-{region}-{page}")
}

pub(super) fn error_document(protocol: WireProtocol, code: &str, message: &str) -> String {
    error_document_for(protocol, code, message)
}

pub(super) fn encode(
    protocol: WireProtocol,
    status: &str,
    body: &str,
    retry_after: Option<u16>,
) -> Result<String> {
    let (content_type, request_id) = response_headers(protocol);
    let retry_header =
        retry_after.map_or_else(String::new, |seconds| format!("retry-after: {seconds}\r\n"));
    Ok(format!(
        "HTTP/1.1 {status}\r\ncontent-type: {content_type}\r\ncontent-length: {}\r\nconnection: keep-alive\r\n{request_id}: fleet-e2e\r\n{retry_header}\r\n{body}",
        body.len()
    ))
}
