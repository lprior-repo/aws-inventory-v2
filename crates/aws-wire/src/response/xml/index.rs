use super::{DecodeError, ResponseContext};
use quick_xml::{
    Reader,
    events::{BytesStart, Event},
};
use std::borrow::Cow;

mod namespace;
mod parser;
pub(super) mod validation;

/// One element as byte offsets into the response body. The index holds no
/// decoded text or attributes; those are re-read from the body on demand.
#[derive(Clone, Copy)]
struct Elem {
    /// Offset of the `<` that opens the start tag.
    tag: usize,
    /// Offset just past the `>` that closes the start tag.
    tag_end: usize,
    /// Offset of the `</` that closes the element; `tag_end` when empty.
    close: usize,
    /// Element ordinal just past this element's subtree.
    end: usize,
    parent: Option<usize>,
    name_len: usize,
}

pub(super) struct Document<'a> {
    body: &'a [u8],
    elems: Vec<Elem>,
    root: Option<usize>,
}

/// Direct child elements of one element, in document order.
pub(super) struct Children<'d> {
    elems: &'d [Elem],
    next: usize,
    end: usize,
}

impl<'a> Document<'a> {
    pub fn parse(context: ResponseContext<'a>) -> Result<Self, DecodeError> {
        parser::parse(context)
    }

    pub fn root(&self) -> Option<usize> {
        self.root
    }

    pub fn parent(&self, node: usize) -> Option<usize> {
        self.elems.get(node).and_then(|elem| elem.parent)
    }

    pub fn children(&self, node: usize) -> Children<'_> {
        let (next, end) = match self.elems.get(node) {
            Some(elem) => (node.saturating_add(1), elem.end),
            None => (0, 0),
        };
        Children {
            elems: &self.elems,
            next,
            end,
        }
    }

    /// Raw bytes between the start tag and the end tag.
    pub fn content(&self, node: usize) -> Result<&'a [u8], DecodeError> {
        let elem = self.elem(node)?;
        self.body
            .get(elem.tag_end..elem.close)
            .ok_or(DecodeError::Invalid("XML element"))
    }

    /// Character data of a scalar element, with entities and CDATA resolved.
    /// Borrows from the body unless the content needs decoding.
    pub fn text(&self, node: usize) -> Result<Cow<'a, str>, DecodeError> {
        let content = self.content(node)?;
        if !content.iter().any(|byte| matches!(byte, b'&' | b'<')) {
            return std::str::from_utf8(content)
                .map(Cow::Borrowed)
                .map_err(|_| DecodeError::Invalid("XML text"));
        }
        decode_mixed(content).map(Cow::Owned)
    }

    /// Local name bytes: the part after the first colon, as `quick_xml` defines it.
    pub fn local_name_bytes(&self, node: usize) -> Result<&'a [u8], DecodeError> {
        let elem = self.elem(node)?;
        let start = elem
            .tag
            .checked_add(1)
            .ok_or(DecodeError::Invalid("XML element"))?;
        let end = start
            .checked_add(elem.name_len)
            .ok_or(DecodeError::Invalid("XML element"))?;
        let name = self
            .body
            .get(start..end)
            .ok_or(DecodeError::Invalid("XML element"))?;
        Ok(match name.iter().position(|byte| *byte == b':') {
            Some(colon) => name.get(colon.saturating_add(1)..).unwrap_or(name),
            None => name,
        })
    }

    pub fn local_name(&self, node: usize) -> Result<&'a str, DecodeError> {
        std::str::from_utf8(self.local_name_bytes(node)?)
            .map_err(|_| DecodeError::Invalid("XML element"))
    }

    /// Re-reads the element's start tag for attribute and namespace checks.
    pub fn start(&self, node: usize) -> Result<BytesStart<'a>, DecodeError> {
        let elem = self.elem(node)?;
        let tag = self
            .body
            .get(elem.tag..elem.tag_end)
            .ok_or(DecodeError::Invalid("XML element"))?;
        match Reader::from_reader(tag).read_event() {
            Ok(Event::Start(start) | Event::Empty(start)) => Ok(start),
            _ => Err(DecodeError::Invalid("XML element")),
        }
    }

    fn elem(&self, node: usize) -> Result<Elem, DecodeError> {
        self.elems
            .get(node)
            .copied()
            .ok_or(DecodeError::Invalid("XML element"))
    }
}

/// Slow path for content containing entities, CDATA, or markup. Markup is an
/// error because a scalar element may not hold child elements.
fn decode_mixed(content: &[u8]) -> Result<String, DecodeError> {
    let mut reader = Reader::from_reader(content);
    let mut value = String::new();
    loop {
        match reader
            .read_event()
            .map_err(|_| DecodeError::Invalid("XML text"))?
        {
            Event::Text(text) => {
                let decoded = quick_xml::escape::unescape(text.as_ref())
                    .map_err(|_| DecodeError::Invalid("XML entity"))?;
                push(&mut value, &decoded)?;
            }
            Event::CData(text) => push(&mut value, text.as_ref())?,
            Event::GeneralRef(reference) => {
                let character = validation::reference(reference)?;
                let mut buffer = [0_u8; 4];
                push(&mut value, character.encode_utf8(&mut buffer))?;
            }
            Event::Start(_) | Event::Empty(_) => {
                return Err(DecodeError::Invalid("nested XML scalar"));
            }
            Event::Eof => return Ok(value),
            _ => {}
        }
    }
}

fn push(value: &mut String, text: &str) -> Result<(), DecodeError> {
    value.try_reserve(text.len())?;
    value.push_str(text);
    Ok(())
}

impl Iterator for Children<'_> {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        if self.next >= self.end {
            return None;
        }
        let node = self.next;
        self.next = self.elems.get(node)?.end;
        Some(node)
    }
}
