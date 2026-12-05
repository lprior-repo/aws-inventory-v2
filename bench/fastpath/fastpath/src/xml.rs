//! Single-pass XML cursor for AWS query/restXml responses, used by generated
//! decoders. No tree, no allocation: elements are walked in document order,
//! scalar text is captured as spans into the response buffer, and nested
//! structures are transcoded straight to JSON text by generated code.
//!
//! Scope: the XML AWS services emit — elements, attributes (skipped), text,
//! the five predefined entities and numeric character references, comments
//! and processing instructions. CDATA and DOCTYPE are rejected, not guessed.

use crate::json::{DecodeError, Kind, Span, push_text, write_string};

#[derive(Clone, Copy, Debug)]
pub struct Tag {
    pub name_start: u32,
    pub name_end: u32,
    /// `<name/>` (no content, no end tag).
    pub empty: bool,
}

/// `SIMD = true` selects AVX2 scanning; only instantiate it inside an AVX2
/// `#[target_feature]` function (the generated dispatch does this).
pub struct XmlCursor<'a, const SIMD: bool = false> {
    b: &'a [u8],
    i: usize,
}

#[cfg(target_arch = "x86_64")]
mod simd {
    //! SAFETY (whole module): only reached via `XmlCursor<'_, true>`, which is
    //! only constructed inside AVX2 `#[target_feature]` functions entered after
    //! a runtime check; loads read exactly the borrowed 32-byte array.
    use std::arch::x86_64::*;

    /// Bits for `<`, `&`, and bytes that are >= 0x80 or NUL (`bad`) in a 32-byte window.
    #[inline(always)]
    pub fn lt_amp(p: &[u8; 32]) -> (u32, u32, u32) {
        unsafe {
            let v = _mm256_loadu_si256(p.as_ptr().cast());
            let lt =
                _mm256_movemask_epi8(_mm256_cmpeq_epi8(v, _mm256_set1_epi8(b'<' as i8))) as u32;
            let amp =
                _mm256_movemask_epi8(_mm256_cmpeq_epi8(v, _mm256_set1_epi8(b'&' as i8))) as u32;
            // High bit (>= 0x80) or NUL: movemask reads the high bit of each lane.
            let bad = _mm256_movemask_epi8(_mm256_or_si256(
                v,
                _mm256_cmpeq_epi8(v, _mm256_setzero_si256()),
            )) as u32;
            (lt, amp, bad)
        }
    }

    /// Bytes that need escaping in a JSON string: `"`, `\\` and controls (< 0x20).
    #[inline(always)]
    pub fn json_special(p: &[u8; 32]) -> u32 {
        unsafe {
            let v = _mm256_loadu_si256(p.as_ptr().cast());
            let q = _mm256_cmpeq_epi8(v, _mm256_set1_epi8(b'"' as i8));
            let bs = _mm256_cmpeq_epi8(v, _mm256_set1_epi8(b'\\' as i8));
            // unsigned v < 0x20  <=>  max(v, 0x1f) == 0x1f
            let ctl = _mm256_cmpeq_epi8(
                _mm256_max_epu8(v, _mm256_set1_epi8(0x1f)),
                _mm256_set1_epi8(0x1f),
            );
            _mm256_movemask_epi8(_mm256_or_si256(_mm256_or_si256(q, bs), ctl)) as u32
        }
    }

    /// Bits for tag-name terminators: whitespace, `>` and `/`.
    #[inline(always)]
    pub fn name_end(p: &[u8; 32]) -> u32 {
        unsafe {
            let v = _mm256_loadu_si256(p.as_ptr().cast());
            let eq = |b: u8| _mm256_cmpeq_epi8(v, _mm256_set1_epi8(b as i8));
            // bytes <= 0x20 cover space, tab, CR, LF
            let ws = _mm256_cmpeq_epi8(
                _mm256_max_epu8(v, _mm256_set1_epi8(0x20)),
                _mm256_set1_epi8(0x20),
            );
            let m = _mm256_or_si256(_mm256_or_si256(eq(b'>'), eq(b'/')), ws);
            _mm256_movemask_epi8(m) as u32
        }
    }
}

/// NEON backend (aarch64), same API as the AVX2 module.
#[cfg(target_arch = "aarch64")]
mod simd {
    //! SAFETY (whole module): NEON is part of the aarch64 baseline; loads read
    //! exactly the borrowed 32-byte array.
    use crate::json::simd::mask32;
    use std::arch::aarch64::*;

