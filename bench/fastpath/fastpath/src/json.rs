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
    /// For `Str` and `Container`: the bytes hold a NUL or a byte >= 0x80, or (containers)
    /// an escape. Set by the scanners as they classify the bytes, so text copies need no
    /// second pass. Such spans take the checked copy (see `json::push_text`).
    pub dirty: bool,
    /// For `Str`: the scanner did not check the bytes for raw control bytes (text keeps them,
    /// so a jsonb copy must check). Only the plain-string paths off AVX2 set it.
    pub ctl: bool,
}

impl Span {
    pub const MISSING: Span = Span {
        start: 0,
        end: 0,
        kind: Kind::Missing,
        dirty: false,
        ctl: false,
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
        pub bad: u64,
        pub ctl: u64,
    }

    /// Lanes < 0x20 (unsigned), NUL included.
    #[inline(always)]
    fn ctl_lanes(v: __m256i) -> __m256i {
        unsafe {
            _mm256_cmpeq_epi8(
                _mm256_max_epu8(v, _mm256_set1_epi8(0x1f)),
                _mm256_set1_epi8(0x1f),
            )
        }
    }

    #[inline(always)]
    fn half(p: &[u8; 32]) -> (u32, u32, u32, u32, u32, u32) {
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
            let bad = _mm256_movemask_epi8(_mm256_or_si256(
                v,
                _mm256_cmpeq_epi8(v, _mm256_setzero_si256()),
            )) as u32;
            let ctl = _mm256_movemask_epi8(ctl_lanes(v)) as u32;
            (q, b, o, c, bad, ctl)
        }
    }

    #[inline(always)]
    pub fn masks(block: &[u8; 64]) -> Masks {
        let (lo, hi) = block.split_at(32);
        let (q0, b0, o0, c0, d0, k0) = half(lo.try_into().unwrap_or(&[0; 32]));
        let (q1, b1, o1, c1, d1, k1) = half(hi.try_into().unwrap_or(&[0; 32]));
        let j = |a: u32, b: u32| a as u64 | ((b as u64) << 32);
        Masks {
            quote: j(q0, q1),
            backslash: j(b0, b1),
            open: j(o0, o1),
            close: j(c0, c1),
            bad: j(d0, d1),
            ctl: j(k0, k1),
        }
    }

    /// Quote and backslash bits in a 32-byte window.
    #[inline(always)]
    pub fn string_window(p: &[u8; 32]) -> (u32, u32, u32) {
        unsafe {
            let v = _mm256_loadu_si256(p.as_ptr().cast());
            let q = _mm256_movemask_epi8(_mm256_cmpeq_epi8(v, _mm256_set1_epi8(b'"' as i8))) as u32;
            let b =
                _mm256_movemask_epi8(_mm256_cmpeq_epi8(v, _mm256_set1_epi8(b'\\' as i8))) as u32;
            // Bad = >= 0x80 (the high bit of v) or < 0x20 (NUL included).
            let bad = _mm256_movemask_epi8(_mm256_or_si256(v, ctl_lanes(v))) as u32;
            (q, b, bad)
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
        pub bad: u64,
        pub ctl: u64,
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
            // Bad = >= 0x80 or NUL, per byte.
            let hi = vdupq_n_u8(0x80);
            let zero = vdupq_n_u8(0);
            let bad_of = |x: &[uint8x16_t; 4]| {
                mask64([
                    vorrq_u8(vcgeq_u8(x[0], hi), vceqq_u8(x[0], zero)),
                    vorrq_u8(vcgeq_u8(x[1], hi), vceqq_u8(x[1], zero)),
                    vorrq_u8(vcgeq_u8(x[2], hi), vceqq_u8(x[2], zero)),
                    vorrq_u8(vcgeq_u8(x[3], hi), vceqq_u8(x[3], zero)),
                ])
            };
            let ctl_of = |x: &[uint8x16_t; 4]| {
                let lim = vdupq_n_u8(0x1f);
                mask64([
                    vcleq_u8(x[0], lim),
                    vcleq_u8(x[1], lim),
                    vcleq_u8(x[2], lim),
                    vcleq_u8(x[3], lim),
                ])
            };
            Masks {
                ctl: ctl_of(&v),
                bad: bad_of(&v),
                quote: eq(&v, b'"'),
                backslash: eq(&v, b'\\'),
                open: eq(&f, b'{'),
                close: eq(&f, b'}'),
            }
        }
    }

    #[inline(always)]
    #[allow(unused_unsafe)]
    pub fn string_window(p: &[u8; 32]) -> (u32, u32, u32) {
        unsafe {
            let a = vld1q_u8(p.as_ptr());
            let b = vld1q_u8(p.as_ptr().add(16));
            let q = vdupq_n_u8(b'"');
            let bs = vdupq_n_u8(b'\\');
            let hi = vdupq_n_u8(0x80);
            let lim = vdupq_n_u8(0x1f);
            // Bad = >= 0x80 or < 0x20 (NUL included).
            let bad_a = vorrq_u8(vcgeq_u8(a, hi), vcleq_u8(a, lim));
            let bad_b = vorrq_u8(vcgeq_u8(b, hi), vcleq_u8(b, lim));
            (
                mask32(vceqq_u8(a, q), vceqq_u8(b, q)),
                mask32(vceqq_u8(a, bs), vceqq_u8(b, bs)),
                mask32(bad_a, bad_b),
            )
        }
    }
    /// Lanes that are bad for text, as 0xFF: NUL or >= 0x80. `v - 1` wraps, so it lands above
    /// the good range 0x01..=0x7f exactly for the bad lanes: two ops per vector.
    #[inline(always)]
    #[allow(unused_unsafe)]
    pub fn bad_lanes(v: uint8x16_t) -> uint8x16_t {
        unsafe { vcgtq_u8(vsubq_u8(v, vdupq_n_u8(1)), vdupq_n_u8(0x7e)) }
    }

    /// Bad lanes of a 32-byte window, folded into `acc` (no movemask).
    #[inline(always)]
    #[allow(unused_unsafe)]
    pub fn fold_bad(acc: uint8x16_t, p: &[u8; 32]) -> uint8x16_t {
        unsafe {
            let a = vld1q_u8(p.as_ptr());
            let b = vld1q_u8(p.as_ptr().add(16));
            vorrq_u8(acc, vorrq_u8(bad_lanes(a), bad_lanes(b)))
        }
    }

    /// Whether a 32-byte window holds a `"` or a `\`: one lane reduction, no movemask.
    #[inline(always)]
    #[allow(unused_unsafe)]
    pub fn has_quote_or_slash(p: &[u8; 32]) -> bool {
        unsafe {
            let a = vld1q_u8(p.as_ptr());
            let b = vld1q_u8(p.as_ptr().add(16));
            let q = vdupq_n_u8(b'"');
            let bs = vdupq_n_u8(b'\\');
            let hit = vorrq_u8(
                vorrq_u8(vceqq_u8(a, q), vceqq_u8(a, bs)),
                vorrq_u8(vceqq_u8(b, q), vceqq_u8(b, bs)),
            );
            vmaxvq_u8(hit) != 0
        }
    }

    /// Whether any lane of `v` is set: one horizontal reduction at the end of a span.
    #[inline(always)]
    #[allow(unused_unsafe)]
    pub fn any(v: uint8x16_t) -> bool {
        unsafe { vmaxvq_u8(v) != 0 }
    }

    /// The all-clear accumulator.
    #[inline(always)]
    #[allow(unused_unsafe)]
    pub fn zero() -> uint8x16_t {
        unsafe { vdupq_n_u8(0) }
    }

    /// Quote and backslash bits in a 32-byte window, and the text-bad bits (see `bad_lanes`).
    #[inline(always)]
    #[allow(unused_unsafe)]
    pub fn text_window(p: &[u8; 32]) -> (u32, u32, u32) {
        unsafe {
            let a = vld1q_u8(p.as_ptr());
            let b = vld1q_u8(p.as_ptr().add(16));
            let q = vdupq_n_u8(b'"');
            let bs = vdupq_n_u8(b'\\');
            (
                mask32(vceqq_u8(a, q), vceqq_u8(b, q)),
                mask32(vceqq_u8(a, bs), vceqq_u8(b, bs)),
                mask32(bad_lanes(a), bad_lanes(b)),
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

/// High bit set in each byte lane of `x` that is >= 0x80 or < 0x20 (NUL included), for
/// string content. Borrows can flag the byte above a real hit, so bits are exact only up
/// to the lowest hit, which is all callers need: they mask to the bytes before a stop byte.
#[inline(always)]
fn text_bad_bits(x: u64) -> u64 {
    (x & HI) | (x.wrapping_sub(LO * 0x20) & !x & HI)
}

/// As `text_bad_bits`, but only >= 0x80 and NUL: raw whitespace and control bytes are
/// legal between JSON tokens, so structure is not flagged for them.
#[inline(always)]
fn hi_nul_bits(x: u64) -> u64 {
    (x & HI) | (x.wrapping_sub(LO) & !x & HI)
}

/// Folds one word into `acc` for the flavour (`CTL`: also < 0x20). OR-ing the folds of a
/// word run leaves the high bit of `acc` set iff some byte is bad. Per lane: `x` keeps bytes
/// >= 0x80, and the zero-lane test `(x - lo) & !x` flags a NUL (or a byte < 0x20 with `CTL`).
/// Its borrows only reach lanes above a real hit, so the existence test is exact.
#[inline(always)]
fn bad_fold<const CTL: bool>(acc: u64, x: u64) -> u64 {
    let lo = if CTL { LO * 0x20 } else { LO };
    acc | x | (x.wrapping_sub(lo) & !x)
}

/// Whether a span holds a bad byte for the flavour: NUL or >= 0x80, and with `CTL` a raw
/// control byte (jsonb must escape those; text keeps them). Checked once per
/// span, after the scan, instead of per word: the scanners only search for their stop bytes.
/// This is an existence test, so the blocks may overlap: the last block of a span is taken
/// from its end, and short spans use `span_bad_words`.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
pub fn span_bad<const CTL: bool>(raw: &[u8]) -> bool {
    use std::arch::x86_64::{
        __m128i, _mm_cmplt_epi8, _mm_loadu_si128, _mm_movemask_epi8, _mm_set1_epi8,
    };
    let n = raw.len();
    if n < 16 {
        return span_bad_words::<CTL>(raw);
    }
    let limit = if CTL { 0x20 } else { 1 };
    // SAFETY: SSE2 is enabled on every x86_64 target; each 16-byte load starts at an index
    // `i` with `i + 16 <= n`, so it reads inside `raw`.
    unsafe {
        let lim = _mm_set1_epi8(limit);
        let bad16 = |at: usize| {
            let v: __m128i = _mm_loadu_si128(raw.as_ptr().add(at).cast());
            _mm_movemask_epi8(_mm_cmplt_epi8(v, lim)) != 0
        };
        let mut i = 0;
        while i + 16 <= n {
            if bad16(i) {
                return true;
            }
            i += 16;
        }
        // The rest of the span is covered by the block that ends at `n`.
        i < n && bad16(n - 16)
    }
}

/// Portable form of `span_bad`: the same test on words.
#[cfg(not(target_arch = "x86_64"))]
#[inline(always)]
pub fn span_bad<const CTL: bool>(raw: &[u8]) -> bool {
    span_bad_words::<CTL>(raw)
}

/// Word form of `span_bad`: eight bytes per step, the last word overlapping. A span under
/// eight bytes is copied into a word padded with spaces (0x20, which is good for both
/// flavours), so it takes the same test.
#[inline(always)]
fn span_bad_words<const CTL: bool>(raw: &[u8]) -> bool {
    let n = raw.len();
    if n < 8 {
        let mut pad = [b' '; 8];
        pad[..n].copy_from_slice(raw);
        return bad_fold::<CTL>(0, u64::from_le_bytes(pad)) & HI != 0;
    }
    let mut acc = 0u64;
    let mut i = 0;
    while i + 8 <= n {
        acc = bad_fold::<CTL>(
            acc,
            u64::from_le_bytes(raw[i..i + 8].try_into().unwrap_or([0; 8])),
        );
        i += 8;
    }
    if i < n {
        acc = bad_fold::<CTL>(
            acc,
            u64::from_le_bytes(raw[n - 8..].try_into().unwrap_or([0; 8])),
        );
    }
    acc & HI != 0
}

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
        let (s, e, esc, _) = self.string_body()?;
        if esc {
            return Err(DecodeError::Escape(s));
        }
        self.expect(b':')?;
        Ok(&self.b[s..e])
    }

    /// Positioned just after an opening quote. Returns (start, end, escaped, dirty) for a text
    /// string: `dirty` is set when the bytes before the closing quote hold a NUL or a byte
    /// >= 0x80 (see `Span::dirty`). Raw control bytes are not flagged: text keeps them.
    #[inline(always)]
    fn string_body(&mut self) -> Result<(usize, usize, bool, bool), DecodeError> {
        #[cfg(target_arch = "aarch64")]
        if SIMD {
            return self.string_body_text();
        }
        #[cfg(target_arch = "x86_64")]
        if SIMD {
            return self.string_body_simd();
        }
        let start = self.i;
        self.string_text(start, start, false, false)
    }

    /// Portable text string: scans to the closing quote, then checks the span once.
    /// `dirty` carries the flags of windows already scanned before `at`.
    #[inline(always)]
    fn string_text(
        &mut self,
        start: usize,
        at: usize,
        esc: bool,
        dirty: bool,
    ) -> Result<(usize, usize, bool, bool), DecodeError> {
        let (pos, esc) = self.string_find(at, esc)?;
        self.i = pos + 1;
        // Every byte between the quotes is content, escapes included.
        Ok((
            start,
            pos,
            esc,
            dirty || span_bad::<false>(&self.b[start..pos]),
        ))
    }

    /// Scans to the closing quote of a string whose contents start at `at`, searching only for
    /// the quote and the backslash. Returns the quote's position and whether an escape was seen.
    #[inline(always)]
    fn string_find(&self, at: usize, esc: bool) -> Result<(usize, bool), DecodeError> {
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
                return Ok((pos, esc));
            }
            esc = true;
            at = pos + 2;
        }
    }

    /// NEON text string scan. A window without a quote or backslash only folds its bad lanes
    /// into a vector accumulator (no movemask); the span is tested once, where it ends.
    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    fn string_body_text(&mut self) -> Result<(usize, usize, bool, bool), DecodeError> {
        let start = self.i;
        let mut at = start;
        let mut esc = false;
        let mut dirty = false;
        let mut bad = simd::zero();
        loop {
            let Some(w) = self.b.get(at..at + 32) else {
                let dirty = dirty || simd::any(bad);
                return self.string_text(start, at, esc, dirty);
            };
            let w: &[u8; 32] = w.try_into().unwrap_or(&[0; 32]);
            if !simd::has_quote_or_slash(w) {
                bad = simd::fold_bad(bad, w);
                at += 32;
                continue;
            }
            let (q, bs, bd) = simd::text_window(w);
            let tq = q.trailing_zeros();
            let tb = bs.trailing_zeros();
            if tq < tb {
                let pos = at + tq as usize;
                self.i = pos + 1;
                let dirty = dirty || simd::any(bad) || bd & ((1u32 << tq) - 1) != 0;
                return Ok((start, pos, esc, dirty));
            }
            dirty |= bd & ((1u32 << tb) - 1) != 0;
            esc = true;
            at += tb as usize + 2;
        }
    }

    /// Container strings (jsonb): HEAD's scan, which also flags raw control bytes.
    /// Returns (start, end, escaped, dirty):
    /// `dirty` is set when the bytes before the closing quote hold a NUL or a byte
    /// >= 0x80 (see `Span::dirty`). Scans 8 or 32 bytes per step.
    #[inline(always)]
    fn string_body_ctl(&mut self) -> Result<(usize, usize, bool, bool), DecodeError> {
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        if SIMD {
            return self.string_body_simd();
        }
        let start = self.i;
        self.string_tail(start, start, false, false)
    }

    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[inline(always)]
    fn string_body_simd(&mut self) -> Result<(usize, usize, bool, bool), DecodeError> {
        let start = self.i;
        let mut at = start;
        let mut esc = false;
        let mut dirty = false;
        loop {
            let Some(w) = self.b.get(at..at + 32) else {
                return self.string_tail(start, at, esc, dirty);
            };
            let (q, bs, bad) = simd::string_window(w.try_into().unwrap_or(&[0; 32]));
            if q == 0 && bs == 0 {
                dirty |= bad != 0;
                at += 32;
                continue;
            }
            let tq = q.trailing_zeros();
            let tb = bs.trailing_zeros();
            if tq < tb {
                let pos = at + tq as usize;
                dirty |= bad & ((1u32 << tq) - 1) != 0;
                self.i = pos + 1;
                return Ok((start, pos, esc, dirty));
            }
            // A backslash comes first: the string is escaped (its own decode path checks
            // the escape). Bytes before the backslash still count for `dirty`.
            dirty |= bad & ((1u32 << tb) - 1) != 0;
            esc = true;
            at += tb as usize + 2;
        }
    }

    /// Portable string scan, and the tail of the AVX2/NEON scan (under 32 bytes).
    #[inline(always)]
    fn string_tail(
        &mut self,
        start: usize,
        at: usize,
        esc: bool,
        dirty: bool,
    ) -> Result<(usize, usize, bool, bool), DecodeError> {
        let mut at = at;
        let mut esc = esc;
        let mut dirty = dirty;
        loop {
            let pos = match self.b.get(at..at + 8) {
                Some(chunk) => {
                    let x = u64::from_le_bytes(chunk.try_into().unwrap_or([0; 8]));
                    let m = eq_mask(x, b'"') | eq_mask(x, b'\\');
                    if m == 0 {
                        dirty |= text_bad_bits(x) != 0;
                        at += 8;
                        continue;
                    }
                    let k = (m.trailing_zeros() / 8) as usize;
                    // Only the bytes before the first quote or backslash are contents.
                    dirty |= text_bad_bits(x) & ((1u64 << (8 * k)) - 1) != 0;
                    at + k
                }
                None => {
                    let rest = self.b.get(at..).ok_or(DecodeError::Eof)?;
                    let k = memchr2(b'"', b'\\', rest).ok_or(DecodeError::Eof)?;
                    dirty |= rest[..k].iter().any(|&c| c < 0x20 || c >= 0x80);
                    at + k
                }
            };
            if self.b[pos] == b'"' {
                self.i = pos + 1;
                return Ok((start, pos, esc, dirty));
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
            dirty: false,
            ctl: false,
        };
        match c {
            b'"' => {
                self.i += 1;
                let (s, e, esc, dirty) = self.string_body()?;
                Ok(Span {
                    dirty,
                    ctl: !(SIMD && cfg!(target_arch = "x86_64")),
                    ..span(s, e, if esc { Kind::StrEsc } else { Kind::Str })
                })
            }
            b'{' | b'[' => {
                let dirty = self.skip_container()?;
                Ok(Span {
                    dirty,
                    ..span(start, self.i, Kind::Container)
                })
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
    /// where the depth can return to zero. Returns `dirty`: the container holds a
    /// NUL, a byte >= 0x80 or a backslash (anything jsonb needs rewritten).
    #[inline(always)]
    fn skip_container(&mut self) -> Result<bool, DecodeError> {
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        if SIMD {
            return self.skip_container_simd();
        }
        self.skip_container_swar()
    }

    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[inline(always)]
    fn skip_container_simd(&mut self) -> Result<bool, DecodeError> {
        let mut depth: i64 = 0;
        let mut at = self.i;
        let mut in_string: u64 = 0; // all-ones when the previous block ended inside a string
        let mut next_escaped: u64 = 0;
        let mut dirty = false;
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
            // Bytes jsonb must rewrite: >= 0x80 or NUL anywhere, < 0x20 inside strings, and
            // any escape.
            let taint = m.bad | (m.ctl & strings) | m.backslash;
            let opens = m.open & !strings;
            let closes = m.close & !strings;
            let c = closes.count_ones() as i64;
            if depth - c > 0 {
                depth += opens.count_ones() as i64 - c;
                dirty |= taint != 0;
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
                        // Only the bytes up to the closing bracket belong to the container.
                        let upto = if i == 63 {
                            u64::MAX
                        } else {
                            (1u64 << (i + 1)) - 1
                        };
                        dirty |= taint & upto != 0;
                        self.i = end;
                        return Ok(dirty);
                    }
                }
            }
            dirty |= taint != 0;
            at += 64;
            if at >= self.b.len() {
                return Err(DecodeError::Eof);
            }
        }
    }

    /// Skip a balanced object/array, 8 bytes per step: only quotes and
    /// brackets stop the scan, and strings are jumped whole. `dirty` as in
    /// `skip_container_simd`.
    #[inline(always)]
    fn skip_container_swar(&mut self) -> Result<bool, DecodeError> {
        let mut depth = 0usize;
        let mut at = self.i;
        let mut dirty = false;
        loop {
            let pos = match self.b.get(at..at + 8) {
                Some(chunk) => {
                    let x = u64::from_le_bytes(chunk.try_into().unwrap_or([0; 8]));
                    // '{'=0x7b '}'=0x7d '['=0x5b ']'=0x5d: (x | 0x20) folds [ ] onto { }.
                    let folded = x | 0x2020_2020_2020_2020;
                    let m = eq_mask(x, b'"') | eq_mask(folded, b'{') | eq_mask(folded, b'}');
                    if m == 0 {
                        dirty |= hi_nul_bits(x) != 0;
                        at += 8;
                        continue;
                    }
                    let k = (m.trailing_zeros() / 8) as usize;
                    dirty |= hi_nul_bits(x) & ((1u64 << (8 * k)) - 1) != 0;
                    at + k
                }
                None => {
                    if at >= self.b.len() {
                        return Err(DecodeError::Eof);
                    }
                    at
                }
            };
            let c = self.b[pos];
            dirty |= c == 0 || c >= 0x80;
            at = pos + 1;
            match c {
                b'"' => {
                    self.i = at;
                    let (_, _, esc, d) = self.string_body_ctl()?;
                    dirty |= d | esc;
                    at = self.i;
                }
                b'{' | b'[' => depth += 1,
                b'}' | b']' => {
                    depth -= 1;
                    if depth == 0 {
                        self.i = at;
                        return Ok(dirty);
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

/// U+FFFD in UTF-8: what every NUL, lone surrogate and invalid byte becomes. PostgreSQL
/// rejects NUL in text and jsonb and any invalid UTF-8, so one bad value must not fail a sweep.
pub const REPLACEMENT: &[u8] = "\u{FFFD}".as_bytes();

/// True when `raw` may hold a NUL or a byte >= 0x80, so `push_text` has to look at it.
#[inline(always)]
pub fn needs_text_check(raw: &[u8]) -> bool {
    bytes_flagged::<false>(raw)
}

/// True when jsonb text from `raw` would change: a NUL, a byte >= 0x80 or a backslash (an
/// escape, which may be `\u0000` or an unpaired surrogate).
#[inline(always)]
pub fn needs_jsonb_fix(raw: &[u8]) -> bool {
    bytes_flagged::<true>(raw)
}

/// Whether any byte is NUL or >= 0x80, or (with `SLASH`) a backslash. SSE2 (part of the
/// x86_64 baseline) tests 16 bytes per step: a byte is flagged when its high bit is set, or
/// it is zero, or it is a backslash.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn bytes_flagged<const SLASH: bool>(raw: &[u8]) -> bool {
    use std::arch::x86_64::{
        __m128i, _mm_cmpeq_epi8, _mm_loadu_si128, _mm_movemask_epi8, _mm_or_si128, _mm_set1_epi8,
        _mm_setzero_si128,
    };
    let n = raw.len();
    let mut i = 0;
    // SAFETY: SSE2 is enabled on every x86_64 target; each load reads 16 bytes that
    // `i + 16 <= n` keeps inside `raw`.
    unsafe {
        let zero = _mm_setzero_si128();
        let slash = _mm_set1_epi8(b'\\' as i8);
        while i + 16 <= n {
            let v: __m128i = _mm_loadu_si128(raw.as_ptr().add(i).cast());
            // cmpeq gives 0xFF in a flagged lane, so its high bit marks the lane.
            let mut f = _mm_or_si128(v, _mm_cmpeq_epi8(v, zero));
            if SLASH {
                f = _mm_or_si128(f, _mm_cmpeq_epi8(v, slash));
            }
            if _mm_movemask_epi8(f) != 0 {
                return true;
            }
            i += 16;
        }
    }
    raw[i..]
        .iter()
        .any(|&b| b == 0 || b >= 0x80 || (SLASH && b == b'\\'))
}

/// Portable form of `bytes_flagged`.
#[cfg(not(target_arch = "x86_64"))]
#[inline(always)]
fn bytes_flagged<const SLASH: bool>(raw: &[u8]) -> bool {
    raw.iter()
        .any(|&b| b == 0 || b >= 0x80 || (SLASH && b == b'\\'))
}

/// Appends `raw` as text PostgreSQL accepts: invalid UTF-8 becomes U+FFFD, and so does
/// every NUL. Valid text is copied unchanged.
pub fn push_text(out: &mut Vec<u8>, mut raw: &[u8]) {
    if !needs_text_check(raw) {
        out.extend_from_slice(raw);
        return;
    }
    loop {
        match std::str::from_utf8(raw) {
            Ok(text) => {
                push_without_nul(out, text.as_bytes());
                return;
            }
            Err(e) => {
                let good = e.valid_up_to();
                push_without_nul(out, &raw[..good]);
                out.extend_from_slice(REPLACEMENT);
                match e.error_len() {
                    Some(n) => raw = &raw[good + n..],
                    // Input ends inside a character: one replacement for the whole tail.
                    None => return,
                }
            }
        }
    }
}

/// Copies valid UTF-8 `s`, replacing each NUL with U+FFFD.
fn push_without_nul(out: &mut Vec<u8>, mut s: &[u8]) {
    while let Some(i) = memchr::memchr(0, s) {
        out.extend_from_slice(&s[..i]);
        out.extend_from_slice(REPLACEMENT);
        s = &s[i + 1..];
    }
    out.extend_from_slice(s);
}

/// The low surrogate of a `\uXXXX` escape starting at `raw[at..]`, if there is one there.
/// Anything else after a high surrogate is left for the next escape.
fn low_surrogate_after(raw: &[u8], at: usize) -> Result<Option<u32>, DecodeError> {
    if raw.get(at..at + 2) != Some(&b"\\u"[..]) {
        return Ok(None);
    }
    let lo = hex4(raw, at + 2)?;
    Ok((0xDC00..0xE000).contains(&lo).then_some(lo))
}

/// JSON string unescape, appending UTF-8 to `out`. Runs of plain bytes are copied
/// (checked, see `push_text`). `\u0000` and unpaired surrogate escapes become U+FFFD.
pub fn unescape_into(raw: &[u8], out: &mut Vec<u8>) -> Result<(), DecodeError> {
    let mut i = 0;
    while i < raw.len() {
        match memchr::memchr(b'\\', &raw[i..]) {
            None => {
                push_text(out, &raw[i..]);
                return Ok(());
            }
            Some(off) => {
                push_text(out, &raw[i..i + off]);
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
                let cp = hex4(raw, i)?;
                i += 4;
                let ch = if (0xD800..0xDC00).contains(&cp) {
                    match low_surrogate_after(raw, i)? {
                        Some(lo) => {
                            i += 6;
                            char::from_u32(0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00))
                        }
                        None => None,
                    }
                } else {
                    char::from_u32(cp)
                };
                match ch {
                    Some(ch) if ch != '\0' => {
                        let mut tmp = [0u8; 4];
                        out.extend_from_slice(ch.encode_utf8(&mut tmp).as_bytes());
                    }
                    _ => out.extend_from_slice(REPLACEMENT),
                }
                continue;
            }
            _ => return Err(DecodeError::Escape(i - 1)),
        };
        out.push(byte);
    }
    Ok(())
}

/// jsonb text from a raw JSON span: the same JSON with every NUL, invalid byte, `\u0000`
/// escape and unpaired surrogate escape turned into U+FFFD. Raw control bytes (< 0x20)
/// inside strings become `\u00XX` escapes, since jsonb rejects them. Surrogate pairs and
/// the other escapes are copied as written, so the result is still valid JSON.
pub fn jsonb_sanitize(out: &mut Vec<u8>, raw: &[u8]) -> Result<(), DecodeError> {
    // Common case: nothing to change, so the text is copied as one run.
    if jsonb_unchanged(raw) {
        out.extend_from_slice(raw);
        return Ok(());
    }
    let mut i = 0;
    let mut in_str = false;
    while i < raw.len() {
        if !in_str {
            // Structure: whitespace and punctuation are copied; only NUL and invalid bytes change.
            let run = memchr::memchr(b'"', &raw[i..]).map_or(raw.len(), |off| i + off);
            push_text(out, &raw[i..run]);
            i = run;
            if i < raw.len() {
                out.push(b'"');
                in_str = true;
                i += 1;
            }
            continue;
        }
        // String content up to the next quote or escape. Control bytes inside it are escaped.
        let end = memchr::memchr2(b'"', b'\\', &raw[i..]).map_or(raw.len(), |off| i + off);
        push_controls_escaped(out, &raw[i..end]);
        i = end;
        if i >= raw.len() {
            break;
        }
        if raw[i] == b'"' {
            out.push(b'"');
            in_str = false;
            i += 1;
            continue;
        }
        let start = i;
        let e = *raw.get(i + 1).ok_or(DecodeError::Escape(i))?;
        if e != b'u' {
            out.extend_from_slice(&raw[i..i + 2]);
            i += 2;
            continue;
        }
        let cp = hex4(raw, i + 2)?;
        i += 6;
        if (0xD800..0xDC00).contains(&cp) {
            if low_surrogate_after(raw, i)?.is_some() {
                out.extend_from_slice(&raw[start..i + 6]);
                i += 6;
            } else {
                out.extend_from_slice(REPLACEMENT);
            }
        } else if (0xDC00..0xE000).contains(&cp) || cp == 0 {
            out.extend_from_slice(REPLACEMENT);
        } else {
            out.extend_from_slice(&raw[start..i]);
        }
    }
    Ok(())
}

/// True when `jsonb_sanitize` would return `raw` unchanged: no byte >= 0x80 or < 0x20 (any
/// such byte makes the slow path decide), and no `\u` escape that is NUL or an unpaired
/// surrogate. Escapes are skipped as a whole, so an escaped backslash is never misread.
fn jsonb_unchanged(raw: &[u8]) -> bool {
    // Not short-circuiting, so the compiler can vectorise the test.
    if raw
        .iter()
        .fold(false, |acc, &c| acc | (c >= 0x80) | (c < 0x20))
    {
        return false;
    }
    let mut i = 0;
    while let Some(off) = memchr::memchr(b'\\', &raw[i..]) {
        let at = i + off;
        match raw.get(at + 1) {
            Some(b'u') => {
                let Ok(cp) = hex4(raw, at + 2) else {
                    return false;
                };
                if (0xD800..0xDC00).contains(&cp) {
                    match low_surrogate_after(raw, at + 6) {
                        Ok(Some(_)) => i = at + 12,
                        _ => return false,
                    }
                } else if (0xDC00..0xE000).contains(&cp) || cp == 0 {
                    return false;
                } else {
                    i = at + 6;
                }
            }
            Some(_) => i = at + 2,
            None => return false,
        }
    }
    true
}

/// Appends string content `run` (no quotes or escapes in it): NUL becomes U+FFFD, other
/// control bytes become `\u00XX`, and the rest goes through `push_text`. A clean run (the
/// common case) is one pass over the bytes, with no branch per byte.
fn push_controls_escaped(out: &mut Vec<u8>, run: &[u8]) {
    // Not short-circuiting, so the compiler can vectorise the test.
    let any_control = run.iter().fold(false, |acc, &c| acc | (c < 0x20));
    if !any_control {
        push_text(out, run);
        return;
    }
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut last = 0;
    for (k, &c) in run.iter().enumerate() {
        if c >= 0x20 {
            continue;
        }
        push_text(out, &run[last..k]);
        if c == 0 {
            out.extend_from_slice(REPLACEMENT);
        } else {
            out.extend_from_slice(&[
                b'\\',
                b'u',
                b'0',
                b'0',
                HEX[(c >> 4) as usize],
                HEX[(c & 15) as usize],
            ]);
        }
        last = k + 1;
    }
    push_text(out, &run[last..]);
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
