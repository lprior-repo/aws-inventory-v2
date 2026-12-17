use aws_smithy_types::{base64, date_time::Format, primitive::Encoder};
use inventory_core::catalog::TimestampFormat;
use inventory_core::record::{Key, Value};
use inventory_wire::{Binding, ElementIr, MemberIr, OperationIr, ServiceIr, ShapeIr, ShapeKind};

use super::rest::verify_rest_slots;
use super::shared::{
    bool_value, bytes_value, float32_value, float64_value, int_value, list_items, map_entries,
    structure_members, text_value, time_value, timestamp_text, union_pick,
};
use super::{Capture, TestResult};

struct XmlNode<'a> {
    local: &'a str,
    attrs: Vec<(&'a str, String)>,
    text: String,
    children: Vec<XmlNode<'a>>,
}

pub fn verify_rest_xml(
    service: &ServiceIr,
    shape: &ShapeIr,
    operation: &OperationIr,
    members: &[(&MemberIr, &Value)],
    fields: &std::collections::BTreeMap<Key, Value>,
    capture: &Capture,
) -> TestResult {
    verify_rest_slots(service, shape, operation, members, capture)?;
    let payload = shape
        .members
        .iter()
        .find(|member| member.binding == Binding::Payload);
    if let Some(member) = payload {
        return match fields.get(&Key::Field(member.field)) {
            Some(value) => verify_payload(service, member, value, &capture.body),
            None => verify_empty_body(capture),
        };
    }
    if shape
        .members
        .iter()
        .any(|member| member.binding == Binding::Document)
    {
        let root_members: Vec<(&MemberIr, &Value)> = members
            .iter()
            .filter(|(member, _)| member.binding == Binding::Document)
            .copied()
            .collect();
        return verify_document_root(service, shape, &root_members, &capture.body);
    }
    verify_empty_body(capture)
}

fn verify_empty_body(capture: &Capture) -> TestResult {
    if capture.body.is_empty() {
        Ok(())
    } else {
        Err(format!("xml body expected empty, got {} bytes", capture.body.len()).into())
    }
}

fn verify_payload(
    service: &ServiceIr,
    member: &MemberIr,
    value: &Value,
    body: &[u8],
) -> TestResult {
    let target = service.shape(member.target)?;
    let expected_root = local_name(member.xml_name());
    match &target.kind {
        ShapeKind::Blob => {
            if body != bytes_value(target, value)?.as_slice() {
                return Err("xml payload blob body mismatch".into());
            }
            Ok(())
        }
        ShapeKind::String | ShapeKind::Enum => {
            let expected = text_value(target, value)?;
            let got = std::str::from_utf8(body)?;
            if got != expected {
                return Err(
                    format!("xml payload text body mismatch: {got:?} vs {expected:?}").into(),
                );
            }
            Ok(())
        }
        ShapeKind::Structure => {
            let root = root_element(body, expected_root)?;
            verify_structure(service, target, value, &root)
        }
        ShapeKind::Union => {
            let root = root_element(body, expected_root)?;
            verify_union(service, target, value, &root)
        }
        _ => Err(format!("unsupported xml payload shape {}", target.name).into()),
    }
}

fn verify_document_root(
    service: &ServiceIr,
    shape: &ShapeIr,
    members: &[(&MemberIr, &Value)],
    body: &[u8],
) -> TestResult {
    let root = root_element(body, local_name(shape.xml_name()))?;
    verify_members(service, members, &root)
}

fn root_element<'a>(body: &'a [u8], expected: &str) -> TestResult<XmlNode<'a>> {
    let root = parse_document(body)?;
    if root.local != expected {
        return Err(format!("xml root {} does not match {expected}", root.local).into());
    }
    Ok(root)
}

