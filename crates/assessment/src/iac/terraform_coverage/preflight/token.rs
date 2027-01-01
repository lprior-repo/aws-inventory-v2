use super::PreflightError::{self, ComplexityLimit, Malformed};
use std::borrow::Cow;
use std::str;

pub(super) enum Start {
    Object,
    Array,
    String,
    Number,
    True,
    False,
    Null,
}

pub(super) struct Reader<'a> {
    remaining: &'a [u8],
    owned_bytes_left: usize,
}

impl<'a> Reader<'a> {
    pub(super) const fn new(bytes: &'a [u8]) -> Self {
        Self {
            remaining: bytes,
            owned_bytes_left: bytes.len(),
        }
    }

    pub(super) fn skip_whitespace(&mut self) {
        while let [b' ' | b'\n' | b'\r' | b'\t', tail @ ..] = self.remaining {
            self.remaining = tail;
        }
    }

    pub(super) const fn is_empty(&self) -> bool {
        self.remaining.is_empty()
    }

    pub(super) fn consume(&mut self, byte: u8) -> bool {
        let Some((head, tail)) = self.remaining.split_first() else {
            return false;
        };
        if *head != byte {
            return false;
        }
        self.remaining = tail;
        true
    }

    pub(super) fn require(&mut self, byte: u8) -> Result<(), PreflightError> {
        self.consume(byte).then_some(()).ok_or(Malformed)
    }

    pub(super) fn literal(&mut self, literal: &[u8]) -> Result<(), PreflightError> {
        self.remaining = self.remaining.strip_prefix(literal).ok_or(Malformed)?;
        Ok(())
    }

    pub(super) fn next_item(
        &mut self,
        end: u8,
        comma_needed: bool,
    ) -> Result<bool, PreflightError> {
        if self.consume(end) {
            return Ok(false);
        }
        if comma_needed {
            self.require(b',')?;
            self.skip_whitespace();
        }
        Ok(true)
    }

    pub(super) fn start(&mut self) -> Result<Start, PreflightError> {
        let (head, tail) = self.remaining.split_first().ok_or(Malformed)?;
        let delimited = match head {
            b'{' => Start::Object,
            b'[' => Start::Array,
            b'"' => Start::String,
            b'-' | b'0'..=b'9' => return Ok(Start::Number),
            b't' => return Ok(Start::True),
            b'f' => return Ok(Start::False),
            b'n' => return Ok(Start::Null),
            _ => return Err(Malformed),
        };
        self.remaining = tail;
        Ok(delimited)
    }

