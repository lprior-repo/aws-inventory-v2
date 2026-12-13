//! PostgreSQL binary COPY tuple writer.
//!
//! Fields are written straight from response-buffer spans. Escaped strings
//! are unescaped directly into the output with a back-patched length, so no
//! field ever lives in its own allocation.

use std::cmp::Ordering;

use crate::json::{DecodeError, Kind, Span, jsonb_sanitize, push_text, unescape_into};

pub const HEADER: &[u8; 19] = b"PGCOPY\n\xff\r\n\0\0\0\0\0\0\0\0\0";
const PG_EPOCH_UNIX: i64 = 946_684_800;

pub struct CopyBuf {
    pub buf: Vec<u8>,
    pub rows: u64,
}

/// Whether a plain string's raw bytes hold a control byte (`Span::ctl` spans only). Kept out of
/// line so the common copy path compiles as it did before the flag.
#[inline(never)]
fn raw_control(src: &[u8], s: Span) -> bool {
    s.kind == Kind::Str
        && src
            .get(s.start as usize..s.end as usize)
            .is_some_and(|raw| crate::json::span_bad::<true>(raw))
}

impl CopyBuf {
    pub fn with_capacity(cap: usize) -> Self {
        let mut buf = Vec::with_capacity(cap.max(64));
        buf.extend_from_slice(HEADER);
        Self { buf, rows: 0 }
    }

    /// Drop all tuples but keep the header and the allocation.
    #[inline]
    pub fn reset(&mut self) {
        self.buf.truncate(HEADER.len());
        self.rows = 0;
    }

    pub fn tuples(&self) -> &[u8] {
        &self.buf[HEADER.len()..]
    }

