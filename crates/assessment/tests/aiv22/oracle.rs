use inventory_core::inventory::ResourceKey;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::Write as FmtWrite;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Link {
    pub(crate) source: String,
    pub(crate) target: String,
    pub(crate) label: String,
    pub(crate) dashed: bool,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Diagram {
    pub(crate) nodes: BTreeSet<String>,
    pub(crate) labels: BTreeMap<String, String>,
    pub(crate) links: Vec<Link>,
}

pub(crate) fn identity_id(key: &ResourceKey) -> String {
    let mut output = String::from("n");
    for part in [
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
    ] {
        output.push('_');
        for byte in part.as_bytes() {
            let _ = write!(output, "{byte:02x}");
        }
    }
    output
}

pub(crate) fn parse(source: &str) -> Result<Diagram, Box<dyn Error>> {
    let mut lines = source.lines();
    if lines.next() != Some("flowchart LR") {
        return Err("missing flowchart LR root".into());
    }
    let mut diagram = Diagram::default();
    for line in lines {
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        if line.starts_with("linkStyle ") {
            parse_link_style(line)?;
            continue;
        }
        if let Some(link) = parse_link(line)? {
            diagram.links.push(link);
            continue;
        }
        let (id, label) = parse_node(line)?;
        if !diagram.nodes.insert(id.clone()) {
            return Err("duplicate Mermaid node definition".into());
        }
        diagram.labels.insert(id, label);
    }
    if diagram
        .links
        .iter()
        .any(|link| !diagram.nodes.contains(&link.source) || !diagram.nodes.contains(&link.target))
    {
        return Err("link endpoint lacks a node definition".into());
    }
    Ok(diagram)
}

fn parse_node(line: &str) -> Result<(String, String), Box<dyn Error>> {
    let open = line.find("[\"").ok_or("node has no quoted label")?;
    if !line.ends_with("\"]") {
        return Err("node line has trailing Mermaid syntax".into());
    }
    let id = line.get(..open).ok_or("node id range invalid")?;
    if id.len() < 2
        || !id.starts_with('n')
        || !id
            .get(1..)
            .ok_or("node id prefix missing")?
            .bytes()
            .all(valid_id_byte)
    {
        return Err("node identifier outside safe grammar".into());
    }
    let label_start = open.checked_add(2).ok_or("node label offset overflow")?;
    let label_end = line
        .len()
        .checked_sub(2)
        .ok_or("node label offset underflow")?;
    let label = line
        .get(label_start..label_end)
        .ok_or("node label range invalid")?;
    Ok((id.to_owned(), decode_label(label)?))
}

fn parse_link(line: &str) -> Result<Option<Link>, Box<dyn Error>> {
    let Some(position) = line.find(" -->|").or_else(|| line.find(" -.->|")) else {
        return Ok(None);
    };
    let marker_end = position
        .checked_add(6)
        .ok_or("arrow marker offset overflow")?;
    let dashed = line.get(position..marker_end) == Some(" -.->|");
    let arrow_length = if dashed { 6usize } else { 5usize };
    let source = line.get(..position).ok_or("source range invalid")?;
    let label_start = position
        .checked_add(arrow_length)
        .ok_or("label offset overflow")?;
    let label_end = line
        .get(label_start..)
        .and_then(|tail| tail.find("| "))
        .and_then(|offset| label_start.checked_add(offset))
        .ok_or("link label terminator missing")?;
    let target_start = label_end.checked_add(2).ok_or("target offset overflow")?;
    let target = line.get(target_start..).ok_or("target range invalid")?;
    if !source.starts_with('n')
        || !source
            .get(1..)
            .ok_or("source id prefix missing")?
            .bytes()
            .all(valid_id_byte)
        || !target.starts_with('n')
        || !target
            .get(1..)
            .ok_or("target id prefix missing")?
            .bytes()
            .all(valid_id_byte)
    {
        return Err("link uses identifier outside safe grammar".into());
    }
    let label = line
        .get(label_start..label_end)
        .ok_or("link label range invalid")?;
    Ok(Some(Link {
        source: source.to_owned(),
        target: target.to_owned(),
        label: decode_label(label)?,
        dashed,
    }))
}

fn parse_link_style(line: &str) -> Result<(), Box<dyn Error>> {
    if line.starts_with("linkStyle ")
        && line.ends_with(";")
        && line.contains("stroke-dasharray:5 5")
        && line.contains("stroke:#777")
    {
        Ok(())
    } else {
        Err("unrecognized link style statement".into())
    }
}

fn valid_id_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn decode_label(value: &str) -> Result<String, Box<dyn Error>> {
    let bytes = value.as_bytes();
    let mut decoded = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = *bytes.get(index).ok_or("label byte missing")?;
        if byte != b'%' {
            decoded.push(byte);
            index = index.checked_add(1).ok_or("label offset overflow")?;
            continue;
        }
        let high = *bytes
            .get(index.checked_add(1).ok_or("percent index overflow")?)
            .ok_or("percent high digit missing")?;
        let low = *bytes
            .get(index.checked_add(2).ok_or("percent index overflow")?)
            .ok_or("percent low digit missing")?;
        decoded.push((hex(high)? << 4) | hex(low)?);
        index = index.checked_add(3).ok_or("label offset overflow")?;
    }
    Ok(String::from_utf8(decoded)?)
}

fn hex(byte: u8) -> Result<u8, Box<dyn Error>> {
    match byte {
        b'0'..=b'9' => byte
            .checked_sub(b'0')
            .ok_or_else(|| "invalid decimal escape".into()),
        b'A'..=b'F' => byte
            .checked_sub(b'A')
            .and_then(|digit| digit.checked_add(10))
            .ok_or_else(|| "invalid uppercase escape".into()),
        b'a'..=b'f' => byte
            .checked_sub(b'a')
            .and_then(|digit| digit.checked_add(10))
            .ok_or_else(|| "invalid lowercase escape".into()),
        _ => Err("invalid percent escape".into()),
    }
}