    #[inline(always)]
    #[allow(unused_unsafe)]
    fn load(p: &[u8; 32]) -> (uint8x16_t, uint8x16_t) {
        unsafe { (vld1q_u8(p.as_ptr()), vld1q_u8(p.as_ptr().add(16))) }
    }

    #[inline(always)]
    #[allow(unused_unsafe)]
    fn eq(v: (uint8x16_t, uint8x16_t), b: u8) -> u32 {
        unsafe {
            let n = vdupq_n_u8(b);
            mask32(vceqq_u8(v.0, n), vceqq_u8(v.1, n))
        }
    }

    /// `<`, `&` and bad (NUL or >= 0x80) lanes of a window, as masks.
    #[inline(always)]
    #[allow(unused_unsafe)]
    pub fn lt_amp(p: &[u8; 32]) -> (u32, u32, u32) {
        let v = load(p);
        // Bad = >= 0x80 or NUL.
        let bad = unsafe {
            let hi = vdupq_n_u8(0x80);
            let zero = vdupq_n_u8(0);
            mask32(
                vorrq_u8(vcgeq_u8(v.0, hi), vceqq_u8(v.0, zero)),
                vorrq_u8(vcgeq_u8(v.1, hi), vceqq_u8(v.1, zero)),
            )
        };
        (eq(v, b'<'), eq(v, b'&'), bad)
    }

    #[inline(always)]
    #[allow(unused_unsafe)]
    pub fn json_special(p: &[u8; 32]) -> u32 {
        let v = load(p);
        let ctl = unsafe {
            let t = vdupq_n_u8(0x20);
            mask32(vcltq_u8(v.0, t), vcltq_u8(v.1, t))
        };
        eq(v, b'"') | eq(v, b'\\') | ctl
    }

    #[inline(always)]
    #[allow(unused_unsafe)]
    pub fn name_end(p: &[u8; 32]) -> u32 {
        let v = load(p);
        let ws = unsafe {
            let t = vdupq_n_u8(0x20);
            mask32(vcleq_u8(v.0, t), vcleq_u8(v.1, t))
        };
        eq(v, b'>') | eq(v, b'/') | ws
    }
}

impl<'a, const SIMD: bool> XmlCursor<'a, SIMD> {
    #[inline(always)]
    pub fn new(b: &'a [u8]) -> Self {
        Self { b, i: 0 }
    }