    /// Complete stream (header + tuples + trailer) for `COPY ... FROM STDIN (FORMAT binary)`.
    pub fn finished(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.buf.len() + 2);
        out.extend_from_slice(&self.buf);
        out.extend_from_slice(&(-1i16).to_be_bytes());
        out
    }

    /// Reserve a tuple's worst case once so field writes never reallocate.
    #[inline(always)]
    pub fn reserve_row(&mut self, bytes: usize) {
        self.buf.reserve(bytes);
    }

    #[inline(always)]
    pub fn begin_row(&mut self, fields: i16) {
        self.buf.extend_from_slice(&fields.to_be_bytes());
        self.rows += 1;
    }

    /// Start a row of `fields` data columns preceded by the prefix columns:
    /// writes the field count (`fields` + 2) and the pre-encoded prefix bytes.
    #[inline(always)]
    pub fn begin_prefixed_row(&mut self, prefix: &[u8], fields: i16) {
        self.buf
            .extend_from_slice(&(fields + PREFIX_FIELDS).to_be_bytes());
        self.buf.extend_from_slice(prefix);
        self.rows += 1;
    }

    #[inline(always)]
    pub fn null(&mut self) {
        self.buf.extend_from_slice(&(-1i32).to_be_bytes());
    }

    #[inline(always)]
    pub fn bytes(&mut self, v: &[u8]) -> Result<(), DecodeError> {
        let len = i32::try_from(v.len()).map_err(|_| DecodeError::TooLarge)?;
        self.buf.extend_from_slice(&len.to_be_bytes());
        self.buf.extend_from_slice(v);
        Ok(())
    }

    #[inline(always)]
    fn patch_len(&mut self, at: usize) -> Result<(), DecodeError> {
        let len = i32::try_from(self.buf.len() - at - 4).map_err(|_| DecodeError::TooLarge)?;
        self.buf[at..at + 4].copy_from_slice(&len.to_be_bytes());
        Ok(())
    }

    /// Copies `src[start..end]` as a length-prefixed field, with `prefix` byte first if given.
    /// Callers rewrite text the scanner flagged (`Span::dirty`) before they get here.
    #[inline(always)]
    fn field(
        &mut self,
        prefix: Option<u8>,
        src: &[u8],
        start: usize,
        end: usize,
    ) -> Result<(), DecodeError> {
        let body = end - start;
        let len = body + prefix.is_some() as usize;
        let wire = i32::try_from(len).map_err(|_| DecodeError::TooLarge)?;
        assert!(end <= src.len());
        self.buf.reserve(4 + len);
        self.buf.extend_from_slice(&wire.to_be_bytes());
        if let Some(prefix) = prefix {
            self.buf.push(prefix);
        }
        self.buf.extend_from_slice(&src[start..end]);
        Ok(())
    }

    /// Length-prefixed field holding `raw` as text PostgreSQL accepts (see `json::push_text`).
    #[inline(always)]
    fn text_checked(&mut self, raw: &[u8]) -> Result<(), DecodeError> {
        let at = self.buf.len();
        self.buf.extend_from_slice(&[0; 4]);
        push_text(&mut self.buf, raw);
        self.patch_len(at)
    }

    #[inline(always)]
    pub fn text(&mut self, src: &[u8], s: Span) -> Result<(), DecodeError> {
        let raw = &src[s.start as usize..s.end as usize];
        match s.kind {
            Kind::Str if s.dirty => self.text_checked(raw),
            Kind::Str => self.field(None, src, s.start as usize, s.end as usize),
            Kind::StrEsc => {
                let at = self.buf.len();
                self.buf.extend_from_slice(&[0; 4]);
                unescape_into(raw, &mut self.buf)?;
                self.patch_len(at)
            }
            Kind::Missing | Kind::Null => {
                self.null();
                Ok(())
            }
            _ => Err(DecodeError::Type(s.start as usize)),
        }
    }

    #[inline(always)]
    pub fn int8(&mut self, src: &[u8], s: Span) -> Result<(), DecodeError> {
        match s.kind {
            Kind::Missing | Kind::Null => {
                self.null();
                Ok(())
            }
            Kind::Num => {
                let v = parse_i64(&src[s.start as usize..s.end as usize])
                    .ok_or(DecodeError::Number(s.start as usize))?;
                self.buf.extend_from_slice(&8i32.to_be_bytes());
                self.buf.extend_from_slice(&v.to_be_bytes());
                Ok(())
            }
            _ => Err(DecodeError::Type(s.start as usize)),
        }
    }

    #[inline(always)]
    pub fn float8(&mut self, src: &[u8], s: Span) -> Result<(), DecodeError> {
        let v: f64 = match s.kind {
            Kind::Missing | Kind::Null => {
                self.null();
                return Ok(());
            }
            Kind::Num => std::str::from_utf8(&src[s.start as usize..s.end as usize])
                .ok()
                .and_then(|t| t.parse().ok())
                .ok_or(DecodeError::Number(s.start as usize))?,
            // Smithy JSON encodes non-finite doubles as strings.
            Kind::Str => match &src[s.start as usize..s.end as usize] {
                b"NaN" => f64::NAN,
                b"Infinity" => f64::INFINITY,
                b"-Infinity" => f64::NEG_INFINITY,
                _ => return Err(DecodeError::Number(s.start as usize)),
            },
            _ => return Err(DecodeError::Type(s.start as usize)),
        };
        self.buf.extend_from_slice(&8i32.to_be_bytes());
        self.buf.extend_from_slice(&v.to_bits().to_be_bytes());
        Ok(())
    }

    /// Text that may arrive as a JSON number (bigInteger/bigDecimal): copied as written.
    #[inline(always)]
    pub fn text_any(&mut self, src: &[u8], s: Span) -> Result<(), DecodeError> {
        match s.kind {
            Kind::Num => self.field(None, src, s.start as usize, s.end as usize),
            _ => self.text(src, s),
        }
    }

    #[inline(always)]
    pub fn boolean(&mut self, _src: &[u8], s: Span) -> Result<(), DecodeError> {
        let v = match s.kind {
            Kind::True => 1u8,
            Kind::False => 0u8,
            Kind::Missing | Kind::Null => {
                self.null();
                return Ok(());
            }
            _ => return Err(DecodeError::Type(s.start as usize)),
        };
        self.buf.extend_from_slice(&1i32.to_be_bytes());
        self.buf.push(v);
        Ok(())
    }

    #[inline(always)]
    pub fn timestamptz_us(&mut self, pg_us: i64) {
        self.buf.extend_from_slice(&8i32.to_be_bytes());
        self.buf.extend_from_slice(&pg_us.to_be_bytes());
    }

    #[inline(always)]
    pub fn timestamptz_rfc3339(&mut self, src: &[u8], s: Span) -> Result<(), DecodeError> {
        match s.kind {
            Kind::Missing | Kind::Null => {
                self.null();
                Ok(())
            }
            Kind::Str => {
                let us = rfc3339_to_pg_us(&src[s.start as usize..s.end as usize])
                    .ok_or(DecodeError::Timestamp(s.start as usize))?;
                self.timestamptz_us(us);
                Ok(())
            }
            _ => Err(DecodeError::Type(s.start as usize)),
        }
    }

    #[inline(always)]
    pub fn timestamptz_epoch(&mut self, src: &[u8], s: Span) -> Result<(), DecodeError> {
        match s.kind {
            Kind::Missing | Kind::Null => {
                self.null();
                Ok(())
            }
            Kind::Num => {
                let us = epoch_to_pg_us(&src[s.start as usize..s.end as usize])
                    .ok_or(DecodeError::Timestamp(s.start as usize))?;
                self.timestamptz_us(us);
                Ok(())
            }
            _ => Err(DecodeError::Type(s.start as usize)),
        }
    }

    /// jsonb binary format: version byte 1 followed by the JSON text. The text
    /// is the raw response slice, so nested data is never parsed on the client.
    #[inline(always)]
    pub fn jsonb_raw(&mut self, src: &[u8], s: Span) -> Result<(), DecodeError> {
        let (a, b) = match s.kind {
            Kind::Missing | Kind::Null => {
                self.null();
                return Ok(());
            }
            // String spans exclude their quotes; jsonb needs them.
            Kind::Str | Kind::StrEsc => (s.start as usize - 1, s.end as usize + 1),
            _ => (s.start as usize, s.end as usize),
        };
        // Text holding NUL, invalid UTF-8 or any escape is rewritten; the rest is copied.
        // Where the scanner left raw control bytes unchecked (`Span::ctl`), a string checks
        // for them here: jsonb must escape them.
        if s.dirty || s.kind == Kind::StrEsc || (s.ctl && raw_control(src, s)) {
            let at = self.buf.len();
            self.buf.extend_from_slice(&[0; 4]);
            self.buf.push(1);
            jsonb_sanitize(&mut self.buf, &src[a..b])?;
            return self.patch_len(at);
        }
        self.field(Some(1), src, a, b)
    }
}

