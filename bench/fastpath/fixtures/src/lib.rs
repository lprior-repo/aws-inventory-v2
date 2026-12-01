//! Deterministic Resource Explorer response fixtures shared by the mock
//! server and the benchmark. Bodies are compact JSON as AWS sends them and
//! deliberately include escapes, missing members, empty lists and nested
//! documents so every decoder path is exercised.

use std::fmt::Write as _;

pub const ACCOUNT: &str = "123456789012";
pub const PAGES: usize = 4;

/// Opaque continuation token for page `page` (1-based for the next page).
pub fn token(op: &str, items: usize, page: usize) -> String {
    // Real tokens are long opaque base64; keep the length and alphabet realistic.
    let mut t = format!("p{page}.{op}.{items}.");
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15 ^ (page as u64) ^ ((items as u64) << 20);
    while t.len() < 160 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        t.push(alphabet[(x % 64) as usize] as char);
    }
    t.push_str("==");
    t
}

/// Parse the page index out of a request token (`p{n}.`), or 0 for the first page.
pub fn page_of(token: Option<&[u8]>) -> usize {
    let Some(t) = token else { return 0 };
    let digits = t.iter().skip(1).take_while(|c| c.is_ascii_digit());
    digits.fold(0usize, |acc, d| acc * 10 + (d - b'0') as usize)
}

fn timestamp(i: usize, page: usize) -> String {
    let mut ms = (i * 37 + page * 11) % 900 + 101;
    if ms % 10 == 0 {
        ms += 1;
    }
    format!("2026-11-{:02}T{:02}:{:02}:{:02}.{ms:03}Z", 1 + (i % 28), (i * 7) % 24, (i * 13) % 60, (i * 17 + page) % 60)
}

pub fn list_views(items: usize, page: usize) -> String {
    let mut s = String::with_capacity(items * 100 + 256);
    s.push_str("{\"Views\":[");
    for i in 0..items {
        if i > 0 {
            s.push(',');
        }
        let n = page * items + i;
        write!(s, "\"arn:aws:resource-explorer-2:us-east-1:{ACCOUNT}:view/view-{n}/{:08x}-{:04x}-4{:03x}-a{:03x}-{:012x}\"", n * 2_654_435_761 % 0xffff_ffff, n % 0xffff, n % 0xfff, (n * 7) % 0xfff, n * 48_271).ok();
    }
    s.push(']');
    if page + 1 < PAGES {
        write!(s, ",\"NextToken\":\"{}\"", token("ListViews", items, page + 1)).ok();
    }
    s.push('}');
    s
}

const KINDS: &[(&str, &str, &str)] = &[
    ("ec2", "ec2:instance", "AWS::EC2::Instance"),
    ("s3", "s3:bucket", "AWS::S3::Bucket"),
    ("lambda", "lambda:function", "AWS::Lambda::Function"),
    ("iam", "iam:role", "AWS::IAM::Role"),
    ("rds", "rds:db", "AWS::RDS::DBInstance"),
];
const REGIONS: &[&str] = &["us-east-1", "eu-west-1", "ap-southeast-2", "us-west-2"];

pub fn list_resources(items: usize, page: usize) -> String {
    let mut s = String::with_capacity(items * 700 + 512);
    s.push_str("{\"Resources\":[");
    for i in 0..items {
        let n = page * items + i;
        let (service, rtype, cfn) = KINDS[n % KINDS.len()];
        let region = if service == "iam" { "global" } else { REGIONS[n % REGIONS.len()] };
        if i > 0 {
            s.push(',');
        }
        s.push('{');
        // Every 13th ARN uses an escaped solidus so text columns hit the unescape path.
        let slash = if n % 13 == 0 { "\\/" } else { "/" };
        write!(s, "\"Arn\":\"arn:aws:{service}:{region}:{ACCOUNT}:{rtype}{slash}res-{n:08x}{slash}{:016x}\"", (n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)).ok();
        if n % 7 != 0 {
            write!(s, ",\"CfnResourceType\":\"{cfn}\"").ok();
        }
        write!(s, ",\"LastReportedAt\":\"{}\"", timestamp(n, page)).ok();
        write!(s, ",\"OwningAccountId\":\"{ACCOUNT}\"").ok();
        s.push_str(",\"Properties\":[");
        if n % 11 != 0 {
            write!(s, "{{\"Data\":[{{\"Key\":\"Name\",\"Value\":\"{service}-{n}\"}},{{\"Key\":\"env\",\"Value\":\"{}\"}},{{\"Key\":\"team\",\"Value\":\"platform-{}\"}}", if n % 2 == 0 { "prod" } else { "staging" }, n % 9).ok();
            if n % 5 == 0 {
                s.push_str(",{\"Key\":\"note\",\"Value\":\"quote \\\" back\\\\slash caf\\u00e9 \\ud83d\\ude80\"}");
            }
            write!(s, "],\"LastReportedAt\":\"{}\",\"Name\":\"tags\"}}", timestamp(n + 3, page)).ok();
        }
        s.push(']');
        write!(s, ",\"Region\":\"{region}\",\"ResourceType\":\"{rtype}\",\"Service\":\"{service}\"}}").ok();
    }
    s.push(']');
    if page + 1 < PAGES {
        write!(s, ",\"NextToken\":\"{}\"", token("ListResources", items, page + 1)).ok();
    }
    s.push_str(",\"ViewArn\":\"arn:aws:resource-explorer-2:us-east-1:123456789012:view/default/0f0e0d0c-0b0a-4908-a706-050403020100\"}");
    s
}

pub fn body(op: &str, items: usize, page: usize) -> Option<String> {
    match op {
        "ListViews" => Some(list_views(items, page)),
        "ListResources" => Some(list_resources(items, page)),
        _ => None,
    }
}

/// Full HTTP/1.1 response bytes as the mock server sends them.
pub fn http_response(body: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 200 OK\r\nDate: Mon, 30 Nov 2026 12:00:00 GMT\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: keep-alive\r\nx-amzn-RequestId: 6a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}