    #[inline(always)]
    pub fn bytes(&self) -> &'a [u8] {
        self.b
    }

    #[inline(always)]
    pub fn name(&self, t: Tag) -> &'a [u8] {
        &self.b[t.name_start as usize..t.name_end as usize]
    }

    /// Position of the next `<` at or after `from`; whether a `&` was seen first; and
    /// whether a byte before it is NUL or >= 0x80 (the text is then `Span::dirty`).
    #[inline(always)]
    fn find_lt(&self, from: usize) -> Result<(usize, bool, bool), DecodeError> {
        let mut at = from;
        let mut amp = false;
        let mut dirty = false;
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        if SIMD {
            while let Some(w) = self.b.get(at..at + 32) {
                let (lt, a, bad) = simd::lt_amp(w.try_into().unwrap_or(&[0; 32]));
                if lt != 0 {
                    let k = lt.trailing_zeros();
                    let below = (1u32 << k) - 1;
                    amp |= a & below != 0;
                    dirty |= bad & below != 0;
                    return Ok((at + k as usize, amp, dirty));
                }
                amp |= a != 0;
                dirty |= bad != 0;
                at += 32;
            }
        }
        while let Some(&c) = self.b.get(at) {
            if c == b'<' {
                return Ok((at, amp, dirty));
            }
            amp |= c == b'&';
            dirty |= c == 0 || c >= 0x80;
            at += 1;
        }
        Err(DecodeError::Eof)
    }

    #[inline(always)]
    fn find_byte(&self, from: usize, c: u8) -> Result<usize, DecodeError> {
        let rest = self.b.get(from..).ok_or(DecodeError::Eof)?;
        memchr::memchr(c, rest)
            .map(|k| from + k)
            .ok_or(DecodeError::Eof)
    }

    /// Next `<` that starts a start or end tag; comments and processing
    /// instructions in between are skipped.
    #[inline(always)]
    pub fn lt(&mut self) -> Result<usize, DecodeError> {
        loop {
            let (lt, _, _) = self.find_lt(self.i)?;
            match self.b.get(lt + 1) {
                Some(b'!') => {
                    if self.b.get(lt..lt + 4) == Some(b"<!--") {
                        let rest = self.b.get(lt + 4..).ok_or(DecodeError::Eof)?;
                        let end = memchr::memmem::find(rest, b"-->").ok_or(DecodeError::Eof)?;
                        self.i = lt + 4 + end + 3;
                    } else {
                        // CDATA / DOCTYPE are not part of AWS responses.
                        return Err(DecodeError::Unexpected(lt));
                    }
                }
                Some(b'?') => {
                    let rest = self.b.get(lt + 2..).ok_or(DecodeError::Eof)?;
                    let end = memchr::memmem::find(rest, b"?>").ok_or(DecodeError::Eof)?;
                    self.i = lt + 2 + end + 2;
                }
                Some(_) => return Ok(lt),
                None => return Err(DecodeError::Eof),
            }
        }
    }

    #[inline(always)]
    pub fn is_close(&self, lt: usize) -> bool {
        self.b.get(lt + 1) == Some(&b'/')
    }

    /// Consume the end tag starting at `lt`.
    #[inline(always)]
    pub fn close(&mut self, lt: usize) -> Result<(), DecodeError> {
        self.i = self.find_byte(lt + 2, b'>')? + 1;
        Ok(())
    }

    /// Consume a common, exact end tag without inspecting the dynamic start tag.
    /// A miss leaves the cursor untouched so callers can use the full validator.
    #[inline(always)]
    fn close_fixed<const L: usize>(&mut self, lt: usize, lit: &[u8; L]) -> bool {
        match self.b.get(lt..lt + L) {
            Some(bytes) if bytes == lit => {
                self.i = lt + L;
                true
            }
            _ => false,
        }
    }

    /// Consume the end tag at `lt`, which must close element `t`: `</name>` with the
    /// same name as the start tag. The usual shape (`>` straight after the name) is
    /// checked with fixed-width compares and inlined; anything else takes
    /// `close_tag_slow`, which applies the full rule.
    #[inline(always)]
    pub fn close_tag(&mut self, lt: usize, t: Tag) -> Result<(), DecodeError> {
        let (ns, ne) = (t.name_start as usize, t.name_end as usize);
        let n = ne.saturating_sub(ns);
        let at = lt + 2;
        if let (Some(expected), Some(got)) = (self.b.get(ns..ne), self.b.get(at..at + n + 1)) {
            if got[n] == b'>' && same_name(&got[..n], expected) {
                self.i = at + n + 1;
                return Ok(());
            }
        }
        self.close_tag_slow(lt, t)
    }

    /// The full end-tag rule: the name runs to the first `>` or whitespace, must equal
    /// the start tag's name, and anything up to the `>` is skipped.
    #[cold]
    #[inline(never)]
    fn close_tag_slow(&mut self, lt: usize, t: Tag) -> Result<(), DecodeError> {
        let start = lt + 2;
        let mut end = start;
        while let Some(&c) = self.b.get(end) {
            if c == b'>' || c <= b' ' {
                break;
            }
            end += 1;
        }
        let expected = self
            .b
            .get(t.name_start as usize..t.name_end as usize)
            .ok_or(DecodeError::Eof)?;
        if self.b.get(start..end) != Some(expected) {
            return Err(DecodeError::Type(lt));
        }
        self.i = self.find_byte(end, b'>')? + 1;
        Ok(())
    }

    /// XML text span -> JSON string. Values up to 32 bytes with nothing to
    /// escape (the common case) are copied with one 32-byte load/store.
    #[inline(always)]
    pub fn json_str(&self, out: &mut Vec<u8>, s: Span) -> Result<(), DecodeError> {
        let (a, b) = (s.start as usize, s.end as usize);
        let len = b - a;
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        if SIMD && s.kind == Kind::Str && len <= 32 {
            if let Some(w) = self.b.get(a..a + 32) {
                let w: &[u8; 32] = w.try_into().unwrap_or(&[0; 32]);
                let special = simd::json_special(w) & (((1u64 << len) - 1) as u32);
                // Bytes >= 0x80 and NUL are not "special" for JSON, but PostgreSQL needs them
                // checked (see `json::push_text`).
                if special == 0 && !s.dirty {
                    out.reserve(34 + 32);
                    let at = out.len();
                    // SAFETY: capacity >= at + 66 (reserved above); we write the
                    // quote, a 32-byte block (only `len` bytes are kept), and the
                    // closing quote, then set the length to cover exactly those.
                    unsafe {
                        let d = out.as_mut_ptr().add(at);
                        d.write(b'"');
                        (d.add(1) as *mut [u8; 32]).write_unaligned(*w);
                        d.add(1 + len).write(b'"');
                        out.set_len(at + len + 2);
                    }
                    return Ok(());
                }
            }
        }
        json_str(out, self.b, s)
    }

    /// Speculative open: if the start tag at `lt` is exactly `lit`
    /// (`<name>`), consume it. Compiles to inline word compares.
    #[inline(always)]
    pub fn open_fixed<const L: usize>(&mut self, lt: usize, lit: &[u8; L]) -> Option<Tag> {
        match self.b.get(lt..lt + L) {
            Some(x) if x == lit => {
                self.i = lt + L;
                Some(Tag {
                    name_start: (lt + 1) as u32,
                    name_end: (lt + L - 1) as u32,
                    empty: false,
                })
            }
            _ => None,
        }
    }

    /// Parse the start tag at `lt` (attributes are skipped).
    #[inline(always)]
    pub fn open(&mut self, lt: usize) -> Result<Tag, DecodeError> {
        let start = lt + 1;
        let mut at = start;
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        if SIMD {
            if let Some(w) = self.b.get(at..at + 32) {
                let m = simd::name_end(w.try_into().unwrap_or(&[0; 32]));
                at = if m != 0 {
                    at + m.trailing_zeros() as usize
                } else {
                    at + 32
                };
            }
        }
        while let Some(&c) = self.b.get(at) {
            if c == b'>' || c == b'/' || c <= b' ' {
                break;
            }
            at += 1;
        }
        let name_end = at;
        if name_end == start {
            return Err(DecodeError::Unexpected(lt));
        }
        // Attributes (only seen on the root in AWS responses): scan to '>' honoring quotes.
        let mut quote = 0u8;
        loop {
            let c = *self.b.get(at).ok_or(DecodeError::Eof)?;
            if quote != 0 {
                if c == quote {
                    quote = 0;
                }
            } else if c == b'"' || c == b'\'' {
                quote = c;
            } else if c == b'>' {
                break;
            }
            at += 1;
        }
        let empty = self.b[at - 1] == b'/' && at - 1 >= name_end;
        self.i = at + 1;
        Ok(Tag {
            name_start: start as u32,
            name_end: name_end as u32,
            empty,
        })
    }

    /// Text content of a scalar element; consumes its end tag.
    /// `Kind::Str` = plain, `Kind::StrEsc` = contains entity references.
    #[inline(always)]
    pub fn text(&mut self, t: Tag) -> Result<Span, DecodeError> {
        if t.empty {
            return Ok(Span {
                start: self.i as u32,
                end: self.i as u32,
                kind: Kind::Str,
                dirty: false,
                ctl: true,
            });
        }
        let start = self.i;
        let (lt, amp, dirty) = self.find_lt(start)?;
        self.finish_text(t, start, lt, amp, dirty, false)
    }

    /// Text content with an exact end-tag fast path for generated scalar fields.
    /// The caller must establish that the literal is the complete closing tag for `t`.
    /// A literal miss uses the same validation as [`Self::text`].
    #[inline(always)]
    pub fn text_fixed<const L: usize>(
        &mut self,
        t: Tag,
        lit: &[u8; L],
    ) -> Result<Span, DecodeError> {
        if t.empty {
            return Ok(Span {
                start: self.i as u32,
                end: self.i as u32,
                kind: Kind::Str,
                dirty: false,
                ctl: true,
            });
        }
        let start = self.i;
        let (lt, amp, dirty) = self.find_lt(start)?;
        let fixed = self.close_fixed(lt, lit);
        self.finish_text(t, start, lt, amp, dirty, fixed)
    }

    #[inline(always)]
    fn finish_text(
        &mut self,
        t: Tag,
        start: usize,
        lt: usize,
        amp: bool,
        dirty: bool,
        fixed: bool,
    ) -> Result<Span, DecodeError> {
        if !fixed {
            if !self.is_close(lt) {
                return Err(DecodeError::Type(lt));
            }
            // The end tag must close `t` like every other end tag.
            self.close_tag(lt, t)?;
        }
        Ok(Span {
            start: start as u32,
            end: lt as u32,
            kind: if amp { Kind::StrEsc } else { Kind::Str },
            dirty,
            ctl: true,
        })
    }

    /// Skip an element and everything inside it.
    pub fn skip(&mut self, t: Tag) -> Result<(), DecodeError> {
        if t.empty {
            return Ok(());
        }
        let mut depth = 1usize;
        loop {
            let lt = self.lt()?;
            if self.is_close(lt) {
                self.close(lt)?;
                depth -= 1;
                if depth == 0 {
                    return Ok(());
                }
            } else if !self.open(lt)?.empty {
                depth += 1;
            }
        }
    }

    /// Open the document element (after the XML declaration).
    pub fn root(&mut self) -> Result<Tag, DecodeError> {
        let lt = self.lt()?;
        if self.is_close(lt) {
            return Err(DecodeError::Unexpected(lt));
        }
        self.open(lt)
    }
}

