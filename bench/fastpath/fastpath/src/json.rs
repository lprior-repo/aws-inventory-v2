//! Minimal single-pass JSON cursor used by generated decoders.
//!
//! Nothing here allocates. Values are captured as byte spans into the response
//! buffer and converted straight into COPY fields later, in column order.

use memchr::memchr2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    Eof,
    Unexpected(usize),
    Escape(usize),
    Number(usize),
    Timestamp(usize),
    Type(usize),
    Trailing(usize),
    TooLarge,
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for DecodeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Missing,
    Null,
    /// String without escapes: span is the raw contents.
    Str,
    /// String with at least one escape: span is the raw (escaped) contents.
    StrEsc,
    Num,
    True,
    False,
    /// Object or array: span covers the brackets.
    Container,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: u32,
    pub end: u32,
    pub kind: Kind,
}

impl Span {
    pub const MISSING: Span = Span {
        start: 0,
        end: 0,
        kind: Kind::Missing,
    };
}

/// `SIMD = true` selects the AVX2 scanners; it must only be instantiated
/// inside an AVX2 `#[target_feature]` function (see the generated dispatch).
pub struct Cursor<'a, const SIMD: bool = false> {
    b: &'a [u8],
    i: usize,
}

/// 64-byte block classification (AVX2). Bit i of each mask is byte i of the block.
#[cfg(target_arch = "x86_64")]
mod simd {
    //! SAFETY (whole module): these helpers are `#[inline(always)]` and are
    //! only reached through `Cursor<'_, true>`, which is only constructed
    //! inside `#[target_feature(enable = "avx2")]` functions entered after a
    //! runtime AVX2 check. Loads read exactly the borrowed fixed-size array
    //! and have no alignment requirement.
    use std::arch::x86_64::*;

    pub struct Masks {
        pub quote: u64,
        pub backslash: u64,
        pub open: u64,
        pub close: u64,
    }

    #[inline(always)]
    fn half(p: &[u8; 32]) -> (u32, u32, u32, u32) {
        unsafe {
            let v = _mm256_loadu_si256(p.as_ptr().cast());
            let folded = _mm256_or_si256(v, _mm256_set1_epi8(0x20));
            let q = _mm256_movemask_epi8(_mm256_cmpeq_epi8(v, _mm256_set1_epi8(b'"' as i8))) as u32;
            let b =
                _mm256_movemask_epi8(_mm256_cmpeq_epi8(v, _mm256_set1_epi8(b'\\' as i8))) as u32;
            let o = _mm256_movemask_epi8(_mm256_cmpeq_epi8(folded, _mm256_set1_epi8(b'{' as i8)))
                as u32;
            let c = _mm256_movemask_epi8(_mm256_cmpeq_epi8(folded, _mm256_set1_epi8(b'}' as i8)))
                as u32;
            (q, b, o, c)
        }
    }

    #[inline(always)]
    pub fn masks(block: &[u8; 64]) -> Masks {
        let (lo, hi) = block.split_at(32);
        let (q0, b0, o0, c0) = half(lo.try_into().unwrap_or(&[0; 32]));
        let (q1, b1, o1, c1) = half(hi.try_into().unwrap_or(&[0; 32]));
        let j = |a: u32, b: u32| a as u64 | ((b as u64) << 32);
        Masks {
            quote: j(q0, q1),
            backslash: j(b0, b1),
            open: j(o0, o1),
            close: j(c0, c1),
        }
    }

    /// Quote and backslash bits in a 32-byte window.
    #[inline(always)]
    pub fn string_window(p: &[u8; 32]) -> (u32, u32) {
        unsafe {
            let v = _mm256_loadu_si256(p.as_ptr().cast());
            let q = _mm256_movemask_epi8(_mm256_cmpeq_epi8(v, _mm256_set1_epi8(b'"' as i8))) as u32;
            let b =
                _mm256_movemask_epi8(_mm256_cmpeq_epi8(v, _mm256_set1_epi8(b'\\' as i8))) as u32;
            (q, b)
        }
    }
}

