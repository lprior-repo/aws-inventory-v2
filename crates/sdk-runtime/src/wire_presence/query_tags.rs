use xmlparser::{ElementEnd, Token, Tokenizer};

#[derive(Default)]
pub(super) struct Evidence {
    pub(super) tags: bool,
    pub(super) truncated: bool,
}

#[derive(Debug, thiserror::Error)]
#[error("malformed AWS Query tag response")]
pub(super) struct Malformed;

#[derive(Clone, Copy)]
enum Element {
    Response,
    Result,
    Tags,
    Member { key: bool, value: bool },
    Field,
    Truncated,
    Marker,
    Other,
}

struct Frame<'a> {
    prefix: &'a str,
    name: &'a str,
    element: Element,
    text_seen: bool,
}

#[derive(Default)]
struct Scan<'a> {
    path: Vec<Frame<'a>>,
    operation: Option<&'a str>,
    result: bool,
    tags: bool,
    incomplete: bool,
    truncated: bool,
    marker: bool,
}

pub(super) fn scan(body: &[u8]) -> Result<Evidence, Malformed> {
    if body.is_empty() {
        return Ok(Evidence::default());
    }
    let xml = std::str::from_utf8(body).map_err(|_| Malformed)?;
    let mut scan = Scan::default();
    for token in Tokenizer::from(xml) {
        match token.map_err(|_| Malformed)? {
            Token::ElementStart { prefix, local, .. } => {
                scan.start(prefix.as_str(), local.as_str())?;
            }
            Token::ElementEnd { end, .. } => end_element(&mut scan, end)?,
            Token::Attribute { local, value, .. }
                if local.as_str() == "nil"
                    && !matches!(value.as_str(), "false" | "0")
                    && scan.path.last().is_some_and(|frame| {
                        matches!(
                            frame.element,
                            Element::Tags
                                | Element::Member { .. }
                                | Element::Field
                                | Element::Truncated
                                | Element::Marker
                        )
                    }) =>
            {
                return Err(Malformed);
            }
            Token::Text { text } => scan.text(text.as_str(), false)?,
            Token::Cdata { text, .. } => scan.text(text.as_str(), true)?,
            Token::DtdStart { .. } | Token::EmptyDtd { .. } | Token::EntityDeclaration { .. } => {
                return Err(Malformed);
            }
            Token::Declaration { .. }
            | Token::ProcessingInstruction { .. }
            | Token::Comment { .. }
            | Token::DtdEnd { .. }
            | Token::Attribute { .. } => {}
        }
    }
    if !scan.path.is_empty() {
        return Err(Malformed);
    }
    Ok(Evidence {
        tags: scan.tags && !scan.incomplete,
        truncated: scan.truncated,
    })
}
fn end_element(scan: &mut Scan<'_>, end: ElementEnd<'_>) -> Result<(), Malformed> {
    match end {
        ElementEnd::Open => Ok(()),
        ElementEnd::Empty => scan.end(None),
        ElementEnd::Close(prefix, local) => scan.end(Some(&(prefix.as_str(), local.as_str()))),
    }
}

impl<'a> Scan<'a> {
    fn start(&mut self, prefix: &'a str, name: &'a str) -> Result<(), Malformed> {
        if self.path.len() >= 32 {
            return Err(Malformed);
        }
        let element = match self.path.last_mut().map(|frame| &mut frame.element) {
            None => {
                self.operation = name.strip_suffix("Response");
                Element::Response
            }
            Some(Element::Response)
                if self
                    .operation
                    .is_some_and(|operation| name.strip_suffix("Result") == Some(operation)) =>
            {
                mark_once(&mut self.result)?;
                Element::Result
            }
            Some(Element::Result) if name == "Tags" => {
                mark_once(&mut self.tags)?;
                Element::Tags
            }
            Some(Element::Result) if name == "IsTruncated" => {
                mark_once(&mut self.truncated)?;
                Element::Truncated
            }
            Some(Element::Result) if name == "Marker" => {
                mark_once(&mut self.marker)?;
                Element::Marker
            }
            Some(Element::Tags) if name == "member" => Element::Member {
                key: false,
                value: false,
            },
            Some(Element::Member { key, .. }) if name == "Key" => {
                mark_once(key)?;
                Element::Field
            }
            Some(Element::Member { value, .. }) if name == "Value" => {
                mark_once(value)?;
                Element::Field
            }
            Some(Element::Tags | Element::Field | Element::Truncated | Element::Marker) => {
                return Err(Malformed);
            }
            _ => Element::Other,
        };
        self.path.push(Frame {
            prefix,
            name,
            element,
            text_seen: false,
        });
        Ok(())
    }