impl CopyBuf {
    // ---- XML scalar columns (spans from `xml::XmlCursor::text`) ----

    #[inline(always)]
    pub fn xml_text(&mut self, src: &[u8], s: Span) -> Result<(), DecodeError> {
        match s.kind {
            Kind::Missing => {
                self.null();
                Ok(())
            }
            Kind::StrEsc => {
                let at = self.buf.len();
                self.buf.extend_from_slice(&[0; 4]);
                crate::xml::unescape_into(&src[s.start as usize..s.end as usize], &mut self.buf)?;
                self.patch_len(at)
            }
            _ if s.dirty => self.text_checked(&src[s.start as usize..s.end as usize]),
            _ => self.field(None, src, s.start as usize, s.end as usize),
        }
    }

    #[inline(always)]
    fn xml_scalar<'s>(src: &'s [u8], s: Span) -> Option<&'s [u8]> {
        match s.kind {
            Kind::Missing => None,
            _ => Some(crate::xml::trim(&src[s.start as usize..s.end as usize]))
                .filter(|v| !v.is_empty()),
        }
    }

    #[inline(always)]
    pub fn xml_int8(&mut self, src: &[u8], s: Span) -> Result<(), DecodeError> {
        match Self::xml_scalar(src, s) {
            None => self.null(),
            Some(v) => {
                let n = parse_i64(v).ok_or(DecodeError::Number(s.start as usize))?;
                self.buf.extend_from_slice(&8i32.to_be_bytes());
                self.buf.extend_from_slice(&n.to_be_bytes());
            }
        }
        Ok(())
    }

    #[inline(always)]
    pub fn xml_boolean(&mut self, src: &[u8], s: Span) -> Result<(), DecodeError> {
        match Self::xml_scalar(src, s) {
            None => self.null(),
            Some(b"true") => self.buf.extend_from_slice(&[0, 0, 0, 1, 1]),
            Some(b"false") => self.buf.extend_from_slice(&[0, 0, 0, 1, 0]),
            Some(_) => return Err(DecodeError::Type(s.start as usize)),
        }
        Ok(())
    }

    #[inline(always)]
    pub fn xml_float8(&mut self, src: &[u8], s: Span) -> Result<(), DecodeError> {
        match Self::xml_scalar(src, s) {
            None => self.null(),
            Some(v) => {
                let f: f64 = std::str::from_utf8(v)
                    .ok()
                    .and_then(|t| t.parse().ok())
                    .ok_or(DecodeError::Number(s.start as usize))?;
                self.buf.extend_from_slice(&8i32.to_be_bytes());
                self.buf.extend_from_slice(&f.to_bits().to_be_bytes());
            }
        }
        Ok(())
    }

    /// XML/query timestamps are ISO-8601 by default.
    #[inline(always)]
    pub fn xml_timestamptz_rfc3339(&mut self, src: &[u8], s: Span) -> Result<(), DecodeError> {
        self.xml_timestamp(src, s, rfc3339_to_pg_us)
    }

    /// XML timestamps with `timestampFormat "epoch-seconds"`.
    #[inline(always)]
    pub fn xml_timestamptz_epoch(&mut self, src: &[u8], s: Span) -> Result<(), DecodeError> {
        self.xml_timestamp(src, s, epoch_to_pg_us)
    }

    #[inline(always)]
    fn xml_timestamp(
        &mut self,
        src: &[u8],
        s: Span,
        parse: fn(&[u8]) -> Option<i64>,
    ) -> Result<(), DecodeError> {
        match Self::xml_scalar(src, s) {
            None => self.null(),
            Some(v) => {
                let us = parse(v).ok_or(DecodeError::Timestamp(s.start as usize))?;
                self.timestamptz_us(us);
            }
        }
        Ok(())
    }

    /// jsonb column from JSON text the decoder produced in `scratch`.
    #[inline(always)]
    pub fn jsonb_scratch(&mut self, scratch: &[u8], s: Span) -> Result<(), DecodeError> {
        match s.kind {
            Kind::Missing => {
                self.null();
                Ok(())
            }
            _ => self.field(Some(1), scratch, s.start as usize, s.end as usize),
        }
    }
}

