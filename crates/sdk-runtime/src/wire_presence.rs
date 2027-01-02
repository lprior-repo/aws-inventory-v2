mod query_tags;

use aws_smithy_runtime_api::box_error::BoxError;
use xmlparser::{ElementEnd, Token, Tokenizer};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WireProtocol {
    Json,
    Xml,
    QueryXml,
}

pub(crate) const PRESENCE_INTERCEPTOR: &str = "inventory-wire-member-presence";

pub(crate) fn scan(
    protocol: WireProtocol,
    names: &[String],
    body: &[u8],
    success: bool,
) -> Result<Vec<bool>, BoxError> {
    let mut present = match protocol {
        WireProtocol::Json => json_members(body, names),
        WireProtocol::Xml => xml_members(body, names, false),
        WireProtocol::QueryXml => xml_members(body, names, true),
    };
    if protocol == WireProtocol::QueryXml && success && names.iter().any(|name| name == "Tags") {
        let evidence = query_tags::scan(body)?;
        for (name, found) in names.iter().zip(&mut present) {
            apply_tag_evidence(name, found, &evidence);
        }
    }
    Ok(present)
}

fn apply_tag_evidence(name: &str, found: &mut bool, evidence: &query_tags::Evidence) {
    match name {
        "Tags" => *found = evidence.tags,
        "IsTruncated" => *found = evidence.truncated,
        _ => {}
    }
}

fn json_members(body: &[u8], names: &[String]) -> Vec<bool> {
    let mut found = vec![false; names.len()];
    let mut depth = 0usize;
    let mut bytes = body.iter().copied().enumerate();
    while let Some((start, byte)) = bytes.next() {
        if byte == b'"' {
            let mut scan = JsonScan {
                body,
                depth,
                names,
                found: &mut found,
            };
            if scan.string_completes(start, &mut bytes) {
                break;
            }
        } else if matches!(byte, b'{' | b'[') {
            depth = depth.saturating_add(1);
        } else if matches!(byte, b'}' | b']') {
            depth = depth.saturating_sub(1);
        }
    }
    found
}

struct JsonScan<'a> {
    body: &'a [u8],
    depth: usize,
    names: &'a [String],
    found: &'a mut [bool],
}

impl JsonScan<'_> {
    fn string_completes(
        &mut self,
        start: usize,
        bytes: &mut impl Iterator<Item = (usize, u8)>,
    ) -> bool {
        let Some(end) = string_end(bytes) else {
            return true;
        };
        if self.depth != 1 || !is_object_key(self.body, end.saturating_add(1)) {
            return false;
        }
        let Some(key) = self.body.get(start.saturating_add(1)..end) else {
            return false;
        };
        json_key_matches(key, self.names, self.found)
    }
}

fn string_end(bytes: &mut impl Iterator<Item = (usize, u8)>) -> Option<usize> {
    while let Some((index, byte)) = bytes.next() {
        match byte {
            b'"' => return Some(index),
            b'\\' => {
                bytes.next()?;
            }
            _ => {}
        }
    }
    None
}

fn is_object_key(body: &[u8], index: usize) -> bool {
    let rest = match body.get(index..) {
        Some(rest) => rest,
        None => return false,
    };
    let offset = match rest.iter().position(|byte| !byte.is_ascii_whitespace()) {
        Some(offset) => offset,
        None => return false,
    };
    rest.get(offset) == Some(&b':')
}

fn mark_member(key: &[u8], names: &[String], found: &mut [bool]) -> bool {
    let mut complete = true;
    for (name, present) in names.iter().zip(found) {
        *present = *present || key == name.as_bytes();
        complete &= *present;
    }
    complete
}

fn json_key_matches(key: &[u8], names: &[String], found: &mut [bool]) -> bool {
    if key.contains(&b'\\') {
        let decoded = decode_json_key(key);
        return mark_member(&decoded, names, found);
    }
    mark_member(key, names, found)
}

fn decode_json_key(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len());
    let mut index = 0usize;
    while let Some(&byte) = raw.get(index) {
        if byte != b'\\' {
            out.push(byte);
            index = index.saturating_add(1);
            continue;
        }
        index = index.saturating_add(1);
        let Some(&escaped) = raw.get(index) else {
            break;
        };
        index = index.saturating_add(1);
        match escaped {
            b'"' => out.push(b'"'),
            b'\\' => out.push(b'\\'),
            b'/' => out.push(b'/'),
            b'b' => out.push(0x08),
            b'f' => out.push(0x0C),
            b'n' => out.push(b'\n'),
            b'r' => out.push(b'\r'),
            b't' => out.push(b'\t'),
            b'u' => {
                index = decode_unicode_escape(raw, index, &mut out);
                continue;
            }
            _ => out.push(escaped),
        }
    }
    out
}

