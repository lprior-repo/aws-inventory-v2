//! Generated, allocation-free AWS list-operation client path:
//! request bytes -> SigV4 -> HTTP/1.1 -> single-pass decode -> PGCOPY tuples.

pub mod copy;
pub mod http;
pub mod json;
pub mod sigv4;
pub mod xml;

/// Whether this CPU has the SIMD backend: AVX2 (+BMI1/BMI2/POPCNT) on
/// x86_64, NEON on aarch64 (always present there). Cached after first call.
pub fn simd_supported() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        #[cfg(target_arch = "x86_64")]
        {
            std::is_x86_feature_detected!("avx2")
                && std::is_x86_feature_detected!("bmi1")
                && std::is_x86_feature_detected!("bmi2")
                && std::is_x86_feature_detected!("popcnt")
        }
        #[cfg(target_arch = "aarch64")]
        {
            true
        }
        #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
        {
            false
        }
    })
}

/// SIMD backend in use: supported by the CPU and not disabled with `FASTPATH_SIMD=0`.
pub fn simd_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        simd_supported() && std::env::var_os("FASTPATH_SIMD").is_none_or(|v| v != "0")
    })
}

/// Name of the scanner backend `decode_page` will use.
pub fn backend() -> &'static str {
    if !simd_enabled() {
        "portable (SWAR)"
    } else if cfg!(target_arch = "x86_64") {
        "AVX2"
    } else {
        "NEON"
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Page {
    pub rows: u32,
    pub has_token: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct OpMeta {
    pub operation: &'static str,
    pub service_endpoint_prefix: &'static str,
    pub signing_name: &'static str,
    /// Smithy protocol name, e.g. `awsQuery`.
    pub protocol: &'static str,
    pub method: &'static str,
    pub path: &'static str,
    pub target: Option<&'static str>,
    pub content_type: &'static str,
    pub paginated: bool,
    /// Page size the request defaults to (the model's range maximum).
    pub max_page_size: Option<i64>,
    /// Default table name, `<service>_<operation>` in snake case.
    pub table: &'static str,
}

/// One encoded request, without signing: `write_request` adds the headers
/// and the signature. Buffers are reused across calls.
#[derive(Debug, Default)]
pub struct RequestParts {
    pub method: &'static str,
    /// Path and query string.
    pub path: Vec<u8>,
    pub target: Option<&'static str>,
    pub content_type: &'static str,
    pub body: Vec<u8>,
}

pub type DecodePage =
    fn(&[u8], &mut copy::CopyBuf, &mut Vec<u8>, &[u8]) -> Result<Page, json::DecodeError>;
pub type DecodePageWith =
    fn(&[u8], &mut copy::CopyBuf, &mut Vec<u8>, &[u8], bool) -> Result<Page, json::DecodeError>;

/// Runtime view of one generated operation, so a sweep can drive any
/// operation without naming its module.
pub struct OpEntry {
    pub meta: OpMeta,
    pub columns: &'static [(&'static str, &'static str)],
    pub create_table: fn(&str) -> String,
    /// `COPY <table> (<quoted columns>) FROM STDIN BINARY`, matching the row layout.
    pub copy_statement: fn(&str) -> String,
    /// `input_token` is the continuation token from the previous page.
    pub encode_request: fn(Option<&[u8]>, &mut RequestParts),
    pub decode_page: DecodePage,
    pub decode_page_with: DecodePageWith,
}

include!(concat!(env!("OUT_DIR"), "/generated.rs"));

/// Write a complete signed HTTP/1.1 request for `meta` with `body` into `out`.
pub fn write_request(
    out: &mut Vec<u8>,
    meta: &OpMeta,
    host: &str,
    amz_date: &[u8; 16],
    body: &[u8],
    session_token: Option<&str>,
    signer: &mut sigv4::Signer,
) {
    use sigv4::Header;
    let mut headers: [Header<'_>; 5] = [
        Header {
            name: "content-type",
            value: meta.content_type.as_bytes(),
        },
        Header {
            name: "host",
            value: host.as_bytes(),
        },
        Header {
            name: "x-amz-date",
            value: amz_date,
        },
        Header {
            name: "",
            value: b"",
        },
        Header {
            name: "",
            value: b"",
        },
    ];
    let mut n = 3;
    if let Some(t) = session_token {
        headers[n] = Header {
            name: "x-amz-security-token",
            value: t.as_bytes(),
        };
        n += 1;
    }
    if let Some(t) = meta.target {
        headers[n] = Header {
            name: "x-amz-target",
            value: t.as_bytes(),
        };
        n += 1;
    }
    out.clear();
    out.extend_from_slice(meta.method.as_bytes());
    out.push(b' ');
    out.extend_from_slice(meta.path.as_bytes());
    out.extend_from_slice(b" HTTP/1.1\r\n");
    for h in &headers[..n] {
        out.extend_from_slice(h.name.as_bytes());
        out.extend_from_slice(b": ");
        out.extend_from_slice(h.value);
        out.extend_from_slice(b"\r\n");
    }
    out.extend_from_slice(b"content-length: ");
    json::write_i64(out, body.len() as i64);
    out.extend_from_slice(b"\r\nauthorization: ");
    signer.authorization(
        meta.method,
        meta.path,
        "",
        &headers[..n],
        body,
        amz_date,
        out,
    );
    out.extend_from_slice(b"\r\n\r\n");
    out.extend_from_slice(body);
}