/// Number of prefix columns (`sweep_id`, `region`).
pub const PREFIX_FIELDS: i16 = 2;

/// PGCOPY bytes for the prefix columns `sweep_id int8, region text`, to be
/// passed to every decoder of one chain. Regions longer than i32::MAX bytes
/// are truncated (AWS region names are short).
pub fn row_prefix(sweep_id: i64, region: &str) -> Vec<u8> {
    let bytes = region.as_bytes();
    let len = bytes.len().min(i32::MAX as usize);
    let mut out = Vec::with_capacity(8 + 4 + len + 2);
    out.extend_from_slice(&8i32.to_be_bytes());
    out.extend_from_slice(&sweep_id.to_be_bytes());
    out.extend_from_slice(&(len as i32).to_be_bytes());
    out.extend_from_slice(&bytes[..len]);
    out
}

/// Appends to `dst` the tuples of `src` whose field `field` (0-based, prefix columns included)
/// is non-null and holds exactly `value`. `src` is a whole buffer as `CopyBuf` holds it, so
/// its tuples start after the header. Fails, appending nothing more, on a malformed tuple or one
/// without field `field`. The caller truncates `dst` on failure.
pub fn retain_tuples_where(
    src: &CopyBuf,
    field: usize,
    value: &[u8],
    dst: &mut CopyBuf,
) -> Result<(), DecodeError> {
    let data = src.buf.as_slice();
    let mut at = HEADER.len();
    while at < data.len() {
        let (next, matched) = scan_tuple(data, at, field, value)?;
        if matched {
            dst.buf.extend_from_slice(&data[at..next]);
            dst.rows += 1;
        }
        at = next;
    }
    Ok(())
}