/// NEON backend (aarch64): same API as the AVX2 module. NEON has no
/// movemask, so byte masks are built with simdjson's AND-with-bit-weights
/// plus pairwise-add reduction.
#[cfg(target_arch = "aarch64")]
pub(crate) mod simd {
    //! SAFETY (whole module): NEON is part of the aarch64 baseline, so every
    //! intrinsic is available; loads read exactly the borrowed array.
    use std::arch::aarch64::*;

    pub struct Masks {
        pub quote: u64,
        pub backslash: u64,
        pub open: u64,
        pub close: u64,
    }

    const WEIGHTS: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];

    /// 64 comparison lanes (0xFF/0x00) -> 64-bit mask, bit i = byte i.
    #[inline(always)]
    #[allow(unused_unsafe)]
    pub(crate) fn mask64(c: [uint8x16_t; 4]) -> u64 {
        unsafe {
            let w = vld1q_u8(WEIGHTS.as_ptr());
            let s0 = vpaddq_u8(vandq_u8(c[0], w), vandq_u8(c[1], w));
            let s1 = vpaddq_u8(vandq_u8(c[2], w), vandq_u8(c[3], w));
            let s = vpaddq_u8(s0, s1);
            let s = vpaddq_u8(s, s);
            vgetq_lane_u64::<0>(vreinterpretq_u64_u8(s))
        }
    }

    /// 32 comparison lanes -> 32-bit mask.
    #[inline(always)]
    #[allow(unused_unsafe)]
    pub(crate) fn mask32(c0: uint8x16_t, c1: uint8x16_t) -> u32 {
        unsafe {
            let w = vld1q_u8(WEIGHTS.as_ptr());
            let s = vpaddq_u8(vandq_u8(c0, w), vandq_u8(c1, w));
            let s = vpaddq_u8(s, s);
            let s = vpaddq_u8(s, s);
            vgetq_lane_u32::<0>(vreinterpretq_u32_u8(s))
        }
    }

    #[inline(always)]
    #[allow(unused_unsafe)]
    pub fn masks(block: &[u8; 64]) -> Masks {
        unsafe {
            let p = block.as_ptr();
            let v = [
                vld1q_u8(p),
                vld1q_u8(p.add(16)),
                vld1q_u8(p.add(32)),
                vld1q_u8(p.add(48)),
            ];
            let fold = vdupq_n_u8(0x20);
            let f = [
                vorrq_u8(v[0], fold),
                vorrq_u8(v[1], fold),
                vorrq_u8(v[2], fold),
                vorrq_u8(v[3], fold),
            ];
            let eq = |x: &[uint8x16_t; 4], b: u8| {
                let n = vdupq_n_u8(b);
                mask64([
                    vceqq_u8(x[0], n),
                    vceqq_u8(x[1], n),
                    vceqq_u8(x[2], n),
                    vceqq_u8(x[3], n),
                ])
            };
            Masks {
                quote: eq(&v, b'"'),
                backslash: eq(&v, b'\\'),
                open: eq(&f, b'{'),
                close: eq(&f, b'}'),
            }
        }
    }

    #[inline(always)]
    #[allow(unused_unsafe)]
    pub fn string_window(p: &[u8; 32]) -> (u32, u32) {
        unsafe {
            let a = vld1q_u8(p.as_ptr());
            let b = vld1q_u8(p.as_ptr().add(16));
            let q = vdupq_n_u8(b'"');
            let bs = vdupq_n_u8(b'\\');
            (
                mask32(vceqq_u8(a, q), vceqq_u8(b, q)),
                mask32(vceqq_u8(a, bs), vceqq_u8(b, bs)),
            )
        }
    }
}

/// simdjson's escape scanner: which bytes are escaped by an odd backslash run.
#[inline(always)]
fn escaped_bits(backslash: u64, next_is_escaped: &mut u64) -> u64 {
    const ODD: u64 = 0xAAAA_AAAA_AAAA_AAAA;
    if backslash == 0 {
        let e = *next_is_escaped;
        *next_is_escaped = 0;
        return e;
    }
    let potential = backslash & !*next_is_escaped;
    let maybe = potential << 1;
    let code = ((maybe | ODD).wrapping_sub(potential)) ^ ODD;
    let escaped = code ^ (backslash | *next_is_escaped);
    let escape = code & backslash;
    *next_is_escaped = escape >> 63;
    escaped
}

