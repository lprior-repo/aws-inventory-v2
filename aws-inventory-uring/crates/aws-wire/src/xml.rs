pub use crate::json::WirePresenceMask;
use crate::json::{DecodeError, Kind, Span, push_text, span_bad, write_string};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tag {
    pub name_start: u32,
    pub name_end: u32,
    pub empty: bool,
}

pub struct XmlCursor<'a, const SIMD: bool = false> {
    b: &'a [u8],
    i: usize,
    presence: WirePresenceMask,
}

#[cfg(all(feature = "simd", any(target_arch = "x86_64", target_arch = "aarch64")))]
use crate::simd;

impl<'a, const SIMD: bool> XmlCursor<'a, SIMD> {
    #[inline(always)]
    pub fn new(b: &'a [u8]) -> Self {
        Self {
            b,
            i: 0,
            presence: WirePresenceMask::EMPTY,
        }
    }

    #[inline(always)]
    pub fn bytes(&self) -> &'a [u8] {
        self.b
    }

    #[inline(always)]
    pub fn position(&self) -> usize {
        self.i
    }

    #[inline(always)]
    pub fn name(&self, t: Tag) -> &'a [u8] {
        &self.b[t.name_start as usize..t.name_end as usize]
    }

    #[inline(always)]
    pub fn local_name(&self, t: Tag) -> &'a [u8] {
        let raw = self.name(t);
        match memchr::memrchr(b':', raw) {
            Some(pos) => &raw[pos + 1..],
            None => raw,
        }
    }

    #[inline(always)]
    pub fn presence(&self) -> WirePresenceMask {
        self.presence
    }

    #[inline(always)]
    pub fn mark_present(&mut self, index: usize) {
        self.presence.set(index);
    }

    #[inline(always)]
    pub fn track_tag(&mut self, t: Tag, members: &[&[u8]]) -> bool {
        let name = self.name(t);
        self.presence.record_xml_name(name, members)
    }

    #[inline(always)]
    pub fn open_and_track(&mut self, lt: usize, members: &[&[u8]]) -> Result<Tag, DecodeError> {
        let tag = self.open(lt)?;
        self.track_tag(tag, members);
        Ok(tag)
    }

    #[inline(always)]
    fn find_lt(&self, from: usize) -> Result<(usize, bool, bool), DecodeError> {
        #[cfg(all(feature = "simd", any(target_arch = "x86_64", target_arch = "aarch64")))]
        if SIMD && crate::json::simd_supported() {
            let mut at = from;
            let mut amp = false;
            let mut dirty = false;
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
            let rest = self.b.get(at..).ok_or(DecodeError::Eof)?;
            let off = memchr::memchr(b'<', rest).ok_or(DecodeError::Eof)?;
            let tail = &rest[..off];
            amp |= memchr::memchr(b'&', tail).is_some();
            dirty |= span_bad::<false>(tail);
            return Ok((at + off, amp, dirty));
        }

        let rest = self.b.get(from..).ok_or(DecodeError::Eof)?;
        let off = memchr::memchr(b'<', rest).ok_or(DecodeError::Eof)?;
        let text = &rest[..off];
        let amp = memchr::memchr(b'&', text).is_some();
        let dirty = span_bad::<false>(text);
        Ok((from + off, amp, dirty))
    }

    #[inline(always)]
    fn find_byte(&self, from: usize, c: u8) -> Result<usize, DecodeError> {
        let rest = self.b.get(from..).ok_or(DecodeError::Eof)?;
        memchr::memchr(c, rest)
            .map(|k| from + k)
            .ok_or(DecodeError::Eof)
    }

    #[inline(always)]
    pub fn lt(&mut self) -> Result<usize, DecodeError> {
        loop {
            let lt = self.find_byte(self.i, b'<')?;
            match self.b.get(lt + 1) {
                Some(b'!') => {
                    if self.b.get(lt..lt + 4) == Some(b"<!--") {
                        let rest = self.b.get(lt + 4..).ok_or(DecodeError::Eof)?;
                        let end = memchr::memmem::find(rest, b"-->").ok_or(DecodeError::Eof)?;
                        self.i = lt + 4 + end + 3;
                    } else {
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

    #[inline(always)]
    pub fn close(&mut self, lt: usize) -> Result<(), DecodeError> {
        self.i = self.find_byte(lt + 2, b'>')? + 1;
        Ok(())
    }

    #[inline(always)]
    pub fn close_fixed<const L: usize>(&mut self, lt: usize, lit: &[u8; L]) -> bool {
        match self.b.get(lt..lt + L) {
            Some(x) if x == lit => {
                self.i = lt + L;
                true
            }
            _ => false,
        }
    }

    #[inline(always)]
    pub fn expect_close_fixed<const L: usize>(
        &mut self,
        lt: usize,
        lit: &[u8; L],
        t: Tag,
    ) -> Result<(), DecodeError> {
        if self.close_fixed(lt, lit) {
            return Ok(());
        }
        self.close_tag_slow(lt, t)
    }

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

    #[cold]
    #[inline(never)]
    fn close_tag_slow(&mut self, lt: usize, t: Tag) -> Result<(), DecodeError> {
        let start = lt + 2;
        let expected = self
            .b
            .get(t.name_start as usize..t.name_end as usize)
            .ok_or(DecodeError::Eof)?;
        let end = start.checked_add(expected.len()).ok_or(DecodeError::Eof)?;
        if self.b.len() < end {
            return Err(DecodeError::Eof);
        }
        if self.b.get(start..end) != Some(expected) {
            return Err(DecodeError::Type(lt));
        }
        let mut at = end;
        loop {
            match self.b.get(at).copied() {
                Some(b'>') => {
                    self.i = at + 1;
                    return Ok(());
                }
                Some(b' ' | b'\t' | b'\r' | b'\n') => at += 1,
                Some(_) => return Err(DecodeError::Type(lt)),
                None => return Err(DecodeError::Eof),
            }
        }
    }

    #[inline(always)]
    pub fn json_str(&self, out: &mut Vec<u8>, s: Span) -> Result<(), DecodeError> {
        #[cfg(all(feature = "simd", any(target_arch = "x86_64", target_arch = "aarch64")))]
        {
            let (a, b) = (s.start as usize, s.end as usize);
            let len = b - a;
            if SIMD && crate::json::simd_supported() && s.kind == Kind::Str && len <= 32 {
                if let Some(w) = self.b.get(a..a + 32) {
                    let w: &[u8; 32] = w.try_into().unwrap_or(&[0; 32]);
                    let special = simd::json_special(w) & (((1u64 << len) - 1) as u32);
                    if special == 0 && !s.dirty {
                        out.reserve(len + 2);
                        out.push(b'"');
                        out.extend_from_slice(&w[..len]);
                        out.push(b'"');
                        return Ok(());
                    }
                }
            }
        }
        json_str(out, self.b, s)
    }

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

    #[inline(always)]
    pub fn open(&mut self, lt: usize) -> Result<Tag, DecodeError> {
        let start = lt + 1;
        let mut at = start;
        #[cfg(all(feature = "simd", any(target_arch = "x86_64", target_arch = "aarch64")))]
        if SIMD && crate::json::simd_supported() {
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

        let term = *self.b.get(name_end).ok_or(DecodeError::Eof)?;
        if term == b'>' {
            self.i = name_end + 1;
            return Ok(Tag {
                name_start: start as u32,
                name_end: name_end as u32,
                empty: false,
            });
        }
        if term == b'/' && self.b.get(name_end + 1) == Some(&b'>') {
            self.i = name_end + 2;
            return Ok(Tag {
                name_start: start as u32,
                name_end: name_end as u32,
                empty: true,
            });
        }

        self.open_with_attrs(start, name_end)
    }

    #[cold]
    #[inline(never)]
    fn open_with_attrs(&mut self, start: usize, name_end: usize) -> Result<Tag, DecodeError> {
        let mut at = name_end;
        loop {
            let rest = self.b.get(at..).ok_or(DecodeError::Eof)?;
            let off = memchr::memchr3(b'>', b'"', b'\'', rest).ok_or(DecodeError::Eof)?;
            let pos = at + off;
            let c = self.b[pos];
            if c == b'>' {
                let empty = pos > name_end && self.b[pos - 1] == b'/';
                self.i = pos + 1;
                return Ok(Tag {
                    name_start: start as u32,
                    name_end: name_end as u32,
                    empty,
                });
            }
            let after_quote = pos + 1;
            let q_rest = self.b.get(after_quote..).ok_or(DecodeError::Eof)?;
            let q_end = memchr::memchr(c, q_rest).ok_or(DecodeError::Eof)?;
            at = after_quote + q_end + 1;
        }
    }

    #[inline]
    pub fn text(&mut self, t: Tag) -> Result<Span, DecodeError> {
        self.read_text(t, |cursor, lt| cursor.close_tag(lt, t))
    }

    #[inline]
    pub fn text_fixed<const L: usize>(
        &mut self,
        t: Tag,
        close_lit: &[u8; L],
    ) -> Result<Span, DecodeError> {
        self.read_text(t, |cursor, lt| cursor.expect_close_fixed(lt, close_lit, t))
    }

    fn read_text(
        &mut self,
        t: Tag,
        close: impl FnOnce(&mut Self, usize) -> Result<(), DecodeError>,
    ) -> Result<Span, DecodeError> {
        let start = self.i;
        if t.empty {
            return text_span(start, start, Kind::Str, false);
        }
        let (mut lt, amp, dirty) = self.find_lt(start)?;
        if self.is_close(lt) {
            close(self, lt)?;
            return text_span(start, lt, if amp { Kind::StrEsc } else { Kind::Str }, dirty);
        }
        loop {
            let section = text_section(self.b, lt)?;
            if self
                .b
                .get(section.end..)
                .is_some_and(|rest| rest.starts_with(b"</"))
            {
                close(self, section.end)?;
                if lt == start
                    && let Some(content) = section.content
                {
                    return text_span(
                        content.start,
                        content.end,
                        Kind::Str,
                        span_bad::<false>(&self.b[content]),
                    );
                }
                return text_span(start, section.end, Kind::StrEsc, true);
            }
            lt = self.find_byte(section.end, b'<')?;
            if self.is_close(lt) {
                close(self, lt)?;
                return text_span(start, lt, Kind::StrEsc, true);
            }
        }
    }

    pub fn skip(&mut self, t: Tag) -> Result<(), DecodeError> {
        if t.empty {
            return Ok(());
        }
        let mut depth = 1usize;
        let mut at = self.i;
        loop {
            let rest = self.b.get(at..).ok_or(DecodeError::Eof)?;
            let off = memchr::memchr(b'<', rest).ok_or(DecodeError::Eof)?;
            let lt = at + off;
            match self.b.get(lt + 1) {
                Some(b'/') => {
                    let close_rest = self.b.get(lt + 2..).ok_or(DecodeError::Eof)?;
                    let gt = lt + 2 + memchr::memchr(b'>', close_rest).ok_or(DecodeError::Eof)?;
                    at = gt + 1;
                    depth -= 1;
                    if depth == 0 {
                        self.i = at;
                        return Ok(());
                    }
                }
                Some(b'!' | b'?') => at = text_section(self.b, lt)?.end,
                Some(_) => {
                    let mut scan = lt + 1;
                    let gt = loop {
                        let t_rest = self.b.get(scan..).ok_or(DecodeError::Eof)?;
                        let hit =
                            memchr::memchr3(b'>', b'"', b'\'', t_rest).ok_or(DecodeError::Eof)?;
                        let pos = scan + hit;
                        let ch = self.b[pos];
                        if ch == b'>' {
                            break pos;
                        }
                        let q_start = pos + 1;
                        let q_rest = self.b.get(q_start..).ok_or(DecodeError::Eof)?;
                        let q_end = memchr::memchr(ch, q_rest).ok_or(DecodeError::Eof)?;
                        scan = q_start + q_end + 1;
                    };
                    if self.b[gt - 1] != b'/' {
                        depth += 1;
                    }
                    at = gt + 1;
                }
                None => return Err(DecodeError::Eof),
            }
        }
    }

    pub fn root(&mut self) -> Result<Tag, DecodeError> {
        let lt = self.lt()?;
        if self.is_close(lt) {
            return Err(DecodeError::Unexpected(lt));
        }
        self.open(lt)
    }
}

fn text_span(start: usize, end: usize, kind: Kind, dirty: bool) -> Result<Span, DecodeError> {
    Ok(Span {
        start: u32::try_from(start).map_err(|_| DecodeError::TooLarge)?,
        end: u32::try_from(end).map_err(|_| DecodeError::TooLarge)?,
        kind,
        dirty,
        ctl: true,
    })
}

struct TextSection {
    content: Option<std::ops::Range<usize>>,
    end: usize,
}

fn text_section(src: &[u8], at: usize) -> Result<TextSection, DecodeError> {
    let rest = src.get(at..).ok_or(DecodeError::Eof)?;
    let (body, delimiter, literal) = if let Some(body) = rest.strip_prefix(b"<![CDATA[") {
        (body, b"]]>".as_slice(), true)
    } else if let Some(body) = rest.strip_prefix(b"<!--") {
        (body, b"-->".as_slice(), false)
    } else if let Some(body) = rest.strip_prefix(b"<?") {
        (body, b"?>".as_slice(), false)
    } else {
        return Err(DecodeError::Type(at));
    };
    let size = memchr::memmem::find(body, delimiter).ok_or(DecodeError::Eof)?;
    let start = src.len() - body.len();
    let end = start + size;
    Ok(TextSection {
        content: literal.then_some(start..end),
        end: end + delimiter.len(),
    })
}

pub fn scan_presence(
    xml: &[u8],
    members: &[&[u8]],
    query_wrapped: bool,
) -> Result<WirePresenceMask, DecodeError> {
    let mut c: XmlCursor<'_, false> = XmlCursor::new(xml);
    let root = c.root()?;
    if root.empty {
        return Ok(WirePresenceMask::EMPTY);
    }
    loop {
        let lt = c.lt()?;
        if c.is_close(lt) {
            c.close_tag(lt, root)?;
            break;
        }
        let child = c.open(lt)?;
        if query_wrapped {
            if !child.empty && c.local_name(child).ends_with(b"Result") {
                loop {
                    let inner_lt = c.lt()?;
                    if c.is_close(inner_lt) {
                        c.close_tag(inner_lt, child)?;
                        break;
                    }
                    let member = c.open_and_track(inner_lt, members)?;
                    if c.presence().all_present(members.len()) {
                        return Ok(c.presence());
                    }
                    c.skip(member)?;
                }
            } else {
                c.skip(child)?;
            }
        } else {
            c.track_tag(child, members);
            if c.presence().all_present(members.len()) {
                return Ok(c.presence());
            }
            c.skip(child)?;
        }
    }
    Ok(c.presence())
}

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

#[inline(always)]
fn eq_at<const W: usize>(a: &[u8], b: &[u8], at: usize) -> bool {
    let word = |s: &[u8]| s.get(at..at + W).and_then(|w| <[u8; W]>::try_from(w).ok());
    matches!((word(a), word(b)), (Some(x), Some(y)) if x == y)
}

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

fn is_xml_char(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\r' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..='\u{10FFFF}'
    )
}

pub fn unescape_into(raw: &[u8], out: &mut Vec<u8>) -> Result<(), DecodeError> {
    let mut i = 0;
    while let Some(off) = memchr::memchr2(b'&', b'<', &raw[i..]) {
        push_text(out, &raw[i..i + off]);
        i += off;
        if raw[i] == b'<' {
            let section = text_section(raw, i)?;
            if let Some(content) = section.content {
                push_text(out, &raw[content]);
            }
            i = section.end;
        } else {
            let (ch, n) = entity(raw, i)?;
            let mut tmp = [0u8; 4];
            out.extend_from_slice(ch.encode_utf8(&mut tmp).as_bytes());
            i += n;
        }
    }
    push_text(out, &raw[i..]);
    Ok(())
}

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
    let mut tmp = Vec::with_capacity(raw.len());
    unescape_into(raw, &mut tmp)?;
    write_string(out, &tmp);
    Ok(())
}

fn decoded_text(src: &[u8], s: Span) -> Result<std::borrow::Cow<'_, [u8]>, DecodeError> {
    let raw = s.as_bytes(src);
    if s.kind != Kind::StrEsc {
        return Ok(std::borrow::Cow::Borrowed(raw));
    }
    let mut decoded = Vec::with_capacity(raw.len());
    unescape_into(raw, &mut decoded)?;
    Ok(std::borrow::Cow::Owned(decoded))
}

#[inline(always)]
pub fn json_num(out: &mut Vec<u8>, src: &[u8], s: Span) -> Result<(), DecodeError> {
    let decoded = decoded_text(src, s)?;
    let raw = trim(&decoded);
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

thread_local! {
    static SCRATCH: std::cell::Cell<Vec<u8>> = const { std::cell::Cell::new(Vec::new()) };
}

const SCRATCH_KEEP: usize = 1 << 20;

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
        if v.capacity() <= SCRATCH_KEEP && SCRATCH.try_with(|c| c.set(v)).is_err() {}
    }
}

#[inline(always)]
pub fn json_bool(out: &mut Vec<u8>, src: &[u8], s: Span) -> Result<(), DecodeError> {
    match trim(&decoded_text(src, s)?) {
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
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Root xmlns=\"urn:x\" a='1>2'>\n{pad}<a>plain</a>\n  <!-- c<o>mment -->\n  <b>x &amp; y &lt;&#x41;&#66;&quot;</b>\n  <e/>\n  <f></f>\n  <nested><x a=\"1>2\"><y/>t</x><!-- <z> --><z>q</z></nested>\n  <long>{}</long>\n</Root>\n",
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
        assert_eq!(walk::<true>(doc.as_bytes()), expect);
    }

    fn decode_text<const SIMD: bool>(doc: &[u8]) -> Result<Vec<u8>, DecodeError> {
        let mut dynamic = XmlCursor::<SIMD>::new(doc);
        let tag = dynamic.root()?;
        let span = dynamic.text(tag)?;
        let mut fixed = XmlCursor::<SIMD>::new(doc);
        let tag = fixed.root()?;
        assert_eq!(fixed.text_fixed(tag, b"</T>")?, span);
        assert_eq!(dynamic.position(), doc.len());
        assert_eq!(fixed.position(), doc.len());
        let mut out = Vec::new();
        dynamic.json_str(&mut out, span)?;
        Ok(out)
    }

    #[test]
    fn cdata_is_literal_while_adjacent_entities_are_decoded()
    -> Result<(), Box<dyn std::error::Error>> {
        for (body, expected) in [
            (
                "<![CDATA[<inner> &amp; \"x\" </T>]]>",
                "<inner> &amp; \"x\" </T>",
            ),
            ("α&amp;<![CDATA[ &lt; ]]>&#x1F642;", "α& &lt; 🙂"),
            ("<![CDATA[]]>", ""),
            ("<![CDATA[a]]><![CDATA[b]]>c", "abc"),
            (
                "before<!--skip--><?thing test?><![CDATA[<]]>after",
                "before<after",
            ),
        ] {
            for pad in [0, 1, 22, 31, 32, 63, 128] {
                let prefix = "x".repeat(pad);
                let doc = format!("<T>{prefix}{body}</T>");
                let want = serde_json::to_vec(&format!("{prefix}{expected}"))?;
                assert_eq!(decode_text::<false>(doc.as_bytes())?, want);
                assert_eq!(decode_text::<true>(doc.as_bytes())?, want);
            }
        }
        Ok(())
    }

    #[test]
    fn cdata_does_not_hide_errors_or_create_phantom_children() -> Result<(), DecodeError> {
        for doc in [
            "<T><![CDATA[x</T>",
            "<T><![CDATA[x]]></Z>",
            "<T>a<inner/></T>",
            "<T><!DOCTYPE x></T>",
        ] {
            for vector in [false, true] {
                let mut c = XmlCursor::<true>::new(doc.as_bytes());
                let t = c.root()?;
                assert!(
                    if vector {
                        c.text_fixed(t, b"</T>")
                    } else {
                        c.text(t)
                    }
                    .is_err()
                );
            }
        }
        let doc = b"<R><A><![CDATA[</A><B/>]]></A><C/></R>";
        let mask = scan_presence(doc, &[b"A", b"B", b"C"], false)?;
        assert_eq!(mask.bits(), 0b101);
        Ok(())
    }

    #[test]
    fn cdata_in_scalar_values_is_concatenated() -> Result<(), DecodeError> {
        for (doc, expected) in [
            ("<T>1<![CDATA[23]]></T>", "123"),
            ("<T><![CDATA[tr]]>ue</T>", "true"),
        ] {
            let mut c = XmlCursor::<false>::new(doc.as_bytes());
            let tag = c.root()?;
            let value = c.text(tag)?;
            let mut out = Vec::new();
            if expected == "true" {
                json_bool(&mut out, doc.as_bytes(), value)?;
            } else {
                json_num(&mut out, doc.as_bytes(), value)?;
            }
            assert_eq!(out, expected.as_bytes());
        }
        Ok(())
    }

    #[test]
    fn open_fast_path_and_open_close_fixed() {
        let doc = b"<Response><Item><Id>abc-123</Id><Empty/></Item></Response>";
        let mut c: XmlCursor<'_> = XmlCursor::new(doc);

        let lt = c.lt().unwrap();
        let root = c.open_fixed(lt, b"<Response>").unwrap();
        assert_eq!(c.name(root), b"Response");
        assert!(!root.empty);

        let lt = c.lt().unwrap();
        let item = c.open_fixed(lt, b"<Item>").unwrap();
        assert_eq!(c.name(item), b"Item");

        let lt = c.lt().unwrap();
        let id = c.open(lt).unwrap();
        assert_eq!(c.name(id), b"Id");
        let span = c.text_fixed(id, b"</Id>").unwrap();
        assert_eq!(span.as_bytes(doc), b"abc-123");

        let lt = c.lt().unwrap();
        let empty = c.open(lt).unwrap();
        assert_eq!(c.name(empty), b"Empty");
        assert!(empty.empty);

        let lt = c.lt().unwrap();
        assert!(c.close_fixed(lt, b"</Item>"));

        let lt = c.lt().unwrap();
        assert!(c.close_fixed(lt, b"</Response>"));
        assert_eq!(c.position(), doc.len());
    }

    #[test]
    fn fast_skip_handles_deep_nesting_attrs_and_comments() {
        let doc = b"<Root><Skip><A attr=\"a>b\" b='c<d'><B/><C><!-- </Skip> --></C></A></Skip><After>ok</After></Root>";
        let mut c: XmlCursor<'_> = XmlCursor::new(doc);
        let root = c.root().unwrap();
        let lt = c.lt().unwrap();
        let skip_tag = c.open(lt).unwrap();
        assert_eq!(c.name(skip_tag), b"Skip");
        c.skip(skip_tag).unwrap();

        let lt = c.lt().unwrap();
        let after = c.open(lt).unwrap();
        assert_eq!(c.name(after), b"After");
        let s = c.text(after).unwrap();
        assert_eq!(s.as_bytes(doc), b"ok");

        let lt = c.lt().unwrap();
        c.close_tag(lt, root).unwrap();
    }

    #[test]
    fn inline_wire_presence_rest_and_query_wrapped() {
        let members: &[&[u8]] = &[b"Tags", b"IsTruncated", b"Missing"];

        let rest = b"<Response><Nested><Tags/></Nested><IsTruncated>false</IsTruncated></Response>";
        let m = scan_presence(rest, members, false).unwrap();
        assert!(!m.contains(0));
        assert!(m.contains(1));
        assert!(!m.contains(2));

        let query = b"<q:ListRoleTagsResponse xmlns:q=\"urn:test\"><q:ListRoleTagsResult><q:Tags><q:member/></q:Tags><q:IsTruncated>true</q:IsTruncated></q:ListRoleTagsResult><q:ResponseMetadata><q:Missing/></q:ResponseMetadata></q:ListRoleTagsResponse>";
        let m = scan_presence(query, members, true).unwrap();
        assert!(m.contains(0));
        assert!(m.contains(1));
        assert!(!m.contains(2));

        let empty_result = b"<q:Response xmlns:q=\"urn:test\"><q:EmptyResult/><q:Metadata><q:Tags/></q:Metadata></q:Response>";
        let m = scan_presence(empty_result, members, true).unwrap();
        assert!(m.is_empty());
    }

    #[test]
    fn json_and_number_helpers() {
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