/// Whether `a` and `b` hold the same bytes. Names of 8 bytes or more are compared in
/// 8-byte words (the last word overlaps the previous one), 4..=7 bytes in two 4-byte
/// words, shorter ones byte by byte. No memcmp call.
#[inline(always)]
fn same_name(a: &[u8], b: &[u8]) -> bool {
    let n = a.len();
    if n != b.len() {
        return false;
    }
    match n {
        0 => true,
        1..=3 => (0..n).all(|i| a.get(i) == b.get(i)),
        4..=7 => eq_at::<4>(a, b, 0) && eq_at::<4>(a, b, n - 4),
        _ => {
            let mut i = 0;
            while i + 8 < n {
                if !eq_at::<8>(a, b, i) {
                    return false;
                }
                i += 8;
            }
            eq_at::<8>(a, b, n - 8)
        }
    }
}

/// Whether the `W` bytes at `at` are equal in both slices (false if either is too short).
#[inline(always)]
fn eq_at<const W: usize>(a: &[u8], b: &[u8], at: usize) -> bool {
    let word = |s: &[u8]| s.get(at..at + W).and_then(|w| <[u8; W]>::try_from(w).ok());
    matches!((word(a), word(b)), (Some(x), Some(y)) if x == y)
}

/// Decode one entity starting at `raw[i] == b'&'`; returns (char, bytes consumed).
#[inline]
fn entity(raw: &[u8], i: usize) -> Result<(char, usize), DecodeError> {
    let semi = memchr::memchr(b';', raw.get(i..).ok_or(DecodeError::Escape(i))?)
        .ok_or(DecodeError::Escape(i))?;
    let body = &raw[i + 1..i + semi];
    let ch = match body {
        b"amp" => '&',
        b"lt" => '<',
        b"gt" => '>',
        b"quot" => '"',
        b"apos" => '\'',
        [b'#', b'x' | b'X', hex @ ..] => char_ref(hex, 16, i)?,
        [b'#', dec @ ..] => char_ref(dec, 10, i)?,
        _ => return Err(DecodeError::Escape(i)),
    };
    Ok((ch, semi + 1))
}