fn decode_unicode_escape(raw: &[u8], hex: usize, out: &mut Vec<u8>) -> usize {
    let Some(high) = read_hex4(raw, hex) else {
        return hex.saturating_add(4);
    };
    let mut index = hex.saturating_add(4);
    let code_point = if (0xD800..=0xDBFF).contains(&high) {
        surrogate_code_point(raw, high, &mut index)
    } else {
        u32::from(high)
    };
    push_utf8(code_point, out);
    index
}

fn surrogate_code_point(raw: &[u8], high: u16, index: &mut usize) -> u32 {
    let paired = raw.get(*index).is_some_and(|byte| *byte == b'\\')
        && raw
            .get(index.saturating_add(1))
            .is_some_and(|byte| *byte == b'u');
    let Some(low) = read_hex4(raw, index.saturating_add(2)) else {
        return u32::from(high);
    };
    if !paired || !(0xDC00..=0xDFFF).contains(&low) {
        return u32::from(high);
    }
    *index = index.saturating_add(6);
    0x10000_u32
        .saturating_add(u32::from(high.saturating_sub(0xD800)).saturating_mul(0x400))
        .saturating_add(u32::from(low.saturating_sub(0xDC00)))
}

fn read_hex4(raw: &[u8], start: usize) -> Option<u16> {
    let mut value = 0u16;
    for offset in 0..4usize {
        let digit = raw.get(start.saturating_add(offset))?;
        value = value.saturating_mul(16).saturating_add(hex_value(*digit)?);
    }
    Some(value)
}

fn hex_value(byte: u8) -> Option<u16> {
    match byte {
        b'0'..=b'9' => Some(u16::from(byte.saturating_sub(b'0'))),
        b'a'..=b'f' => Some(u16::from(byte.saturating_sub(b'a')).saturating_add(10)),
        b'A'..=b'F' => Some(u16::from(byte.saturating_sub(b'A')).saturating_add(10)),
        _ => None,
    }
}

fn push_utf8(code_point: u32, out: &mut Vec<u8>) {
    if let Some(character) = char::from_u32(code_point) {
        let mut buffer = [0u8; 4];
        let encoded = character.encode_utf8(&mut buffer);
        out.extend_from_slice(encoded.as_bytes());
    }
}

fn xml_members(body: &[u8], names: &[String], query_wrapped: bool) -> Vec<bool> {
    let mut found = vec![false; names.len()];
    let Ok(xml) = std::str::from_utf8(body) else {
        return found;
    };
    let mut depth = 0usize;
    let mut result_depth: Option<usize> = None;
    let mut result_candidate = false;
    for token in Tokenizer::from(xml) {
        let Ok(resolved_token) = token else { break };
        match resolved_token {
            Token::ElementStart { local, .. } => {
                let state = XmlState {
                    result_depth,
                    result_candidate,
                    depth,
                };
                let mut helper = XmlBreak {
                    query_wrapped,
                    names,
                    found: &mut found,
                };
                if helper.start_breaks(local.as_str(), &state) {
                    break;
                }
                result_candidate =
                    query_wrapped && depth == 1 && local.as_str().ends_with("Result");
                depth = depth.saturating_add(1);
            }
            Token::ElementEnd { end, .. } => {
                let state = XmlState {
                    result_depth,
                    result_candidate,
                    depth,
                };
                let next = xml_end(&end, query_wrapped, state);
                result_depth = next.result_depth;
                result_candidate = next.result_candidate;
                depth = next.depth;
            }
            Token::Declaration { .. }
            | Token::ProcessingInstruction { .. }
            | Token::Comment { .. }
            | Token::DtdStart { .. }
            | Token::EmptyDtd { .. }
            | Token::EntityDeclaration { .. }
            | Token::DtdEnd { .. }
            | Token::Attribute { .. }
            | Token::Text { .. }
            | Token::Cdata { .. } => {}
        }
    }
    found
}

struct XmlBreak<'a> {
    query_wrapped: bool,
    names: &'a [String],
    found: &'a mut [bool],
}

impl XmlBreak<'_> {
    fn start_breaks(&mut self, local: &str, state: &XmlState) -> bool {
        let member_depth = if self.query_wrapped {
            state.result_depth
        } else {
            Some(1)
        };
        member_depth == Some(state.depth) && mark_member(local.as_bytes(), self.names, self.found)
    }
}

struct XmlState {
    result_depth: Option<usize>,
    result_candidate: bool,
    depth: usize,
}