/// Calls `visit` with the bytes of field `field` of every tuple in `data`, without copying them.
/// `data` is tuples only (no header, no trailer), such as a span of a [`CopyBuf`] that a page
/// just appended. A NULL field is visited as empty bytes. Stops at the first `false` from
/// `visit` and returns `Ok(false)`; `Ok(true)` when every tuple was visited.
pub fn visit_field(
    data: &[u8],
    field: usize,
    mut visit: impl FnMut(&[u8]) -> bool,
) -> Result<bool, DecodeError> {
    let mut at = 0;
    while at < data.len() {
        let (next, body) = tuple_field(data, at, field)?;
        if !visit(body.unwrap_or(&[])) {
            return Ok(false);
        }
        at = next;
    }
    Ok(true)
}

/// Returns whether any decoded COPY tuple has a non-null `field` lexically greater than `value`.
/// This uses the resolved typed row field rather than searching response JSON.
pub fn any_tuple_field_greater(
    src: &CopyBuf,
    field: usize,
    value: &[u8],
) -> Result<bool, DecodeError> {
    let data = src.buf.as_slice();
    let mut at = HEADER.len();
    while at < data.len() {
        let (next, ordering) = scan_tuple_order(data, at, field, value)?;
        if ordering == Ordering::Greater {
            return Ok(true);
        }
        at = next;
    }
    Ok(false)
}

/// The end of the tuple at `at`, and whether its field `field` equals `value`.
fn scan_tuple(
    data: &[u8],
    at: usize,
    field: usize,
    value: &[u8],
) -> Result<(usize, bool), DecodeError> {
    let (next, ordering) = scan_tuple_order(data, at, field, value)?;
    Ok((next, ordering == Ordering::Equal))
}

fn scan_tuple_order(
    data: &[u8],
    at: usize,
    field: usize,
    value: &[u8],
) -> Result<(usize, Ordering), DecodeError> {
    let (next, body) = tuple_field(data, at, field)?;
    // NULL: no bytes, and never equal to a value.
    let ordering = body.map_or(Ordering::Less, |b| b.cmp(value));
    Ok((next, ordering))
}