/// Value of a numeric character reference (`digits` in `radix`). A character XML allows is
/// returned as is; NUL, surrogates, non-characters and values past U+10FFFF become U+FFFD.
/// Digits of the wrong radix are malformed.
fn char_ref(digits: &[u8], radix: u32, at: usize) -> Result<char, DecodeError> {
    if digits.is_empty() || !digits.iter().all(|&b| (b as char).is_digit(radix)) {
        return Err(DecodeError::Escape(at));
    }
    let value = std::str::from_utf8(digits)
        .ok()
        .and_then(|d| u32::from_str_radix(d, radix).ok());
    Ok(value
        .and_then(char::from_u32)
        .filter(|&c| is_xml_char(c))
        .unwrap_or('\u{FFFD}'))
}

/// The `Char` production of XML 1.0.
fn is_xml_char(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\r' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..='\u{10FFFF}'
    )
}

/// Append XML text with entities decoded. Plain runs are checked as UTF-8 text
/// (see `json::push_text`), so an invalid byte or NUL becomes U+FFFD.
pub fn unescape_into(raw: &[u8], out: &mut Vec<u8>) -> Result<(), DecodeError> {
    let mut i = 0;
    while let Some(off) = memchr::memchr(b'&', &raw[i..]) {
        push_text(out, &raw[i..i + off]);
        let (ch, n) = entity(raw, i + off)?;
        let mut tmp = [0u8; 4];
        out.extend_from_slice(ch.encode_utf8(&mut tmp).as_bytes());
        i += off + n;
    }
    push_text(out, &raw[i..]);
    Ok(())
}

