use super::*;

pub(super) fn collect_xml(xml: &str) -> Result<ParsedSvg, Box<dyn std::error::Error>> {
    let mut parsed = ParsedSvg::default();
    let mut stack: Vec<String> = Vec::new();
    let mut pending_element: Option<String> = None;
    for token in Tokenizer::from(xml) {
        collect_token(token?, &mut parsed, &mut stack, &mut pending_element)?;
    }
    if !parsed.root_seen
        || !parsed.root_closed
        || parsed.depth != 0
        || !stack.is_empty()
        || pending_element.is_some()
    {
        return Err("incomplete SVG document".into());
    }
    Ok(parsed)
}

fn collect_token(
    token: Token<'_>,
    parsed: &mut ParsedSvg,
    stack: &mut Vec<String>,
    pending_element: &mut Option<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    match token {
        Token::ElementStart { prefix, local, .. } => {
            start_element(prefix, local, parsed, pending_element)?
        }
        Token::Attribute {
            prefix,
            local,
            value,
            ..
        } => {
            let element = pending_element
                .as_deref()
                .ok_or("attribute outside an element start")?;
            let decoded = decode_xml_text(value.as_str())?;
            record_attribute(element, prefix.as_str(), local.as_str(), decoded, parsed)?;
        }
        Token::ElementEnd {
            end: ElementEnd::Open,
            ..
        } => open_element(parsed, stack, pending_element)?,
        Token::ElementEnd {
            end: ElementEnd::Empty,
            ..
        } => empty_element(parsed, stack, pending_element)?,
        Token::ElementEnd {
            end: ElementEnd::Close(prefix, local),
            ..
        } => close_element(prefix, local, parsed, stack)?,
        Token::Text { text } => record_text(text.as_str(), parsed, stack)?,
        Token::Cdata { text, .. } if parsed.current_text.is_some() => {
            parsed
                .current_text
                .as_mut()
                .ok_or("missing text accumulator")?
                .push_str(text.as_str());
        }
        Token::Declaration { .. } | Token::ProcessingInstruction { .. } | Token::Comment { .. }
            if parsed.depth == 0 && parsed.root_seen =>
        {
            return Err("trailing markup after SVG root".into());
        }
        Token::DtdStart { .. } | Token::EmptyDtd { .. } | Token::EntityDeclaration { .. } => {
            return Err("DTD is not permitted in SVG test input".into());
        }
        _ => {}
    }
    Ok(())
}

fn start_element(
    prefix: xmlparser::StrSpan<'_>,
    local: xmlparser::StrSpan<'_>,
    parsed: &mut ParsedSvg,
    pending_element: &mut Option<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let name = qualified_name(prefix.as_str(), local.as_str());
    if parsed.depth == 0 && parsed.root_seen {
        return Err("multiple XML roots".into());
    }
    if parsed.depth == 0 {
        if name != "svg" || parsed.root_closed {
            return Err("expected exactly one unqualified svg root".into());
        }
        parsed.root_seen = true;
    }
    parsed.pending_attributes.clear();
    parsed.element_names.insert(name.clone());
    *pending_element = Some(name);
    Ok(())
}

fn qualified_name(prefix: &str, local: &str) -> String {
    if prefix.is_empty() {
        local.to_owned()
    } else {
        format!("{prefix}:{local}")
    }
}

fn record_attribute(
    element: &str,
    prefix: &str,
    local: &str,
    decoded: String,
    parsed: &mut ParsedSvg,
) -> Result<(), Box<dyn std::error::Error>> {
    if prefix.is_empty() && local == "id" && !parsed.ids.insert(decoded.clone()) {
        return Err("duplicate SVG element id".into());
    }
    let attribute_key = qualified_name(prefix, local);
    if parsed
        .pending_attributes
        .insert(attribute_key, decoded.clone())
        .is_some()
    {
        return Err("duplicate XML attribute".into());
    }
    if prefix.is_empty() {
        parsed
            .attributes
            .entry((element.to_owned(), local.to_owned()))
            .or_default()
            .push(decoded);
    }
    Ok(())
}