/// The end of the tuple at `at`, and the bytes of its field `field`: `None` for a NULL field.
/// The bytes are borrowed from `data`, so nothing is copied.
fn tuple_field(
    data: &[u8],
    at: usize,
    field: usize,
) -> Result<(usize, Option<&[u8]>), DecodeError> {
    let fields = data
        .get(at..at + 2)
        .map(|b| i16::from_be_bytes([b[0], b[1]]))
        .ok_or(DecodeError::Eof)?;
    let fields = usize::try_from(fields).map_err(|_| DecodeError::Unexpected(at))?;
    if field >= fields {
        return Err(DecodeError::Unexpected(at));
    }
    let mut p = at + 2;
    let mut found = None;
    for i in 0..fields {
        let len = data
            .get(p..p + 4)
            .map(|b| i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
            .ok_or(DecodeError::Eof)?;
        p += 4;
        if len < 0 {
            continue;
        }
        let n = len as usize;
        let body = data.get(p..p + n).ok_or(DecodeError::Eof)?;
        if i == field {
            found = Some(body);
        }
        p += n;
    }
    Ok((p, found))
}

/// Optionally signed decimal integer. Accumulates negatively so `i64::MIN` parses.
#[inline(always)]
fn parse_i64(b: &[u8]) -> Option<i64> {
    let (neg, digits) = match b.first()? {
        b'-' => (true, &b[1..]),
        _ => (false, b),
    };
    if digits.is_empty() {
        return None;
    }
    let mut v: i64 = 0;
    for &d in digits {
        if !d.is_ascii_digit() {
            return None;
        }
        v = v.checked_mul(10)?.checked_sub((d - b'0') as i64)?;
    }
    if neg { Some(v) } else { v.checked_neg() }
}

#[inline(always)]
fn num2(b: &[u8], at: usize) -> Option<i64> {
    let x = *b.get(at)?;
    let y = *b.get(at + 1)?;
    if x.is_ascii_digit() && y.is_ascii_digit() {
        Some(((x - b'0') * 10 + (y - b'0')) as i64)
    } else {
        None
    }
}

/// Days since 1970-01-01 for a proleptic Gregorian date (Hinnant's algorithm).
#[inline(always)]
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `YYYY-MM-DDTHH:MM:SS[.f{1,9}](Z|±HH:MM)` -> microseconds since 2000-01-01 UTC.
/// Sub-microsecond digits are truncated.
#[inline(always)]
pub fn rfc3339_to_pg_us(b: &[u8]) -> Option<i64> {
    if b.len() < 20
        || b[4] != b'-'
        || b[7] != b'-'
        || !matches!(b[10], b'T' | b't' | b' ')
        || b[13] != b':'
        || b[16] != b':'
    {
        return None;
    }
    let year = num2(b, 0)? * 100 + num2(b, 2)?;
    let (mon, day, hour, min, sec) = (
        num2(b, 5)?,
        num2(b, 8)?,
        num2(b, 11)?,
        num2(b, 14)?,
        num2(b, 17)?,
    );
    if !(1..=12).contains(&mon) || !(1..=31).contains(&day) || hour > 23 || min > 59 || sec > 60 {
        return None;
    }
    let mut i = 19;
    let mut frac_us = 0i64;
    if b.get(i) == Some(&b'.') {
        i += 1;
        let mut digits = 0;
        while let Some(&d) = b.get(i) {
            if !d.is_ascii_digit() {
                break;
            }
            if digits < 6 {
                frac_us = frac_us * 10 + (d - b'0') as i64;
            }
            digits += 1;
            i += 1;
        }
        if digits == 0 {
            return None;
        }
        for _ in digits..6 {
            frac_us *= 10;
        }
    }
    let offset = match b.get(i)? {
        b'Z' | b'z' if i + 1 == b.len() => 0,
        sign @ (b'+' | b'-') if i + 6 == b.len() && b[i + 3] == b':' => {
            let off = num2(b, i + 1)? * 3600 + num2(b, i + 4)? * 60;
            if *sign == b'+' { off } else { -off }
        }
        _ => return None,
    };
    let unix = days_from_civil(year, mon, day) * 86_400 + hour * 3600 + min * 60 + sec - offset;
    Some((unix - PG_EPOCH_UNIX) * 1_000_000 + frac_us)
}

/// Epoch seconds with optional fraction -> microseconds since 2000-01-01 UTC.
/// `None` on malformed text or when the result does not fit in `i64`.
#[inline(always)]
pub fn epoch_to_pg_us(b: &[u8]) -> Option<i64> {
    if b.iter().any(|&c| c == b'e' || c == b'E') {
        let v: f64 = std::str::from_utf8(b).ok()?.parse().ok()?;
        let us = (v - PG_EPOCH_UNIX as f64) * 1e6;
        if !us.is_finite() || us < i64::MIN as f64 || us >= i64::MAX as f64 {
            return None;
        }
        return Some(us as i64);
    }
    let (neg, b) = match b.first()? {
        b'-' => (true, &b[1..]),
        _ => (false, b),
    };
    let dot = b.iter().position(|&c| c == b'.');
    let int = &b[..dot.unwrap_or(b.len())];
    if int.is_empty() || !int.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let mut whole: i64 = 0;
    for &c in int {
        whole = whole.checked_mul(10)?.checked_add((c - b'0') as i64)?;
    }
    let mut frac = 0i64;
    if let Some(d) = dot {
        let mut n = 0;
        for &c in &b[d + 1..] {
            if !c.is_ascii_digit() {
                return None;
            }
            if n < 6 {
                frac = frac * 10 + (c - b'0') as i64;
                n += 1;
            }
        }
        for _ in n..6 {
            frac *= 10;
        }
    }
    let us = whole.checked_mul(1_000_000)?.checked_add(frac)?;
    let us = if neg { us.checked_neg()? } else { us };
    us.checked_sub(PG_EPOCH_UNIX.checked_mul(1_000_000)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One COPY tuple of text fields (`None` is NULL), without the prefix columns.
    fn tuple(fields: &[Option<&[u8]>]) -> Vec<u8> {
        let mut out = (fields.len() as i16).to_be_bytes().to_vec();
        for f in fields {
            match f {
                None => out.extend_from_slice(&(-1i32).to_be_bytes()),
                Some(b) => {
                    out.extend_from_slice(&(b.len() as i32).to_be_bytes());
                    out.extend_from_slice(b);
                }
            }
        }
        out
    }

    #[test]
    fn only_tuples_whose_field_equals_the_value_are_kept() {
        let mut src = CopyBuf::with_capacity(64);
        src.buf.extend(tuple(&[Some(b"x"), Some(b"/aws/lambda/")]));
        src.buf
            .extend(tuple(&[Some(b"y"), Some(b"/aws/lambda/fn")]));
        src.buf.extend(tuple(&[Some(b"z"), None]));
        src.buf.extend(tuple(&[None, Some(b"/aws/lambda/")]));
        src.rows = 4;
        let mut dst = CopyBuf::with_capacity(64);
        retain_tuples_where(&src, 1, b"/aws/lambda/", &mut dst).expect("well formed");
        assert_eq!(dst.rows, 2);
        let mut want = tuple(&[Some(b"x"), Some(b"/aws/lambda/")]);
        want.extend(tuple(&[None, Some(b"/aws/lambda/")]));
        assert_eq!(dst.tuples(), want.as_slice());
    }

    #[test]
    fn visit_field_sees_every_name_in_order_and_stops_on_false() {
        let mut data = tuple(&[Some(b"x"), Some(b"/aws/a")]);
        data.extend(tuple(&[Some(b"y"), None]));
        data.extend(tuple(&[Some(b"z"), Some(b"/aws/c")]));
        let mut seen: Vec<Vec<u8>> = Vec::new();
        let all = visit_field(&data, 1, |n| {
            seen.push(n.to_vec());
            true
        })
        .expect("well formed");
        assert!(all);
        assert_eq!(
            seen,
            vec![b"/aws/a".to_vec(), Vec::new(), b"/aws/c".to_vec()],
            "a NULL field is visited as empty bytes"
        );
        let mut count = 0;
        let stopped = visit_field(&data, 1, |_| {
            count += 1;
            count < 2
        })
        .expect("well formed");
        assert!(!stopped);
        assert_eq!(count, 2);
        // A field the tuples do not have is an error, not a silent pass.
        assert!(visit_field(&data, 2, |_| true).is_err());
        assert!(visit_field(&data[..data.len() - 1], 1, |_| true).is_err());
    }

    #[test]
    fn a_tuple_without_the_field_is_an_error() {
        let mut src = CopyBuf::with_capacity(64);
        src.buf.extend(tuple(&[Some(b"x")]));
        let mut dst = CopyBuf::with_capacity(64);
        assert!(retain_tuples_where(&src, 1, b"x", &mut dst).is_err());
        let mut torn = CopyBuf::with_capacity(64);
        torn.buf.extend_from_slice(&tuple(&[Some(b"abc")])[..5]);
        assert!(retain_tuples_where(&torn, 0, b"abc", &mut dst).is_err());
    }

    #[test]
    fn safe_field_copy_matches_binary_copy_bytes_at_boundaries() {
        for len in [0, 1, 31, 32, 33, 255, 256] {
            let source: Vec<_> = (0..len).map(|index| (index % 251) as u8).collect();
            let mut out = CopyBuf::with_capacity(HEADER.len() + len + 8);
            out.field(Some(0x7f), &source, 0, source.len())
                .expect("bounded field");

            let mut expected = (i32::try_from(len + 1).expect("test bound"))
                .to_be_bytes()
                .to_vec();
            expected.push(0x7f);
            expected.extend_from_slice(&source);
            assert_eq!(out.tuples(), expected.as_slice(), "field length {len}");
        }

        let source = b"prefix-payload-suffix";
        let start = b"prefix-".len();
        let end = source.len() - b"-suffix".len();
        let mut out = CopyBuf::with_capacity(32);
        out.field(None, source, start, end).expect("source slice");
        let mut expected = (i32::try_from(end - start).expect("test bound"))
            .to_be_bytes()
            .to_vec();
        expected.extend_from_slice(&source[start..end]);
        assert_eq!(out.tuples(), expected.as_slice());
    }

    #[test]
    fn jsonb_plain_string_escapes_a_raw_control_byte() {
        // Plain string spans leave raw control bytes unflagged (text keeps them); a jsonb copy
        // must still escape them.
        let src = b"\"a\x01b\"";
        let span = Span {
            start: 1,
            end: 4,
            kind: Kind::Str,
            dirty: false,
            ctl: true,
        };
        let mut out = CopyBuf::with_capacity(32);
        out.jsonb_raw(src, span).expect("jsonb");
        // The row is the last field: length (11 = version byte + 10 text bytes), version, text.
        let n = out.buf.len();
        assert_eq!(
            &out.buf[n - 15..n - 11],
            &11i32.to_be_bytes(),
            "field length"
        );
        assert_eq!(out.buf[n - 11], 1, "jsonb version byte");
        let text = &out.buf[n - 10..];
        assert!(
            text.iter().all(|&c| c >= 0x20),
            "raw control left in {text:?}"
        );
        let parsed: String = serde_json::from_slice(text).expect("valid JSON");
        assert_eq!(parsed, "a\u{1}b");
    }

    #[test]
    fn rfc3339_matches_known_values() {
        assert_eq!(rfc3339_to_pg_us(b"2000-01-01T00:00:00Z"), Some(0));
        assert_eq!(rfc3339_to_pg_us(b"2000-01-01T00:00:01.5Z"), Some(1_500_000));
        assert_eq!(rfc3339_to_pg_us(b"2000-01-01T01:00:00+01:00"), Some(0));
        assert_eq!(
            rfc3339_to_pg_us(b"2026-11-30T12:34:56.789123456Z"),
            Some((1_796_042_096 - PG_EPOCH_UNIX) * 1_000_000 + 789_123)
        );
        assert_eq!(rfc3339_to_pg_us(b"2026-11-30"), None);
    }

    #[test]
    fn epoch_seconds() {
        assert_eq!(epoch_to_pg_us(b"946684800"), Some(0));
        assert_eq!(epoch_to_pg_us(b"946684801.25"), Some(1_250_000));
    }

    #[test]
    fn integers_parse_including_i64_min() {
        assert_eq!(parse_i64(b"-9223372036854775808"), Some(i64::MIN));
        assert_eq!(parse_i64(b"9223372036854775807"), Some(i64::MAX));
        assert_eq!(parse_i64(b"9223372036854775808"), None);
        assert_eq!(parse_i64(b"-9223372036854775809"), None);
        assert_eq!(parse_i64(b"-"), None);
        assert_eq!(parse_i64(b"1-2"), None);
    }

    #[test]
    fn epoch_overflow_is_none_not_wrapped() {
        assert_eq!(epoch_to_pg_us(b"9223372036854775807"), None);
        assert_eq!(epoch_to_pg_us(b"-9223372036854775808"), None);
        assert_eq!(epoch_to_pg_us(b"1e300"), None);
        assert_eq!(epoch_to_pg_us(b"--5"), None);
        assert_eq!(epoch_to_pg_us(b"5."), Some((5 - PG_EPOCH_UNIX) * 1_000_000));
    }
}