/// XML text span -> JSON string literal (entities decoded, JSON-escaped).
#[inline(always)]
pub fn json_str(out: &mut Vec<u8>, src: &[u8], s: Span) -> Result<(), DecodeError> {
    let raw = &src[s.start as usize..s.end as usize];
    if s.kind != Kind::StrEsc {
        if s.dirty {
            let mut tmp = Vec::with_capacity(raw.len());
            push_text(&mut tmp, raw);
            write_string(out, &tmp);
        } else {
            write_string(out, raw);
        }
        return Ok(());
    }
    // Rare path (entity references present): decode, then JSON-escape.
    let mut tmp = Vec::with_capacity(raw.len());
    unescape_into(raw, &mut tmp)?;
    write_string(out, &tmp);
    Ok(())
}

/// XML numeric text -> JSON number (validated; empty -> null). Smithy's non-finite doubles
/// (`NaN`, `Infinity`, `-Infinity`) stay strings, as the model's JSON form requires.
#[inline(always)]
pub fn json_num(out: &mut Vec<u8>, src: &[u8], s: Span) -> Result<(), DecodeError> {
    let raw = trim(&src[s.start as usize..s.end as usize]);
    if raw.is_empty() {
        out.extend_from_slice(b"null");
        return Ok(());
    }
    match raw {
        b"NaN" | b"Infinity" | b"-Infinity" => {
            write_string(out, raw);
            Ok(())
        }
        _ => write_json_number(out, raw).ok_or(DecodeError::Number(s.start as usize)),
    }
}