fn open_element(
    parsed: &mut ParsedSvg,
    stack: &mut Vec<String>,
    pending_element: &mut Option<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let element = pending_element.take().ok_or("element start missing")?;
    if matches!(element.as_str(), "title" | "desc" | "text") {
        parsed.current_text = Some(String::new());
        parsed.current_text_class = parsed.pending_attributes.get("class").cloned();
    }
    parsed.save_element_attributes()?;
    stack.push(element);
    parsed.depth = parsed.depth.checked_add(1).ok_or("SVG depth overflow")?;
    Ok(())
}

fn empty_element(
    parsed: &mut ParsedSvg,
    stack: &[String],
    pending_element: &mut Option<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let element = pending_element
        .take()
        .ok_or("empty element start missing")?;
    if stack.is_empty() && element != "svg" {
        return Err("non-SVG empty root element".into());
    }
    parsed.save_element_attributes()?;
    if element == "svg" && stack.is_empty() {
        parsed.root_closed = true;
    }
    Ok(())
}

fn close_element(
    prefix: xmlparser::StrSpan<'_>,
    local: xmlparser::StrSpan<'_>,
    parsed: &mut ParsedSvg,
    stack: &mut Vec<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let closing = qualified_name(prefix.as_str(), local.as_str());
    let is_root = stack.len() == 1 && closing == "svg";
    if stack.pop().as_deref() != Some(closing.as_str()) {
        return Err("mismatched element close".into());
    }
    parsed.depth = parsed.depth.checked_sub(1).ok_or("SVG depth underflow")?;
    if is_root {
        parsed.root_closed = true;
    }
    if matches!(closing.as_str(), "title" | "desc" | "text") {
        if let Some(text) = parsed.current_text.take() {
            if parsed.current_text_class.as_deref() == Some("identity") {
                parsed.identity_texts.push(text.clone());
            }
            parsed.texts.push(text);
        }
        parsed.current_text_class = None;
    }
    Ok(())
}

fn record_text(
    text: &str,
    parsed: &mut ParsedSvg,
    stack: &[String],
) -> Result<(), Box<dyn std::error::Error>> {
    if !stack.is_empty() && parsed.current_text.is_some() {
        parsed
            .current_text
            .as_mut()
            .ok_or("missing text accumulator")?
            .push_str(&decode_xml_text(text)?);
    } else if stack.is_empty() && !text.trim().is_empty() {
        return Err("non-whitespace text outside document root".into());
    }
    Ok(())
}

fn decode_xml_text(text: &str) -> Result<String, Box<dyn std::error::Error>> {
    let mut stream = xmlparser::Stream::from(text);
    let mut decoded = String::new();
    while !stream.at_end() {
        if stream.curr_byte()? == b'&' {
            match stream.consume_reference()? {
                xmlparser::Reference::Char(character) => decoded.push(character),
                xmlparser::Reference::Entity(_) => return Err("unexpanded XML entity".into()),
            }
        } else {
            let character = text
                .get(stream.pos()..)
                .ok_or("invalid XML byte cursor")?
                .chars()
                .next()
                .ok_or("missing XML character")?;
            decoded.push(character);
            stream.advance(character.len_utf8());
        }
    }
    Ok(decoded)
}

#[derive(Default)]
pub(super) struct ParsedSvg {
    pub(super) ids: BTreeSet<String>,
    pub(super) attributes: BTreeMap<(String, String), Vec<String>>,
    pub(super) texts: Vec<String>,
    pub(super) identity_texts: Vec<String>,
    pub(super) current_text_class: Option<String>,
    pub(super) root_seen: bool,
    pub(super) root_closed: bool,
    pub(super) depth: usize,
    pub(super) current_text: Option<String>,
    pub(super) pending_attributes: BTreeMap<String, String>,
    pub(super) element_attributes: BTreeMap<String, BTreeMap<String, String>>,
    pub(super) element_names: BTreeSet<String>,
}

impl ParsedSvg {
    fn save_element_attributes(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(id) = self.pending_attributes.get("id") {
            if self
                .element_attributes
                .insert(id.clone(), std::mem::take(&mut self.pending_attributes))
                .is_some()
            {
                return Err("duplicate element attribute record".into());
            }
        } else {
            self.pending_attributes.clear();
        }
        Ok(())
    }
}
