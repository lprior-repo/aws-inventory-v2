//! SigV4 signing with a cached signing key and reusable buffers.
//!
//! Per request this costs two SHA-256 hashes (payload, canonical request) and
//! one HMAC-SHA256 (signature); the four-HMAC key derivation runs once per
//! UTC day/region/service. Paths must already be canonical (the generated
//! JSON-protocol paths are constant ASCII like `/ListResources`).

use ring::{digest, hmac};

pub struct Credentials {
    pub access_key_id: String,
    pub secret_access_key: String,
    pub session_token: Option<String>,
}

pub struct Signer {
    creds: Credentials,
    region: String,
    service: String,
    day: [u8; 8],
    key: hmac::Key,
    scope: Vec<u8>,
    canonical: Vec<u8>,
    signed: Vec<u8>,
    /// SHA-256 state after the constant canonical-request prefix (method,
    /// path, query and the headers sorted before `x-amz-date`).
    prefix: Vec<u8>,
    prefix_ctx: Option<digest::Context>,
    /// HMAC state after the constant string-to-sign prefix for one second.
    sts_date: [u8; 16],
    sts_ctx: Option<hmac::Context>,
}

const HEX: &[u8; 16] = b"0123456789abcdef";
const UPPER: &[u8; 16] = b"0123456789ABCDEF";

/// Lower-case hex SHA-256 of `data`, on the stack: the payload hash of a request.
pub fn hex_sha256(data: &[u8]) -> [u8; 64] {
    let mut out = [0u8; 64];
    for (i, &b) in digest::digest(&digest::SHA256, data)
        .as_ref()
        .iter()
        .enumerate()
    {
        out[2 * i] = HEX[(b >> 4) as usize];
        out[2 * i + 1] = HEX[(b & 15) as usize];
    }
    out
}

#[inline(always)]
fn hex_into(out: &mut Vec<u8>, bytes: &[u8]) {
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize]);
        out.push(HEX[(b & 15) as usize]);
    }
}

/// Canonical URI: the request path with every byte outside the unreserved set and `/`
/// percent-encoded once more. S3 is the exception: its path is used as sent. `path` is
/// already encoded once (the request line), so a label `a b` becomes `a%2520b`.
pub fn canonical_uri(service: &str, path: &[u8], out: &mut Vec<u8>) {
    if service == "s3" {
        out.extend_from_slice(path);
        return;
    }
    for &b in path {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b'/') {
            out.push(b);
        } else {
            out.push(b'%');
            out.push(UPPER[(b >> 4) as usize]);
            out.push(UPPER[(b & 15) as usize]);
        }
    }
}

/// A header to sign. Names must be lowercase and the slice sorted by name.
#[derive(Clone, Copy)]
pub struct Header<'a> {
    pub name: &'a str,
    pub value: &'a [u8],
}

impl Signer {
    pub fn new(creds: Credentials, region: &str, service: &str) -> Self {
        let placeholder = hmac::Key::new(hmac::HMAC_SHA256, b"");
        Self {
            creds,
            region: region.to_owned(),
            service: service.to_owned(),
            day: [0; 8],
            key: placeholder,
            scope: Vec::new(),
            canonical: Vec::with_capacity(1024),
            signed: Vec::with_capacity(128),
            prefix: Vec::with_capacity(256),
            prefix_ctx: None,
            sts_date: [0; 16],
            sts_ctx: None,
        }
    }

    pub fn session_token(&self) -> Option<&str> {
        self.creds.session_token.as_deref()
    }