/// Writes `raw` as a JSON number. Accepts an optional sign (a leading `+` is dropped) and
/// leading zeros (dropped), then the fraction and exponent of the JSON grammar. Anything
/// else, including `1-2`, `+`, `e5`, `1.` and `01.5e`, returns `None` and writes nothing.
fn write_json_number(out: &mut Vec<u8>, raw: &[u8]) -> Option<()> {
    let mut i = 0;
    let neg = match raw.first()? {
        b'-' => {
            i = 1;
            true
        }
        b'+' => {
            i = 1;
            false
        }
        _ => false,
    };
    let int_start = i;
    while raw.get(i).is_some_and(u8::is_ascii_digit) {
        i += 1;
    }
    let int = &raw[int_start..i];
    if int.is_empty() {
        return None;
    }
    let int = match int.iter().position(|&c| c != b'0') {
        Some(p) => &int[p..],
        None => b"0",
    };
    let mut frac: &[u8] = &[];
    if raw.get(i) == Some(&b'.') {
        i += 1;
        let fs = i;
        while raw.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        if i == fs {
            return None;
        }
        frac = &raw[fs..i];
    }
    let mut exp: &[u8] = &[];
    if matches!(raw.get(i), Some(b'e' | b'E')) {
        i += 1;
        let es = i;
        if matches!(raw.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        let ds = i;
        while raw.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        if i == ds {
            return None;
        }
        exp = &raw[es..i];
    }
    if i != raw.len() {
        return None;
    }
    if neg {
        out.push(b'-');
    }
    out.extend_from_slice(int);
    if !frac.is_empty() {
        out.push(b'.');
        out.extend_from_slice(frac);
    }
    if !exp.is_empty() {
        out.push(b'e');
        out.extend_from_slice(exp);
    }
    Some(())
}

/// Span of `scratch[start..end]` for a nested value. Offsets are u32 in `Span`, so a
/// scratch buffer that reaches `u32::MAX` bytes is rejected rather than wrapped.
#[inline(always)]
pub fn scratch_span(start: usize, end: usize) -> Result<Span, DecodeError> {
    match (u32::try_from(start), u32::try_from(end)) {
        (Ok(a), Ok(b)) if b < u32::MAX => Ok(Span {
            start: a,
            end: b,
            kind: Kind::Container,
            dirty: false,
            ctl: true,
        }),
        _ => Err(DecodeError::TooLarge),
    }
}

thread_local! {
    static SCRATCH: std::cell::Cell<Vec<u8>> = const { std::cell::Cell::new(Vec::new()) };
}

/// Largest scratch buffer kept for the next page. Larger ones are freed on drop so one big
/// page does not pin its memory on the thread.
const SCRATCH_KEEP: usize = 1 << 20;

/// Per-thread scratch for nested values. Taken at the start of a page and returned on drop,
/// so steady-state pages reuse one allocation instead of allocating per page.
pub struct Scratch(Vec<u8>);

impl Scratch {
    pub fn take() -> Self {
        Scratch(SCRATCH.try_with(std::cell::Cell::take).unwrap_or_default())
    }

    pub fn buf(&mut self) -> &mut Vec<u8> {
        &mut self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let v = std::mem::take(&mut self.0);
        if v.capacity() <= SCRATCH_KEEP {
            let _ = SCRATCH.try_with(|c| c.set(v));
        }
    }
}

#[inline(always)]
pub fn json_bool(out: &mut Vec<u8>, src: &[u8], s: Span) -> Result<(), DecodeError> {
    match trim(&src[s.start as usize..s.end as usize]) {
        b"true" => out.extend_from_slice(b"true"),
        b"false" => out.extend_from_slice(b"false"),
        b"" => out.extend_from_slice(b"null"),
        _ => return Err(DecodeError::Type(s.start as usize)),
    }
    Ok(())
}

#[inline(always)]
pub fn trim(v: &[u8]) -> &[u8] {
    let a = v
        .iter()
        .position(|c| !c.is_ascii_whitespace())
        .unwrap_or(v.len());
    let b = v
        .iter()
        .rposition(|c| !c.is_ascii_whitespace())
        .map_or(a, |e| e + 1);
    &v[a..b]
}

/// RFC 3986 percent-encoding for awsQuery/ec2Query form bodies.
pub fn write_query_value(out: &mut Vec<u8>, v: &[u8]) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for &c in v {
        if c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.' | b'~') {
            out.push(c);
        } else {
            out.extend_from_slice(&[b'%', HEX[(c >> 4) as usize], HEX[(c & 15) as usize]]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walk<const S: bool>(doc: &[u8]) -> Vec<String> {
        let mut c: XmlCursor<'_, S> = XmlCursor::new(doc);
        let root = c.root().unwrap();
        let mut seen = vec![String::from_utf8_lossy(c.name(root)).into_owned()];
        loop {
            let lt = c.lt().unwrap();
            if c.is_close(lt) {
                c.close(lt).unwrap();
                break;
            }
            let t = c.open(lt).unwrap();
            let name = String::from_utf8_lossy(c.name(t)).into_owned();
            if name == "nested" {
                c.skip(t).unwrap();
                seen.push("nested(skipped)".into());
            } else {
                let s = c.text(t).unwrap();
                let mut v = Vec::new();
                unescape_into(&doc[s.start as usize..s.end as usize], &mut v).unwrap();
                seen.push(format!("{name}={}", String::from_utf8(v).unwrap()));
            }
        }
        seen
    }

    #[test]
    fn walks_elements_entities_comments_and_empty_tags() {
        let pad = " ".repeat(40);
        let doc = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Root xmlns=\"urn:x\" a='1>2'>\n{pad}<a>plain</a>\n  <!-- c<o>mment -->\n  <b>x &amp; y &lt;&#x41;&#66;&quot;</b>\n  <e/>\n  <f></f>\n  <nested><x><y/>t</x><z>q</z></nested>\n  <long>{}</long>\n</Root>\n",
            "v".repeat(70)
        );
        let expect = vec![
            "Root".to_string(),
            "a=plain".into(),
            "b=x & y <AB\"".into(),
            "e=".into(),
            "f=".into(),
            "nested(skipped)".into(),
            format!("long={}", "v".repeat(70)),
        ];
        assert_eq!(walk::<false>(doc.as_bytes()), expect);
        if crate::simd_supported() {
            #[cfg(target_arch = "x86_64")]
            // SAFETY: simd_supported() checked the features at runtime.
            assert_eq!(unsafe { walk_avx2(doc.as_bytes()) }, expect);
            #[cfg(target_arch = "aarch64")]
            assert_eq!(walk::<true>(doc.as_bytes()), expect);
        }
    }

    #[test]
    fn fixed_text_fast_path_preserves_span_and_fallback_validation() {
        let doc = b"<Root><Value>x</Value></Root>";
        let mut c: XmlCursor<'_, false> = XmlCursor::new(doc);
        let root = c.root().unwrap();
        let value_start = c.lt().unwrap();
        let value = c.open(value_start).unwrap();
        let span = c.text_fixed(value, b"</Value>").unwrap();
        assert_eq!(&doc[span.start as usize..span.end as usize], b"x");
        assert_eq!(&doc[c.lt().unwrap()..][..7], b"</Root>");
        let root_close = c.lt().unwrap();
        c.close_tag(root_close, root).unwrap();

        let doc = b"<Root><Value>x</Value ></Root>";
        let mut c: XmlCursor<'_, false> = XmlCursor::new(doc);
        let root = c.root().unwrap();
        let value_start = c.lt().unwrap();
        let value = c.open(value_start).unwrap();
        let span = c.text_fixed(value, b"</Value>").unwrap();
        assert_eq!(&doc[span.start as usize..span.end as usize], b"x");
        let root_close = c.lt().unwrap();
        c.close_tag(root_close, root).unwrap();

        let doc = b"<Root><Value>x</Other></Root>";
        let mut c: XmlCursor<'_, false> = XmlCursor::new(doc);
        let _root = c.root().unwrap();
        let value_start = c.lt().unwrap();
        let value = c.open(value_start).unwrap();
        let close = c.lt().unwrap();
        assert_eq!(
            c.text_fixed(value, b"</Value>"),
            Err(DecodeError::Type(close))
        );
        assert_eq!(c.lt().unwrap(), close);
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,bmi1,bmi2,popcnt")]
    unsafe fn walk_avx2(doc: &[u8]) -> Vec<String> {
        walk::<true>(doc)
    }

    #[test]
    fn json_helpers() {
        let src = b"a&quot;b\\c 12 true";
        let mut out = Vec::new();
        json_str(
            &mut out,
            src,
            Span {
                start: 0,
                end: 10,
                kind: Kind::StrEsc,
                dirty: false,
                ctl: true,
            },
        )
        .unwrap();
        assert_eq!(out, br#""a\"b\\c""#);
        out.clear();
        json_num(
            &mut out,
            src,
            Span {
                start: 11,
                end: 13,
                kind: Kind::Str,
                dirty: false,
                ctl: true,
            },
        )
        .unwrap();
        json_bool(
            &mut out,
            src,
            Span {
                start: 14,
                end: 18,
                kind: Kind::Str,
                dirty: false,
                ctl: true,
            },
        )
        .unwrap();
        assert_eq!(out, b"12true");
        let mut q = Vec::new();
        write_query_value(&mut q, b"a+b/c= d~");
        assert_eq!(q, b"a%2Bb%2Fc%3D%20d~");
    }
}

#[cfg(test)]
mod value_tests {
    use super::*;

    fn num(raw: &str) -> Result<String, DecodeError> {
        let src = raw.as_bytes();
        let s = Span {
            start: 0,
            end: src.len() as u32,
            kind: Kind::Num,
            dirty: false,
            ctl: true,
        };
        let mut out = Vec::new();
        json_num(&mut out, src, s).map(|()| String::from_utf8(out).unwrap())
    }

    #[test]
    fn xml_numbers_become_valid_json_numbers() {
        assert_eq!(num("42").unwrap(), "42");
        assert_eq!(num("-0.5e+10").unwrap(), "-0.5e+10");
        assert_eq!(num("+7").unwrap(), "7");
        assert_eq!(num("007").unwrap(), "7");
        assert_eq!(num(" 12 ").unwrap(), "12");
        assert_eq!(num("").unwrap(), "null");
        assert_eq!(num("NaN").unwrap(), "\"NaN\"");
        assert_eq!(num("-Infinity").unwrap(), "\"-Infinity\"");
    }

    #[test]
    fn malformed_xml_numbers_are_rejected() {
        for bad in [
            "1-2", "+", "-", "e5", "1.", ".5", "1e", "1e+", "--1", "1.2.3", "0x1f", "1 2", "5e5e5",
        ] {
            assert!(
                matches!(num(bad), Err(DecodeError::Number(0))),
                "accepted {bad:?}"
            );
        }
    }

    #[test]
    fn scratch_offsets_stop_before_u32_max() {
        assert_eq!(scratch_span(0, 10).unwrap().end, 10);
        assert!(matches!(
            scratch_span(0, u32::MAX as usize),
            Err(DecodeError::TooLarge)
        ));
        assert!(matches!(
            scratch_span(0, u32::MAX as usize + 1),
            Err(DecodeError::TooLarge)
        ));
    }

    #[test]
    fn scratch_buffer_is_kept_for_the_next_page() {
        let capacity = {
            let mut s = Scratch::take();
            s.buf().extend_from_slice(&[0u8; 4096]);
            s.buf().capacity()
        };
        let again = Scratch::take();
        assert!(again.0.capacity() >= capacity);
    }
}