fn xml_end(end: &ElementEnd<'_>, query_wrapped: bool, mut state: XmlState) -> XmlState {
    match end {
        ElementEnd::Open => {
            if std::mem::take(&mut state.result_candidate) {
                state.result_depth = Some(state.depth);
            }
            state
        }
        ElementEnd::Empty => {
            state.result_candidate = false;
            state.depth = state.depth.saturating_sub(1);
            state
        }
        ElementEnd::Close(_, local) => {
            if query_wrapped
                && state.result_depth == Some(state.depth)
                && local.as_str().ends_with("Result")
            {
                state.result_depth = None;
            }
            state.depth = state.depth.saturating_sub(1);
            state
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{json_members, xml_members};

    #[test]
    fn json_scans_only_root_members() {
        let names = vec!["Tags".to_owned(), "IsTruncated".to_owned()];
        assert_eq!(
            json_members(br#"{"Nested":{"Tags":[]},"IsTruncated":false}"#, &names),
            vec![false, true]
        );
    }

    #[test]
    fn json_decodes_escaped_member_names() {
        let names = vec!["Tags".to_owned()];
        assert_eq!(json_members(br#"{"\u0054ags":[]}"#, &names), vec![true]);
        let two = vec!["Tags".to_owned(), "IsTruncated".to_owned()];
        assert_eq!(
            json_members(br#"{"Tags":[],"text":"\u0049sTruncated"}"#, &two),
            vec![true, false]
        );
    }

    #[test]
    fn json_escaped_and_truncated_strings_do_not_introduce_members() {
        let names = ["Tags", "Missing"].map(str::to_owned);
        for body in [
            br#"{"text":"\"Missing\":{}","path":"\\","Tags" : []}"#.as_slice(),
            br#"{"Tags":[],"text":"unfinished \"Missing\""#,
        ] {
            assert_eq!(json_members(body, &names), [true, false]);
        }
    }

    #[test]
    fn xml_comments_and_cdata_never_introduce_members() {
        let names = vec!["tagSet".to_owned()];
        assert_eq!(
            xml_members(
                b"<DescribeTagsResponse><!-- > <tagSet/> --></DescribeTagsResponse>",
                &names,
                false
            ),
            vec![false],
            "a comment body must not be scanned as markup",
        );
        assert_eq!(
            xml_members(
                b"<DescribeTagsResponse><![CDATA[<tagSet/>]]></DescribeTagsResponse>",
                &names,
                false
            ),
            vec![false],
            "CDATA content must not be scanned as markup",
        );
    }

    #[test]
    fn xml_scans_root_and_query_result_members() {
        let names = vec!["Tags".to_owned()];
        assert_eq!(
            xml_members(
                b"<Response><Nested><Tags/></Nested></Response>",
                &names,
                false
            ),
            vec![false]
        );
        assert_eq!(
            xml_members(
                b"<ListRoleTagsResponse><ListRoleTagsResult><Tags/></ListRoleTagsResult></ListRoleTagsResponse>",
                &names,
                true
            ),
            vec![true]
        );
    }

    #[test]
    fn ec2_members_sit_directly_under_the_response() {
        let names = vec!["tagSet".to_owned()];
        let body =
            b"<DescribeTagsResponse><requestId>r</requestId><tagSet/></DescribeTagsResponse>";
        assert_eq!(
            super::scan(super::WireProtocol::Xml, &names, body, true).ok(),
            Some(vec![true])
        );
        assert_eq!(
            super::scan(super::WireProtocol::QueryXml, &names, body, true).ok(),
            Some(vec![false]),
            "the Query layout only opens member scope inside a *Result element",
        );
    }

    #[test]
    fn query_result_scope_ends_at_namespaced_close_and_ignores_self_closing_metadata() {
        let names = vec!["Tags".to_owned()];
        assert_eq!(
            xml_members(
                b"<q:Response xmlns:q=\"urn:test\"><q:ListThingResult><q:Nested/></q:ListThingResult><q:Metadata><q:Tags/></q:Metadata></q:Response>",
                &names,
                true,
            ),
            vec![false],
            "a sibling metadata element must not inherit the closed Result scope",
        );
        assert_eq!(
            xml_members(
                b"<q:Response xmlns:q=\"urn:test\"><q:EmptyResult/><q:Metadata><q:Tags/></q:Metadata></q:Response>",
                &names,
                true,
            ),
            vec![false],
            "a self-closing Result element must not open a member scope",
        );
        assert_eq!(
            xml_members(
                b"<q:Response xmlns:q=\"urn:test\"><q:ListThingResult><q:Tags/></q:ListThingResult></q:Response>",
                &names,
                true,
            ),
            vec![true],
            "namespace prefixes must not hide the Result member",
        );
    }

    #[test]
    fn repeated_members_preserve_later_and_missing_flags() {
        let names = ["Tags", "IsTruncated", "Tags", "Missing"].map(str::to_owned);
        let expected = [true, true, true, false];
        assert_eq!(
            json_members(
                br#"{"Tags":[],"Tags":[],"Nested":{"Missing":1},"IsTruncated":false}"#,
                &names,
            ),
            expected
        );
        assert_eq!(
            xml_members(
                b"<Response><ListResult><Tags/><Tags/><Nested><Missing/></Nested><IsTruncated>false</IsTruncated></ListResult></Response>",
                &names,
                true,
            ),
            expected
        );
    }
}