    fn derive(&mut self, day: &[u8]) {
        let mut secret = Vec::with_capacity(4 + self.creds.secret_access_key.len());
        secret.extend_from_slice(b"AWS4");
        secret.extend_from_slice(self.creds.secret_access_key.as_bytes());
        let k = hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, &secret), day);
        let k = hmac::sign(
            &hmac::Key::new(hmac::HMAC_SHA256, k.as_ref()),
            self.region.as_bytes(),
        );
        let k = hmac::sign(
            &hmac::Key::new(hmac::HMAC_SHA256, k.as_ref()),
            self.service.as_bytes(),
        );
        let k = hmac::sign(
            &hmac::Key::new(hmac::HMAC_SHA256, k.as_ref()),
            b"aws4_request",
        );
        self.key = hmac::Key::new(hmac::HMAC_SHA256, k.as_ref());
        self.day.copy_from_slice(day);
        self.scope.clear();
        self.scope.extend_from_slice(day);
        self.scope.push(b'/');
        self.scope.extend_from_slice(self.region.as_bytes());
        self.scope.push(b'/');
        self.scope.extend_from_slice(self.service.as_bytes());
        self.scope.extend_from_slice(b"/aws4_request");
    }

    /// Append the `Authorization` header value to `out`.
    /// `path` is the request-line path (encoded once), `query` the canonical query string,
    /// `payload_hash` the lower-case hex SHA-256 of the body (computed once by the caller).
    /// `amz_date` is `YYYYMMDDTHHMMSSZ` and must also be present in `headers`.
    pub fn authorization(
        &mut self,
        method: &str,
        path: &str,
        query: &str,
        headers: &[Header<'_>],
        payload_hash: &[u8],
        amz_date: &[u8; 16],
        out: &mut Vec<u8>,
    ) {
        if self.day != amz_date[..8] {
            self.derive(&amz_date[..8]);
            self.sts_ctx = None;
        }
        // Constant prefix: method, path, query and headers sorting before x-amz-date.
        let split = headers
            .iter()
            .position(|h| h.name >= "x-amz-date")
            .unwrap_or(headers.len());
        let c = &mut self.canonical;
        c.clear();
        c.extend_from_slice(method.as_bytes());
        c.push(b'\n');
        canonical_uri(&self.service, path.as_bytes(), c);
        c.push(b'\n');
        c.extend_from_slice(query.as_bytes());
        c.push(b'\n');
        for h in &headers[..split] {
            c.extend_from_slice(h.name.as_bytes());
            c.push(b':');
            c.extend_from_slice(trim(h.value));
            c.push(b'\n');
        }
        if self.prefix_ctx.is_none() || self.prefix != *c {
            let mut ctx = digest::Context::new(&digest::SHA256);
            ctx.update(c);
            self.prefix.clear();
            self.prefix.extend_from_slice(c);
            self.prefix_ctx = Some(ctx);
        }
        let mut ctx = match &self.prefix_ctx {
            Some(ctx) => ctx.clone(),
            None => digest::Context::new(&digest::SHA256),
        };
        // Variable suffix.
        c.clear();
        for h in &headers[split..] {
            c.extend_from_slice(h.name.as_bytes());
            c.push(b':');
            c.extend_from_slice(trim(h.value));
            c.push(b'\n');
        }
        c.push(b'\n');
        self.signed.clear();
        for (i, h) in headers.iter().enumerate() {
            if i > 0 {
                self.signed.push(b';');
            }
            self.signed.extend_from_slice(h.name.as_bytes());
        }
        c.extend_from_slice(&self.signed);
        c.push(b'\n');
        c.extend_from_slice(payload_hash);
        ctx.update(c);
        let canonical_hash = ctx.finish();

        if self.sts_ctx.is_none() || self.sts_date != *amz_date {
            let mut h = hmac::Context::with_key(&self.key);
            h.update(b"AWS4-HMAC-SHA256\n");
            h.update(amz_date);
            h.update(b"\n");
            h.update(&self.scope);
            h.update(b"\n");
            self.sts_ctx = Some(h);
            self.sts_date = *amz_date;
        }
        let mut mac = match &self.sts_ctx {
            Some(h) => h.clone(),
            None => hmac::Context::with_key(&self.key),
        };
        let mut hexd = [0u8; 64];
        for (i, b) in canonical_hash.as_ref().iter().enumerate() {
            hexd[2 * i] = HEX[(b >> 4) as usize];
            hexd[2 * i + 1] = HEX[(b & 15) as usize];
        }
        mac.update(&hexd);
        let sig = mac.sign();

        out.extend_from_slice(b"AWS4-HMAC-SHA256 Credential=");
        out.extend_from_slice(self.creds.access_key_id.as_bytes());
        out.push(b'/');
        out.extend_from_slice(&self.scope);
        out.extend_from_slice(b", SignedHeaders=");
        out.extend_from_slice(&self.signed);
        out.extend_from_slice(b", Signature=");
        hex_into(out, sig.as_ref());
    }
}

fn trim(v: &[u8]) -> &[u8] {
    let start = v
        .iter()
        .position(|c| !c.is_ascii_whitespace())
        .unwrap_or(v.len());
    let end = v
        .iter()
        .rposition(|c| !c.is_ascii_whitespace())
        .map_or(start, |e| e + 1);
    &v[start..end]
}

/// `YYYYMMDDTHHMMSSZ` for a Unix time in seconds.
pub fn amz_date(unix: i64) -> [u8; 16] {
    let days = unix.div_euclid(86_400);
    let secs = unix.rem_euclid(86_400);
    // civil_from_days (Hinnant)
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    let mut out = [0u8; 16];
    let put = |out: &mut [u8; 16], at: usize, v: i64, w: usize| {
        let mut v = v;
        for i in (0..w).rev() {
            out[at + i] = b'0' + (v % 10) as u8;
            v /= 10;
        }
    };
    put(&mut out, 0, y, 4);
    put(&mut out, 4, m, 2);
    put(&mut out, 6, d, 2);
    out[8] = b'T';
    put(&mut out, 9, secs / 3600, 2);
    put(&mut out, 11, secs % 3600 / 60, 2);
    put(&mut out, 13, secs % 60, 2);
    out[15] = b'Z';
    out
}

#[cfg(test)]
mod tests {
    use super::amz_date;

    #[test]
    fn formats_amz_date() {
        assert_eq!(&amz_date(0), b"19700101T000000Z");
        assert_eq!(&amz_date(1_796_042_096), b"20261130T123456Z");
    }
}