    pub(super) fn number(&mut self) -> Result<&'a str, PreflightError> {
        let start = self.remaining;
        self.consume(b'-');
        if !self.consume(b'0') {
            self.digits()?;
        }
        if self.consume(b'.') {
            self.digits()?;
        }
        if self.consume(b'e') || self.consume(b'E') {
            if !self.consume(b'+') {
                self.consume(b'-');
            }
            self.digits()?;
        }
        let len = start.len().saturating_sub(self.remaining.len());
        str::from_utf8(start.get(..len).ok_or(Malformed)?).map_err(|_| Malformed)
    }

    fn digits(&mut self) -> Result<(), PreflightError> {
        let count = self
            .remaining
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        if count == 0 {
            return Err(Malformed);
        }
        self.remaining = self.remaining.get(count..).ok_or(Malformed)?;
        Ok(())
    }

    pub(super) fn string_body(&mut self) -> Result<Cow<'a, str>, PreflightError> {
        let (head, closed) = self.string_run()?;
        if closed {
            return Ok(Cow::Borrowed(head));
        }
        self.escaped_string(head).map(Cow::Owned)
    }

    fn string_run(&mut self) -> Result<(&'a str, bool), PreflightError> {
        let end = self
            .remaining
            .iter()
            .position(|byte| matches!(byte, b'"' | b'\\' | 0..=0x1f))
            .ok_or(Malformed)?;
        let (run, tail) = self.remaining.split_at_checked(end).ok_or(Malformed)?;
        let (terminator, remaining) = tail.split_first().ok_or(Malformed)?;
        if !matches!(terminator, b'"' | b'\\') {
            return Err(Malformed);
        }
        self.remaining = remaining;
        let resolved_run = str::from_utf8(run).map_err(|_| Malformed)?;
        Ok((resolved_run, *terminator == b'"'))
    }

    fn escaped_string(&mut self, mut head: &str) -> Result<String, PreflightError> {
        let mut text = String::new();
        let mut utf8 = [0; 4];
        loop {
            let character = self.escape()?.encode_utf8(&mut utf8);
            let (run, closed) = self.string_run()?;
            let additional = head
                .len()
                .checked_add(character.len())
                .and_then(|len| len.checked_add(run.len()))
                .ok_or(ComplexityLimit)?;
            self.reserve_decoded(&mut text, additional)?;
            text.push_str(head);
            text.push_str(character);
            text.push_str(run);
            if closed {
                return Ok(text);
            }
            head = "";
        }
    }

    fn reserve_decoded(
        &mut self,
        text: &mut String,
        additional: usize,
    ) -> Result<(), PreflightError> {
        self.owned_bytes_left = self
            .owned_bytes_left
            .checked_sub(additional)
            .ok_or(ComplexityLimit)?;
        let len = text.len();
        let needed = len.checked_add(additional).ok_or(ComplexityLimit)?;
        let capacity = text.capacity();
        if needed <= capacity {
            return Ok(());
        }
        let limit = needed.saturating_add(self.owned_bytes_left);
        let target = capacity.saturating_mul(2).max(8).max(needed).min(limit);
        text.try_reserve_exact(target.saturating_sub(len))
            .map_err(|_| ComplexityLimit)
    }

    fn escape(&mut self) -> Result<char, PreflightError> {
        let (escape, tail) = self.remaining.split_first().ok_or(Malformed)?;
        self.remaining = tail;
        match escape {
            b'"' => Ok('"'),
            b'\\' => Ok('\\'),
            b'/' => Ok('/'),
            b'b' => Ok('\u{8}'),
            b'f' => Ok('\u{c}'),
            b'n' => Ok('\n'),
            b'r' => Ok('\r'),
            b't' => Ok('\t'),
            b'u' => self.unicode_escape(),
            _ => Err(Malformed),
        }
    }

    fn unicode_escape(&mut self) -> Result<char, PreflightError> {
        let first = self.hex_quad()?;
        if (0xd800..=0xdbff).contains(&first) {
            self.literal(br"\u")?;
            let second = self.hex_quad()?;
            return char::decode_utf16([first, second])
                .next()
                .and_then(Result::ok)
                .ok_or(Malformed);
        }
        char::from_u32(u32::from(first)).ok_or(Malformed)
    }

    fn hex_quad(&mut self) -> Result<u16, PreflightError> {
        let (digits, tail) = self.remaining.split_at_checked(4).ok_or(Malformed)?;
        self.remaining = tail;
        digits.iter().try_fold(0_u16, |value, &byte| {
            let digit = char::from(byte).to_digit(16).ok_or(Malformed)?;
            let converted_digit = u16::try_from(digit).map_err(|_| Malformed)?;
            Ok(value.saturating_mul(16) | converted_digit)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{ComplexityLimit, Reader};

    #[test]
    fn escaped_string_budget_counts_decoded_utf8_across_tokens() {
        let bytes = br#""\u00e9""\uD83D\uDE00""#;
        let mut exact = Reader::new(bytes);
        exact.owned_bytes_left = 6;
        assert!(exact.consume(b'"'));
        assert_eq!(exact.string_body().as_deref(), Ok("é"));
        assert!(exact.consume(b'"'));
        assert_eq!(exact.string_body().as_deref(), Ok("😀"));
        assert!(exact.is_empty());

        let mut short = Reader::new(bytes);
        short.owned_bytes_left = 5;
        assert!(short.consume(b'"'));
        assert_eq!(short.string_body().as_deref(), Ok("é"));
        assert!(short.consume(b'"'));
        assert_eq!(short.string_body().as_deref(), Err(&ComplexityLimit));
    }
}