/// Inclusive prefix XOR: bit i = xor of bits 0..=i (in-string mask from quotes).
#[inline(always)]
fn prefix_xor(mut x: u64) -> u64 {
    x ^= x << 1;
    x ^= x << 2;
    x ^= x << 4;
    x ^= x << 8;
    x ^= x << 16;
    x ^= x << 32;
    x
}

const LO: u64 = 0x0101_0101_0101_0101;
const HI: u64 = 0x8080_8080_8080_8080;

/// High bit set in each byte lane of `x` equal to `b`. Lanes above the first
/// match may also be set (borrow propagation), so only the lowest set lane is
/// exact — which is all the scanners use.
#[inline(always)]
fn eq_mask(x: u64, b: u8) -> u64 {
    let y = x ^ (LO * b as u64);
    y.wrapping_sub(LO) & !y & HI
}

#[inline(always)]
fn is_ws(c: u8) -> bool {
    matches!(c, b' ' | b'\n' | b'\r' | b'\t')
}

impl<'a, const SIMD: bool> Cursor<'a, SIMD> {
    #[inline(always)]
    pub fn new(b: &'a [u8]) -> Self {
        Self { b, i: 0 }
    }

    #[inline(always)]
    pub fn bytes(&self) -> &'a [u8] {
        self.b
    }

    #[inline(always)]
    fn peek(&mut self) -> Result<u8, DecodeError> {
        while let Some(&c) = self.b.get(self.i) {
            if !is_ws(c) {
                return Ok(c);
            }
            self.i += 1;
        }
        Err(DecodeError::Eof)
    }

    #[inline(always)]
    pub fn expect(&mut self, want: u8) -> Result<(), DecodeError> {
        if self.peek()? == want {
            self.i += 1;
            Ok(())
        } else {
            Err(DecodeError::Unexpected(self.i))
        }
    }

    /// Consume `close` if it is next (empty container).
    #[inline(always)]
    pub fn try_close(&mut self, close: u8) -> Result<bool, DecodeError> {
        if self.peek()? == close {
            self.i += 1;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// After a member/element: `,` -> true (more), `close` -> false (done).
    #[inline(always)]
    pub fn comma_or_close(&mut self, close: u8) -> Result<bool, DecodeError> {
        let c = self.peek()?;
        self.i += 1;
        if c == b',' {
            Ok(true)
        } else if c == close {
            Ok(false)
        } else {
            Err(DecodeError::Unexpected(self.i - 1))
        }
    }

    #[inline(always)]
    pub fn try_null(&mut self) -> Result<bool, DecodeError> {
        if self.peek()? == b'n' {
            self.literal(b"null")?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Speculative key match: if the input continues with exactly `lit`
    /// (`"Name":`), consume it. Compact AWS JSON makes this the common case.
    #[inline(always)]
    pub fn try_key(&mut self, lit: &[u8]) -> bool {
        match self.b.get(self.i..self.i + lit.len()) {
            Some(x) if x == lit => {
                self.i += lit.len();
                true
            }
            _ => false,
        }
    }

    /// `try_key` for a compile-time-sized literal: compiles to inline word compares.
    #[inline(always)]
    pub fn try_key_fixed<const L: usize>(&mut self, lit: &[u8; L]) -> bool {
        match self.b.get(self.i..self.i + L) {
            Some(x) if x == lit => {
                self.i += L;
                true
            }
            _ => false,
        }
    }

    /// Read an object key and the following `:`. AWS member names never need
    /// escapes, so an escaped key is rejected rather than decoded.
    #[inline(always)]
    pub fn key(&mut self) -> Result<&'a [u8], DecodeError> {
        self.expect(b'"')?;
        let (s, e, esc) = self.string_body()?;
        if esc {
            return Err(DecodeError::Escape(s));
        }
        self.expect(b':')?;
        Ok(&self.b[s..e])
    }

    /// Positioned just after an opening quote. Returns (start, end, escaped)
    /// and leaves the cursor after the closing quote. Scans 8 bytes per step.
    #[inline(always)]
    fn string_body(&mut self) -> Result<(usize, usize, bool), DecodeError> {
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        if SIMD {
            return self.string_body_simd();
        }
        let start = self.i;
        self.string_tail(start, start, false)
    }

    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[inline(always)]
    fn string_body_simd(&mut self) -> Result<(usize, usize, bool), DecodeError> {
        let start = self.i;
        let mut at = start;
        let mut esc = false;
        loop {
            let Some(w) = self.b.get(at..at + 32) else {
                return self.string_tail(start, at, esc);
            };
            let (q, bs) = simd::string_window(w.try_into().unwrap_or(&[0; 32]));
            if q == 0 && bs == 0 {
                at += 32;
                continue;
            }
            let tq = q.trailing_zeros();
            let tb = bs.trailing_zeros();
            if tq < tb {
                let pos = at + tq as usize;
                self.i = pos + 1;
                return Ok((start, pos, esc));
            }
            esc = true;
            at += tb as usize + 2;
        }
    }

    /// Portable (SWAR) string scan; also the AVX2 path's tail under 32 bytes.
    #[inline(always)]
    fn string_tail(
        &mut self,
        start: usize,
        at: usize,
        esc: bool,
    ) -> Result<(usize, usize, bool), DecodeError> {
        let mut at = at;
        let mut esc = esc;
        loop {
            let pos = match self.b.get(at..at + 8) {
                Some(chunk) => {
                    let x = u64::from_le_bytes(chunk.try_into().unwrap_or([0; 8]));
                    let m = eq_mask(x, b'"') | eq_mask(x, b'\\');
                    if m == 0 {
                        at += 8;
                        continue;
                    }
                    at + (m.trailing_zeros() / 8) as usize
                }
                None => {
                    let rest = self.b.get(at..).ok_or(DecodeError::Eof)?;
                    at + memchr2(b'"', b'\\', rest).ok_or(DecodeError::Eof)?
                }
            };
            if self.b[pos] == b'"' {
                self.i = pos + 1;
                return Ok((start, pos, esc));
            }
            esc = true;
            at = pos + 2;
        }
    }

    #[inline(always)]
    fn literal(&mut self, lit: &[u8]) -> Result<(), DecodeError> {
        if self.b.get(self.i..self.i + lit.len()) == Some(lit) {
            self.i += lit.len();
            Ok(())
        } else {
            Err(DecodeError::Unexpected(self.i))
        }
    }

    /// Capture the next value as a span without decoding it.
    #[inline(always)]
    pub fn capture(&mut self) -> Result<Span, DecodeError> {
        let c = self.peek()?;
        let start = self.i;
        let span = |s: usize, e: usize, kind| Span {
            start: s as u32,
            end: e as u32,
            kind,
        };
        match c {
            b'"' => {
                self.i += 1;
                let (s, e, esc) = self.string_body()?;
                Ok(span(s, e, if esc { Kind::StrEsc } else { Kind::Str }))
            }
            b'{' | b'[' => {
                self.skip_container()?;
                Ok(span(start, self.i, Kind::Container))
            }
            b'n' => {
                self.literal(b"null")?;
                Ok(span(start, self.i, Kind::Null))
            }
            b't' => {
                self.literal(b"true")?;
                Ok(span(start, self.i, Kind::True))
            }
            b'f' => {
                self.literal(b"false")?;
                Ok(span(start, self.i, Kind::False))
            }
            b'-' | b'0'..=b'9' => {
                self.i += 1;
                while let Some(&d) = self.b.get(self.i) {
                    if matches!(d, b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-') {
                        self.i += 1;
                    } else {
                        break;
                    }
                }
                Ok(span(start, self.i, Kind::Num))
            }
            _ => Err(DecodeError::Unexpected(start)),
        }
    }

    #[inline(always)]
    pub fn skip(&mut self) -> Result<(), DecodeError> {
        self.capture().map(|_| ())
    }

    /// Skip a balanced object/array 64 bytes per step: classify the block,
    /// mask out bytes inside strings, and only walk bracket bits in a block
    /// where the depth can return to zero.
    #[inline(always)]
    fn skip_container(&mut self) -> Result<(), DecodeError> {
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        if SIMD {
            return self.skip_container_simd();
        }
        self.skip_container_swar()
    }

    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[inline(always)]
    fn skip_container_simd(&mut self) -> Result<(), DecodeError> {
        let mut depth: i64 = 0;
        let mut at = self.i;
        let mut in_string: u64 = 0; // all-ones when the previous block ended inside a string
        let mut next_escaped: u64 = 0;
        let mut pad = [b' '; 64];
        loop {
            let block: &[u8; 64] = match self.b.get(at..at + 64) {
                Some(b) => b.try_into().unwrap_or(&pad),
                None => {
                    let rest = self
                        .b
                        .get(at..)
                        .filter(|r| !r.is_empty())
                        .ok_or(DecodeError::Eof)?;
                    pad = [b' '; 64];
                    pad[..rest.len()].copy_from_slice(rest);
                    &pad
                }
            };
            let m = simd::masks(block);
            let escaped = escaped_bits(m.backslash, &mut next_escaped);
            let quotes = m.quote & !escaped;
            let strings = prefix_xor(quotes) ^ in_string;
            in_string = ((strings as i64) >> 63) as u64;
            let opens = m.open & !strings;
            let closes = m.close & !strings;
            let c = closes.count_ones() as i64;
            if depth - c > 0 {
                depth += opens.count_ones() as i64 - c;
                at += 64;
                continue;
            }
            let mut bits = opens | closes;
            while bits != 0 {
                let i = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                if opens >> i & 1 == 1 {
                    depth += 1;
                } else {
                    depth -= 1;
                    if depth == 0 {
                        let end = at + i + 1;
                        if end > self.b.len() {
                            return Err(DecodeError::Eof);
                        }
                        self.i = end;
                        return Ok(());
                    }
                }
            }
            at += 64;
            if at >= self.b.len() {
                return Err(DecodeError::Eof);
            }
        }
    }

    /// Skip a balanced object/array, 8 bytes per step: only quotes and
    /// brackets stop the scan, and strings are jumped whole.
    #[inline(always)]
    fn skip_container_swar(&mut self) -> Result<(), DecodeError> {
        let mut depth = 0usize;
        let mut at = self.i;
        loop {
            let pos = match self.b.get(at..at + 8) {
                Some(chunk) => {
                    let x = u64::from_le_bytes(chunk.try_into().unwrap_or([0; 8]));
                    // '{'=0x7b '}'=0x7d '['=0x5b ']'=0x5d: (x | 0x20) folds [ ] onto { }.
                    let folded = x | 0x2020_2020_2020_2020;
                    let m = eq_mask(x, b'"') | eq_mask(folded, b'{') | eq_mask(folded, b'}');
                    if m == 0 {
                        at += 8;
                        continue;
                    }
                    at + (m.trailing_zeros() / 8) as usize
                }
                None => {
                    if at >= self.b.len() {
                        return Err(DecodeError::Eof);
                    }
                    at
                }
            };
            let c = self.b[pos];
            at = pos + 1;
            match c {
                b'"' => {
                    self.i = at;
                    self.string_body()?;
                    at = self.i;
                }
                b'{' | b'[' => depth += 1,
                b'}' | b']' => {
                    depth -= 1;
                    if depth == 0 {
                        self.i = at;
                        return Ok(());
                    }
                }
                _ => {}
            }
        }
    }

    /// Decode a string (or null) into `out`; returns whether a string was present.
    pub fn string_into(&mut self, out: &mut Vec<u8>) -> Result<bool, DecodeError> {
        let span = self.capture()?;
        out.clear();
        match span.kind {
            Kind::Null => Ok(false),
            Kind::Str => {
                out.extend_from_slice(&self.b[span.start as usize..span.end as usize]);
                Ok(true)
            }
            Kind::StrEsc => {
                unescape_into(&self.b[span.start as usize..span.end as usize], out)?;
                Ok(true)
            }
            _ => Err(DecodeError::Type(span.start as usize)),
        }
    }

    /// Only whitespace may follow the top-level value.
    pub fn finish(&mut self) -> Result<(), DecodeError> {
        match self.peek() {
            Err(DecodeError::Eof) => Ok(()),
            Ok(_) => Err(DecodeError::Trailing(self.i)),
            Err(e) => Err(e),
        }
    }
}

#[inline(always)]
fn hex(c: u8) -> Option<u32> {
    match c {
        b'0'..=b'9' => Some((c - b'0') as u32),
        b'a'..=b'f' => Some((c - b'a' + 10) as u32),
        b'A'..=b'F' => Some((c - b'A' + 10) as u32),
        _ => None,
    }
}

fn hex4(b: &[u8], at: usize) -> Result<u32, DecodeError> {
    let s = b.get(at..at + 4).ok_or(DecodeError::Escape(at))?;
    let mut v = 0;
    for &c in s {
        v = v * 16 + hex(c).ok_or(DecodeError::Escape(at))?;
    }
    Ok(v)
}

/// JSON string unescape, appending UTF-8 to `out`. Runs of plain bytes are
/// copied with memchr-sized memcpys.
pub fn unescape_into(raw: &[u8], out: &mut Vec<u8>) -> Result<(), DecodeError> {
    let mut i = 0;
    while i < raw.len() {
        match memchr::memchr(b'\\', &raw[i..]) {
            None => {
                out.extend_from_slice(&raw[i..]);
                return Ok(());
            }
            Some(off) => {
                out.extend_from_slice(&raw[i..i + off]);
                i += off;
            }
        }
        let e = *raw.get(i + 1).ok_or(DecodeError::Escape(i))?;
        i += 2;
        let byte = match e {
            b'"' => b'"',
            b'\\' => b'\\',
            b'/' => b'/',
            b'b' => 0x08,
            b'f' => 0x0c,
            b'n' => b'\n',
            b'r' => b'\r',
            b't' => b'\t',
            b'u' => {
                let mut cp = hex4(raw, i)?;
                i += 4;
                if (0xD800..0xDC00).contains(&cp) {
                    if raw.get(i..i + 2) != Some(b"\\u") {
                        return Err(DecodeError::Escape(i));
                    }
                    let lo = hex4(raw, i + 2)?;
                    if !(0xDC00..0xE000).contains(&lo) {
                        return Err(DecodeError::Escape(i));
                    }
                    i += 6;
                    cp = 0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00);
                } else if (0xDC00..0xE000).contains(&cp) {
                    return Err(DecodeError::Escape(i));
                }
                let ch = char::from_u32(cp).ok_or(DecodeError::Escape(i))?;
                let mut tmp = [0u8; 4];
                out.extend_from_slice(ch.encode_utf8(&mut tmp).as_bytes());
                continue;
            }
            _ => return Err(DecodeError::Escape(i - 1)),
        };
        out.push(byte);
    }
    Ok(())
}

/// Write `s` as a JSON string literal. Clean runs (no `"`, `\\` or control
/// bytes) are found 8 bytes at a time and copied whole.
pub fn write_string(out: &mut Vec<u8>, s: &[u8]) {
    out.reserve(s.len() + 2);
    out.push(b'"');
    let mut last = 0;
    let mut i = 0;
    while i < s.len() {
        if let Some(chunk) = s.get(i..i + 8) {
            let x = u64::from_le_bytes(chunk.try_into().unwrap_or([0; 8]));
            // control bytes (< 0x20): high bit clear and (x - 0x20) borrows
            let ctrl = x.wrapping_sub(LO * 0x20) & !x & HI;
            if (eq_mask(x, b'"') | eq_mask(x, b'\\') | ctrl) == 0 {
                i += 8;
                continue;
            }
        }
        let c = s[i];
        let rep: &[u8] = match c {
            b'"' => b"\\\"",
            b'\\' => b"\\\\",
            b'\n' => b"\\n",
            b'\r' => b"\\r",
            b'\t' => b"\\t",
            0..=0x1f => {
                out.extend_from_slice(&s[last..i]);
                let hexd = b"0123456789abcdef";
                out.extend_from_slice(&[
                    b'\\',
                    b'u',
                    b'0',
                    b'0',
                    hexd[(c >> 4) as usize],
                    hexd[(c & 15) as usize],
                ]);
                i += 1;
                last = i;
                continue;
            }
            _ => {
                i += 1;
                continue;
            }
        };
        out.extend_from_slice(&s[last..i]);
        out.extend_from_slice(rep);
        i += 1;
        last = i;
    }
    out.extend_from_slice(&s[last..]);
    out.push(b'"');
}

pub fn write_i64(out: &mut Vec<u8>, v: i64) {
    let mut buf = [0u8; 20];
    let mut i = buf.len();
    let mut n = v.unsigned_abs();
    loop {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    if v < 0 {
        out.push(b'-');
    }
    out.extend_from_slice(&buf[i..]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unescapes_all_forms() {
        let mut out = Vec::new();
        unescape_into(br#"a\"b\\c\/d\n\u00e9\ud83d\ude00z"#, &mut out).unwrap();
        assert_eq!(std::str::from_utf8(&out).unwrap(), "a\"b\\c/d\né😀z");
    }

    #[test]
    fn captures_and_skips() {
        let mut c: Cursor<'_> =
            Cursor::new(br#" { "a" : [1, {"x":"]}"}, "q\""], "b": -1.5e3 , "c":null } "#);
        c.expect(b'{').unwrap();
        assert_eq!(c.key().unwrap(), b"a");
        let s = c.capture().unwrap();
        assert_eq!(s.kind, Kind::Container);
        assert!(c.comma_or_close(b'}').unwrap());
        assert_eq!(c.key().unwrap(), b"b");
        assert_eq!(c.capture().unwrap().kind, Kind::Num);
        assert!(c.comma_or_close(b'}').unwrap());
        assert_eq!(c.key().unwrap(), b"c");
        assert_eq!(c.capture().unwrap().kind, Kind::Null);
        assert!(!c.comma_or_close(b'}').unwrap());
        c.finish().unwrap();
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,bmi1,bmi2,popcnt")]
    unsafe fn capture_avx2(b: &[u8]) -> Span {
        let mut c: Cursor<'_, true> = Cursor::new(b);
        c.capture().unwrap()
    }

    /// Capture with the SIMD backend when this CPU has one.
    fn capture_simd(b: &[u8]) -> Option<Span> {
        if !crate::simd_supported() {
            return None;
        }
        #[cfg(target_arch = "x86_64")]
        // SAFETY: simd_supported() checked the features at runtime.
        return Some(unsafe { capture_avx2(b) });
        #[cfg(target_arch = "aarch64")]
        return Some(Cursor::<'_, true>::new(b).capture().unwrap());
        #[allow(unreachable_code)]
        None
    }

    #[test]
    fn skips_containers_with_escapes_across_blocks() {
        // Valid JSON with escaped quotes/backslashes and brackets inside strings,
        // shifted across every 64-byte block alignment.
        const TEMPLATE: &str =
            r#"[{"a":"PAD\\"},"q\"]}[{\\\"","PAD",{"z":[1,2,{}],"w":"\\\\\""},"tail"]"#;
        for pad in 0..140 {
            let filler = "x".repeat(pad);
            let doc = format!("{} trailing", TEMPLATE.replace("PAD", &filler));
            let body = &doc.as_bytes()[..doc.len() - " trailing".len()];
            let mut c: Cursor<'_, false> = Cursor::new(doc.as_bytes());
            let s = c.capture().unwrap();
            assert_eq!(s.kind, Kind::Container, "pad {pad}");
            assert_eq!(
                &doc.as_bytes()[s.start as usize..s.end as usize],
                body,
                "pad {pad}"
            );
            if let Some(s2) = capture_simd(doc.as_bytes()) {
                assert_eq!(s2, s, "simd pad {pad}");
            }
        }
    }

    #[test]
    fn writes_escaped_strings() {
        let mut out = Vec::new();
        write_string(&mut out, b"a\"b\\\n\x01");
        assert_eq!(out, br#""a\"b\\\n\u0001""#);
        for n in 0..40 {
            let mut src = vec![b'z'; n];
            if n > 3 {
                src[n - 2] = b'"';
                src[1] = 0x1f;
            }
            let mut a = Vec::new();
            write_string(&mut a, &src);
            let mut back = Vec::new();
            unescape_into(&a[1..a.len() - 1], &mut back).unwrap();
            assert_eq!(back, src, "n={n}");
        }
    }
}