fn parse_document(body: &[u8]) -> TestResult<XmlNode<'_>> {
    let mut rest = std::str::from_utf8(body)?;
    let mut stack: Vec<XmlNode<'_>> = Vec::new();
    let mut root: Option<XmlNode<'_>> = None;
    while !rest.is_empty() {
        let Some(markup) = rest.strip_prefix('<') else {
            let end = rest.find('<').unwrap_or(rest.len());
            let text = decode_text(&rest[..end])?;
            match stack.last_mut() {
                Some(open) => open.text.push_str(&text),
                None if text.trim().is_empty() => {}
                None => return Err("xml text outside root element".into()),
            }
            rest = &rest[end..];
            continue;
        };
        if let Some(after) = markup.strip_prefix("!--") {
            rest = after.split_once("-->").ok_or("unterminated comment")?.1;
        } else if let Some(after) = markup.strip_prefix('?') {
            rest = after
                .split_once("?>")
                .ok_or("unterminated processing instruction")?
                .1;
        } else if let Some(after) = markup.strip_prefix('/') {
            let (name, tail) = after.split_once('>').ok_or("unterminated close tag")?;
            let node = stack.pop().ok_or("unbalanced close tag")?;
            if node.local != local_name(name.trim()) {
                return Err(format!(
                    "xml close tag {} does not match open {}",
                    name.trim(),
                    node.local
                )
                .into());
            }
            attach(&mut stack, &mut root, node)?;
            rest = tail;
        } else {
            let tag = start_tag(markup)?;
            let node = XmlNode {
                local: local_name(tag.name),
                attrs: tag.attrs,
                text: String::new(),
                children: Vec::new(),
            };
            if tag.self_closing {
                attach(&mut stack, &mut root, node)?;
            } else {
                stack.push(node);
            }
            rest = tag.tail;
        }
    }
    if !stack.is_empty() {
        return Err("unclosed xml element".into());
    }
    root.ok_or_else(|| "xml body has no root element".into())
}

fn attach<'a>(
    stack: &mut [XmlNode<'a>],
    root: &mut Option<XmlNode<'a>>,
    node: XmlNode<'a>,
) -> TestResult {
    match stack.last_mut() {
        Some(parent) => parent.children.push(node),
        None if root.is_none() => *root = Some(node),
        None => return Err("xml document has multiple root elements".into()),
    }
    Ok(())
}

struct StartTag<'a> {
    name: &'a str,
    attrs: Vec<(&'a str, String)>,
    self_closing: bool,
    tail: &'a str,
}

fn start_tag(input: &str) -> TestResult<StartTag<'_>> {
    let name_end = input
        .find(|c: char| c.is_whitespace() || c == '/' || c == '>')
        .ok_or("unterminated start tag")?;
    let name = &input[..name_end];
    if name.is_empty() {
        return Err("xml start tag has no name".into());
    }
    let mut attrs: Vec<(&str, String)> = Vec::new();
    let mut rest = &input[name_end..];
    loop {
        rest = rest.trim_start();
        if let Some(tail) = rest.strip_prefix("/>") {
            return Ok(StartTag {
                name,
                attrs,
                self_closing: true,
                tail,
            });
        }
        if let Some(tail) = rest.strip_prefix('>') {
            return Ok(StartTag {
                name,
                attrs,
                self_closing: false,
                tail,
            });
        }
        let eq = rest.find('=').ok_or("malformed xml attribute")?;
        let attr = rest[..eq].trim();
        if attr.is_empty() || attr.contains(|c: char| c.is_whitespace() || c == '<' || c == '>') {
            return Err("malformed xml attribute".into());
        }
        let quoted = rest[eq + 1..].trim_start();
        let quote = match quoted.chars().next() {
            Some(quote @ ('"' | '\'')) => quote,
            _ => return Err("xml attribute value not quoted".into()),
        };
        let body = &quoted[1..];
        let end = body.find(quote).ok_or("unterminated xml attribute value")?;
        let value = decode_text(&body[..end])?;
        if !is_namespace_declaration(attr) {
            let local = local_name(attr);
            if attrs.iter().any(|(existing, _)| *existing == local) {
                return Err(format!("duplicate xml attribute {local}").into());
            }
            attrs.push((local, value));
        }
        rest = &body[end + 1..];
    }
}

fn is_namespace_declaration(attr: &str) -> bool {
    attr == "xmlns" || attr.starts_with("xmlns:")
}

