use super::{DecodeError, Document, Elem, ResponseContext, validation::*};
use quick_xml::{
    Reader,
    events::{BytesStart, Event},
};

pub(super) fn parse(context: ResponseContext<'_>) -> Result<Document<'_>, DecodeError> {
    if context.body.len() > context.limits.body_bytes() {
        return Err(DecodeError::Limit("response body"));
    }
    let mut reader = Reader::from_reader(context.body);
    reader.config_mut().trim_text(false);
    let mut state = State::new(context);
    loop {
        let before = offset(&reader)?;
        let event = reader
            .read_event()
            .map_err(|_| DecodeError::Invalid("XML document"))?;
        let after = offset(&reader)?;
        if matches!(event, Event::Eof) {
            break;
        }
        count_node(&mut state.count, context)?;
        state.event(event, before, after)?;
    }
    state.finish()
}

fn offset(reader: &Reader<&[u8]>) -> Result<usize, DecodeError> {
    usize::try_from(reader.buffer_position()).map_err(|_| DecodeError::Invalid("XML document"))
}

struct State<'a> {
    document: Document<'a>,
    stack: Vec<usize>,
    context: ResponseContext<'a>,
    count: usize,
    /// First content error seen outside the root; reported once the document
    /// is known to be well formed, matching the order of the earlier decoder.
    outside: Option<&'static str>,
}

impl<'a> State<'a> {
    fn new(context: ResponseContext<'a>) -> Self {
        Self {
            document: Document {
                body: context.body,
                elems: Vec::new(),
                root: None,
            },
            stack: Vec::new(),
            context,
            count: 0,
            outside: None,
        }
    }

    /// `before` and `after` bound the raw bytes of `event` in the body.
    fn event(&mut self, event: Event<'a>, before: usize, after: usize) -> Result<(), DecodeError> {
        match event {
            Event::DocType(_) => Err(DecodeError::Invalid("XML DTD")),
            Event::Start(start) => {
                let index = self.open(&start, before, after)?;
                self.stack.try_reserve(1)?;
                self.stack.push(index);
                Ok(())
            }
            Event::Empty(start) => self.open(&start, before, after).map(|_| ()),
            Event::End(_) => self.close(before),
            Event::Text(text) => {
                if self.stack.is_empty() && !text.bytes().all(|byte| byte.is_ascii_whitespace()) {
                    self.outside = self.outside.or(Some("XML text outside root"));
                }
                Ok(())
            }
            Event::CData(_) => {
                if self.stack.is_empty() {
                    self.outside = self.outside.or(Some("XML content outside root"));
                }
                Ok(())
            }
            Event::GeneralRef(value) => {
                reference(value)?;
                if self.stack.is_empty() {
                    self.outside = self.outside.or(Some("XML content outside root"));
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn open(
        &mut self,
        start: &BytesStart<'_>,
        tag: usize,
        tag_end: usize,
    ) -> Result<usize, DecodeError> {
        count_attributes(start, &mut self.count, self.context)?;
        if self.stack.len() >= self.context.limits.depth() {
            return Err(DecodeError::Limit("response depth"));
        }
        let index = self.document.elems.len();
        let parent = self.stack.last().copied();
        if parent.is_none() {
            if self.document.root.is_some() {
                return Err(DecodeError::Invalid("XML document root"));
            }
            self.document.root = Some(index);
        }
        self.document.elems.try_reserve(1)?;
        self.document.elems.push(Elem {
            tag,
            tag_end,
            close: tag_end,
            end: index.saturating_add(1),
            parent,
            name_len: start.name().as_ref().len(),
        });
        Ok(index)
    }

    fn close(&mut self, close: usize) -> Result<(), DecodeError> {
        let index = self
            .stack
            .pop()
            .ok_or(DecodeError::Invalid("XML nesting"))?;
        let end = self.document.elems.len();
        let elem = self
            .document
            .elems
            .get_mut(index)
            .ok_or(DecodeError::Invalid("XML nesting"))?;
        elem.close = close;
        elem.end = end;
        Ok(())
    }

    fn finish(self) -> Result<Document<'a>, DecodeError> {
        if !self.stack.is_empty() {
            return Err(DecodeError::Invalid("XML document root"));
        }
        if self.document.root.is_none()
            && self
                .context
                .body
                .iter()
                .any(|byte| !byte.is_ascii_whitespace())
        {
            return Err(DecodeError::Invalid("XML document root"));
        }
        match self.outside {
            Some(message) => Err(DecodeError::Invalid(message)),
            None => Ok(self.document),
        }
    }
}