    fn text(&mut self, text: &str, cdata: bool) -> Result<(), Malformed> {
        let Some(frame) = self.path.last_mut() else {
            return Ok(());
        };
        match frame.element {
            Element::Field | Element::Truncated | Element::Marker
                if !text.is_empty() && (cdata || std::mem::replace(&mut frame.text_seen, true)) =>
            {
                if matches!(frame.element, Element::Truncated | Element::Marker) {
                    return Err(Malformed);
                }
                self.incomplete = true;
            }
            Element::Tags | Element::Member { .. } if !text.trim_ascii().is_empty() => {
                return Err(Malformed);
            }
            Element::Response
            | Element::Result
            | Element::Tags
            | Element::Member { .. }
            | Element::Field
            | Element::Truncated
            | Element::Marker
            | Element::Other => {}
        }
        Ok(())
    }

    fn end(&mut self, name: Option<&(&str, &str)>) -> Result<(), Malformed> {
        let frame = self.path.pop().ok_or(Malformed)?;
        if name.is_some_and(|item_name| *item_name != (frame.prefix, frame.name)) {
            return Err(Malformed);
        }
        if let Element::Member { key, value } = frame.element {
            if !key && !value {
                return Err(Malformed);
            }
            self.incomplete |= !key || !value;
        }
        Ok(())
    }
}

fn mark_once(seen: &mut bool) -> Result<(), Malformed> {
    if std::mem::replace(seen, true) {
        return Err(Malformed);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::scan;

    #[test]
    fn query_tags_accept_explicit_empty_values_and_collections()
    -> Result<(), Box<dyn std::error::Error>> {
        for suffix in [
            "<Tags/><IsTruncated>false</IsTruncated>",
            "<Tags/><IsTruncated>true</IsTruncated><Marker>next&amp;part</Marker>",
            "<Tags><member><Key>owner</Key><Value/></member></Tags><IsTruncated>false</IsTruncated>",
            "<q:Tags><q:member><q:Key>owner</q:Key><q:Value></q:Value></q:member></q:Tags><q:IsTruncated>false</q:IsTruncated>",
        ] {
            let body = format!(
                "<q:ListRoleTagsResponse xmlns:q='urn:iam'><q:ListRoleTagsResult>{suffix}</q:ListRoleTagsResult></q:ListRoleTagsResponse>"
            );
            let evidence = scan(body.as_bytes())?;
            if !(evidence.tags && evidence.truncated) {
                return Err(format!("unexpected tag evidence for {suffix}").into());
            }
        }
        Ok(())
    }

    #[test]
    fn query_tags_never_default_missing_members_or_trust_parsing_decoys()
    -> Result<(), Box<dyn std::error::Error>> {
        for suffix in [
            "<Tags><member><Key>bad</Key></member><member><Key>good</Key><Value>v</Value></member></Tags>",
            "<Tags><member><Key>bad</Key></member><member><Value>v</Value></member></Tags>",
            "<Tags><member><Key>bad</Key><!-- > <Value/> --></member></Tags>",
            "<Tags><member><Key><![CDATA[<Value/>]]></Key></member></Tags>",
            "<Tags><member><Key>owner</Key><Value><![CDATA[meaningful]]></Value></member></Tags>",
            "<Tags><member><Key>owner</Key><Value>first<!-- break -->second</Value></member></Tags>",
            "<Tags><member note='> &lt;Value/>'><Key>bad</Key></member></Tags>",
            "<Tags><member><Key>bad</Key><Nested><Value>v</Value></Nested></member></Tags>",
            "<Nested><Tags/></Nested><!-- > <IsTruncated>false</IsTruncated> -->",
        ] {
            let body = format!(
                "<ListTagsForResourceResponse><ListTagsForResourceResult>{suffix}</ListTagsForResourceResult></ListTagsForResourceResponse>"
            );
            let evidence = scan(body.as_bytes())?;
            if evidence.tags || evidence.truncated {
                return Err(format!("unexpected tag evidence for {suffix}").into());
            }
        }
        Ok(())
    }

    #[test]
    fn query_tags_reject_invalid_structure() {
        for suffix in [
            "<Tags><member/></Tags>",
            "<Tags><member><Key>owner</Key><Value nil='true'/></member></Tags>",
            "<Tags><member><Key>owner</Key><Key>again</Key><Value/></member></Tags>",
            "<Tags><member><Key>owner</Value><Value/></member></Tags>",
            "<Tags/><Tags/>",
            "<Tags/><IsTruncated>true</IsTruncated><Marker>first<!--split-->second</Marker>",
            "<Tags/><IsTruncated>true</IsTruncated><Marker><![CDATA[next]]></Marker>",
            "<Tags/><IsTruncated>true</IsTruncated><Marker>first</Marker><Marker>second</Marker>",
        ] {
            let body = format!(
                "<ListRoleTagsResponse><ListRoleTagsResult>{suffix}</ListRoleTagsResult></ListRoleTagsResponse>"
            );
            assert!(scan(body.as_bytes()).is_err(), "{suffix}");
        }
    }
}

#[cfg(test)]
mod invariant_tests;