fn decode_text(raw: &str) -> TestResult<String> {
    if !raw.contains('&') {
        return Ok(raw.to_owned());
    }
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        let semi = after.find(';').ok_or("unterminated xml entity")?;
        out.push(decode_entity(&after[..semi])?);
        rest = &after[semi + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

fn decode_entity(name: &str) -> TestResult<char> {
    let code: Option<u32> = match name {
        "lt" => return Ok('<'),
        "gt" => return Ok('>'),
        "amp" => return Ok('&'),
        "quot" => return Ok('"'),
        "apos" => return Ok('\''),
        _ => match name.strip_prefix("#x") {
            Some(hex) => u32::from_str_radix(hex, 16).ok(),
            None => name.strip_prefix('#').and_then(|dec| dec.parse().ok()),
        },
    };
    match code.and_then(char::from_u32) {
        Some(ch) => Ok(ch),
        None => Err(format!("invalid xml entity {name}").into()),
    }
}

fn local_name(name: &str) -> &str {
    match name.rsplit_once(':') {
        Some((_, local)) => local,
        None => name,
    }
}

fn named<'n, 'a>(node: &'n XmlNode<'a>, local: &str) -> Vec<&'n XmlNode<'a>> {
    node.children
        .iter()
        .filter(|child| child.local == local)
        .collect()
}

fn only<'n, 'a>(node: &'n XmlNode<'a>, local: &str) -> TestResult<&'n XmlNode<'a>> {
    let found = named(node, local);
    match found.as_slice() {
        [child] => Ok(*child),
        _ => Err(format!(
            "xml element {local} under {} occurs {} times, expected 1",
            node.local,
            found.len()
        )
        .into()),
    }
}

fn ensure_shape_of(node: &XmlNode<'_>, children: usize, attrs: usize) -> TestResult {
    if node.children.len() != children {
        return Err(format!(
            "xml element {} has {} child elements, expected {children}",
            node.local,
            node.children.len()
        )
        .into());
    }
    if node.attrs.len() != attrs {
        return Err(format!(
            "xml element {} has {} attributes, expected {attrs}",
            node.local,
            node.attrs.len()
        )
        .into());
    }
    Ok(())
}

fn ensure_blank_text(node: &XmlNode<'_>) -> TestResult {
    if node.text.trim().is_empty() {
        Ok(())
    } else {
        Err(format!("xml element {} has unexpected text", node.local).into())
    }
}

fn verify_members(
    service: &ServiceIr,
    members: &[(&MemberIr, &Value)],
    node: &XmlNode<'_>,
) -> TestResult {
    ensure_blank_text(node)?;
    let mut children = 0;
    let mut attrs = 0;
    for &(member, value) in members {
        if member.xml_attribute {
            verify_attribute(service, member, value, node)?;
            attrs += 1;
        } else {
            children += verify_child(service, member, value, node)?;
        }
    }
    ensure_shape_of(node, children, attrs)
}

fn verify_structure(
    service: &ServiceIr,
    target: &ShapeIr,
    value: &Value,
    node: &XmlNode<'_>,
) -> TestResult {
    let members = structure_members(target, value)?;
    verify_members(service, &members, node)
}

fn verify_union(
    service: &ServiceIr,
    target: &ShapeIr,
    value: &Value,
    node: &XmlNode<'_>,
) -> TestResult {
    let (variant, variant_value) = union_pick(target, value)?;
    verify_members(service, &[(variant, variant_value)], node)
}

fn verify_attribute(
    service: &ServiceIr,
    member: &MemberIr,
    value: &Value,
    node: &XmlNode<'_>,
) -> TestResult {
    let target = service.shape(member.target)?;
    let local = local_name(member.xml_name());
    let got = node
        .attrs
        .iter()
        .find(|(name, _)| *name == local)
        .map(|(_, text)| text.as_str())
        .ok_or_else(|| format!("xml attribute {} missing", member.name))?;
    let expected = scalar_xml_text(target, member.timestamp_format, value)?;
    compare_xml_text(got, &expected)
}

fn verify_child(
    service: &ServiceIr,
    member: &MemberIr,
    value: &Value,
    node: &XmlNode<'_>,
) -> TestResult<usize> {
    let target = service.shape(member.target)?;
    let local = local_name(member.xml_name());
    match &target.kind {
        ShapeKind::List(list) => {
            verify_list(service, member, local, &list.element, target, value, node)
        }
        ShapeKind::Map(map) => verify_map(
            service,
            member,
            local,
            (&map.key, &map.value),
            target,
            value,
            node,
        ),
        _ => {
            let child = only(node, local)?;
            verify_element(service, target, member.timestamp_format, value, child)?;
            Ok(1)
        }
    }
}

fn verify_list(
    service: &ServiceIr,
    member: &MemberIr,
    local: &str,
    element: &ElementIr,
    target: &ShapeIr,
    value: &Value,
    node: &XmlNode<'_>,
) -> TestResult<usize> {
    let items = list_items(target, value)?;
    let element_target = service.shape(element.target)?;
    if member.xml_flattened {
        let entries = named(node, local);
        if entries.len() != items.len() {
            return Err(format!(
                "xml flattened list {local} has {} elements, expected {}",
                entries.len(),
                items.len()
            )
            .into());
        }
        for (entry, item) in entries.into_iter().zip(items.iter().copied()) {
            verify_element(
                service,
                element_target,
                element.timestamp_format,
                item,
                entry,
            )?;
        }
        return Ok(items.len());
    }
    let wrapper = only(node, local)?;
    ensure_blank_text(wrapper)?;
    ensure_shape_of(wrapper, items.len(), 0)?;
    let item_local = local_name(element.xml_name_or("member"));
    let entries = named(wrapper, item_local);
    if entries.len() != items.len() {
        return Err(format!(
            "xml list {local} has {} items, expected {}",
            entries.len(),
            items.len()
        )
        .into());
    }
    for (entry, item) in entries.into_iter().zip(items.iter().copied()) {
        verify_element(
            service,
            element_target,
            element.timestamp_format,
            item,
            entry,
        )?;
    }
    Ok(1)
}

fn verify_map(
    service: &ServiceIr,
    member: &MemberIr,
    local: &str,
    (key, entry_value): (&ElementIr, &ElementIr),
    target: &ShapeIr,
    value: &Value,
    node: &XmlNode<'_>,
) -> TestResult<usize> {
    let entries = map_entries(target, value)?;
    let value_target = service.shape(entry_value.target)?;
    let key_local = local_name(key.xml_name_or("key"));
    let value_local = local_name(entry_value.xml_name_or("value"));
    let entry_nodes = if member.xml_flattened {
        named(node, local)
    } else {
        let wrapper = only(node, local)?;
        ensure_blank_text(wrapper)?;
        ensure_shape_of(wrapper, entries.len(), 0)?;
        named(wrapper, "entry")
    };
    if entry_nodes.len() != entries.len() {
        return Err(format!(
            "xml map {local} has {} entries, expected {}",
            entry_nodes.len(),
            entries.len()
        )
        .into());
    }
    for (entry, (name, item)) in entry_nodes.into_iter().zip(&entries) {
        ensure_blank_text(entry)?;
        ensure_shape_of(entry, 2, 0)?;
        let key_node = only(entry, key_local)?;
        let value_node = only(entry, value_local)?;
        ensure_shape_of(key_node, 0, 0)?;
        compare_xml_text(&key_node.text, name)?;
        verify_element(
            service,
            value_target,
            entry_value.timestamp_format,
            item,
            value_node,
        )?;
    }
    Ok(if member.xml_flattened {
        entries.len()
    } else {
        1
    })
}

fn verify_element(
    service: &ServiceIr,
    target: &ShapeIr,
    near: Option<TimestampFormat>,
    value: &Value,
    node: &XmlNode<'_>,
) -> TestResult {
    match &target.kind {
        ShapeKind::Structure => verify_structure(service, target, value, node),
        ShapeKind::Union => verify_union(service, target, value, node),
        ShapeKind::List(_) | ShapeKind::Map(_) => {
            Err(format!("unsupported nested xml collection {}", target.name).into())
        }
        _ => {
            ensure_shape_of(node, 0, 0)?;
            let expected = scalar_xml_text(target, near, value)?;
            compare_xml_text(&node.text, &expected)
        }
    }
}

fn scalar_xml_text(
    target: &ShapeIr,
    near: Option<TimestampFormat>,
    value: &Value,
) -> TestResult<String> {
    match &target.kind {
        ShapeKind::String | ShapeKind::Enum => text_value(target, value),
        ShapeKind::Boolean => Ok(if bool_value(target, value)? {
            "true".to_owned()
        } else {
            "false".to_owned()
        }),
        ShapeKind::Byte
        | ShapeKind::Short
        | ShapeKind::Integer
        | ShapeKind::Long
        | ShapeKind::IntEnum => Ok(Encoder::from(int_value(target, value)?)
            .encode()
            .to_string()),
        ShapeKind::Float => Ok(Encoder::from(f64::from(float32_value(target, value)?))
            .encode()
            .to_string()),
        ShapeKind::Double => Ok(Encoder::from(float64_value(target, value)?)
            .encode()
            .to_string()),
        ShapeKind::Blob => Ok(base64::encode(bytes_value(target, value)?)),
        ShapeKind::Timestamp => {
            timestamp_text(time_value(target, value)?, near, target, Format::DateTime)
        }
        _ => Err(format!("unsupported xml scalar target {}", target.name).into()),
    }
}

fn compare_xml_text(got: &str, expected: &str) -> TestResult {
    if got == expected {
        Ok(())
    } else {
        Err(format!("xml text mismatch {got:?} vs {expected:?}").into())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        compare_xml_text, ensure_blank_text, ensure_shape_of, named, only, parse_document,
    };

    #[test]
    fn duplicate_attribute_is_rejected() {
        assert!(parse_document(br#"<Root a="1" a="2"/>"#).is_err());
    }

    #[test]
    fn duplicate_child_fails_exact_single_lookup() {
        let root = parse_document(b"<Root><Name>a</Name><Name>b</Name></Root>").unwrap();
        assert!(only(&root, "Name").is_err());
        assert_eq!(named(&root, "Name").len(), 2);
    }

    #[test]
    fn unexpected_child_fails_exact_consumption() {
        let root = parse_document(b"<Root><Name>a</Name><Extra>b</Extra></Root>").unwrap();
        assert!(ensure_shape_of(&root, 1, 0).is_err());
        assert!(ensure_shape_of(&root, 2, 0).is_ok());
    }

    #[test]
    fn unexpected_attribute_fails_exact_consumption() {
        let root = parse_document(br#"<Root x="1"/>"#).unwrap();
        assert!(ensure_shape_of(&root, 0, 0).is_err());
        assert!(ensure_shape_of(&root, 0, 1).is_ok());
    }

    #[test]
    fn missing_required_child_is_rejected() {
        let root = parse_document(b"<Root><Name>a</Name></Root>").unwrap();
        assert!(only(&root, "Missing").is_err());
    }

    #[test]
    fn namespace_declarations_are_not_counted_as_fields() {
        let root = parse_document(br#"<Root xmlns="urn:x" xmlns:a="urn:a" a="1"/>"#).unwrap();
        assert!(ensure_shape_of(&root, 0, 1).is_ok());
    }

    #[test]
    fn stray_text_in_container_is_rejected() {
        let root = parse_document(b"<Root>junk<Name>a</Name></Root>").unwrap();
        assert!(ensure_blank_text(&root).is_err());
    }

    #[test]
    fn entities_decode_in_text() {
        let root = parse_document(b"<R>a&amp;b&#x41;</R>").unwrap();
        assert_eq!(root.text, "a&bA");
    }

    #[test]
    fn mismatched_and_unclosed_elements_are_rejected() {
        assert!(parse_document(b"<A></B>").is_err());
        assert!(parse_document(b"<A><B></A>").is_err());
    }

    #[test]
    fn scalar_text_requires_exact_match() {
        assert!(compare_xml_text("1.0", "1").is_err());
        assert!(compare_xml_text("1", "1").is_ok());
    }
}
