use inventory_core::inventory::ResourceKey;
use std::collections::BTreeSet;
use xmlparser::{ElementEnd, Stream, Token, Tokenizer};

const NODE_WIDTH: usize = 160;
const NODE_HEIGHT: usize = 60;
const COLUMN_PITCH: usize = 200;
const ROW_PITCH: usize = 100;
const _: () = {
    assert!(COLUMN_PITCH >= NODE_WIDTH);
    assert!(ROW_PITCH >= NODE_HEIGHT);
};

const MAX_XML_BYTES: usize = 8_388_608;
const MAX_XML_DEPTH: usize = 16;
const MAX_XML_TOKENS: usize = 100_000;
const MAX_XML_ATTRIBUTES: usize = 139;
const MAX_EDGE_EVIDENCE_KEYS: usize = 64;
const MAX_EDGE_CANDIDATES: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct Geometry {
    pub(crate) x: Option<String>,
    pub(crate) y: Option<String>,
    pub(crate) width: Option<String>,
    pub(crate) height: Option<String>,
    pub(crate) relative: Option<String>,
    pub(crate) as_geometry: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Cell {
    pub(crate) id: String,
    pub(crate) parent: Option<String>,
    pub(crate) value: Option<String>,
    pub(crate) vertex: bool,
    pub(crate) edge: bool,
    pub(crate) source: Option<String>,
    pub(crate) target: Option<String>,
    pub(crate) target_account: Option<String>,
    pub(crate) target_region: Option<String>,
    pub(crate) target_kind: Option<String>,
    pub(crate) target_value: Option<String>,
    pub(crate) account: Option<String>,
    pub(crate) region: Option<String>,
    pub(crate) kind: Option<String>,
    pub(crate) resolution: Option<String>,
    pub(crate) provenance: Option<String>,
    pub(crate) evidence_keys: Vec<String>,
    pub(crate) candidates: Vec<String>,
    pub(crate) geometry: Option<Geometry>,
}

fn stable_identity(encoded: &str) -> Result<[String; 4], ParseError> {
    if !encoded.starts_with('n') {
        return Err(ParseError::InvalidTopology);
    }
    let mut fields = std::array::from_fn(|_| String::new());
    let bytes = encoded.as_bytes();
    let mut offset = 1usize;
    for field in &mut fields {
        let end = offset.checked_add(16).ok_or(ParseError::InvalidTopology)?;
        let length_text =
            std::str::from_utf8(bytes.get(offset..end).ok_or(ParseError::InvalidTopology)?)
                .map_err(|_| ParseError::InvalidTopology)?;
        let length =
            usize::from_str_radix(length_text, 16).map_err(|_| ParseError::InvalidTopology)?;
        offset = end.checked_add(1).ok_or(ParseError::InvalidTopology)?;
        if bytes.get(end) != Some(&b':') {
            return Err(ParseError::InvalidTopology);
        }
        let encoded_length = length.checked_mul(2).ok_or(ParseError::InvalidTopology)?;
        let next_end = offset
            .checked_add(encoded_length)
            .ok_or(ParseError::InvalidTopology)?;
        let hex = bytes
            .get(offset..next_end)
            .ok_or(ParseError::InvalidTopology)?;
        let mut decoded = Vec::new();
        decoded
            .try_reserve_exact(length)
            .map_err(|_| ParseError::Allocation)?;
        for pair in hex.chunks_exact(2) {
            let digits = std::str::from_utf8(pair).map_err(|_| ParseError::InvalidTopology)?;
            decoded.push(u8::from_str_radix(digits, 16).map_err(|_| ParseError::InvalidTopology)?);
        }
        let resolved_decoded =
            String::from_utf8(decoded).map_err(|_| ParseError::InvalidTopology)?;
        field
            .try_reserve_exact(resolved_decoded.len())
            .map_err(|_| ParseError::Allocation)?;
        field.push_str(&resolved_decoded);
        offset = next_end;
    }
    if offset != bytes.len() {
        return Err(ParseError::InvalidTopology);
    }
    Ok(fields)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Document {
    pub(crate) model_root: bool,
    pub(crate) root_closed: bool,
    pub(crate) wrapped: bool,
    pub(crate) root_attributes: BTreeSet<String>,
    pub(crate) cell_ids: BTreeSet<String>,
    pub(crate) vertex_ids: BTreeSet<String>,
    pub(crate) vertices: Vec<Cell>,
    pub(crate) edge_cells: Vec<Cell>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ParseError {
    TooLarge,
    Malformed,
    UnsupportedMarkup,
    DepthLimit,
    TokenLimit,
    AttributeLimit,
    DuplicateAttribute,
    DuplicateCellId,
    MissingCellId,
    MissingRoot,
    InvalidTopology,
    Allocation,
    UnknownEntity,
    InvalidEntity,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{self:?}")
    }
}

impl std::error::Error for ParseError {}

#[derive(Default)]
struct RawGeometry {
    x: Option<String>,
    y: Option<String>,
    width: Option<String>,
    height: Option<String>,
    relative: Option<String>,
    as_geometry: Option<String>,
}

#[derive(Default)]
struct Frame {
    prefix: String,
    name: String,
    cell: Option<Cell>,
    geometry: Option<RawGeometry>,
    text: String,
    seen_attributes: BTreeSet<String>,
}

fn append_text(buffer: &mut String, text: &str) -> Result<(), ParseError> {
    let capacity = buffer
        .len()
        .checked_add(text.len())
        .ok_or(ParseError::TooLarge)?;
    if capacity > MAX_XML_BYTES {
        return Err(ParseError::TooLarge);
    }
    buffer
        .try_reserve(text.len())
        .map_err(|_| ParseError::Allocation)?;
    buffer.push_str(text);
    Ok(())
}

fn decode_references(raw: &str) -> Result<String, ParseError> {
    let mut result = String::new();
    result
        .try_reserve(raw.len().min(MAX_XML_BYTES))
        .map_err(|_| ParseError::Allocation)?;
    let mut stream = Stream::from(raw);
    while !stream.at_end() {
        let start = stream.pos();
        let plain = stream
            .consume_chars(|_, character| character != '&')
            .map_err(|_| ParseError::InvalidEntity)?;
        if !plain.is_empty() {
            append_text(&mut result, plain.as_str())?;
        } else {
            match stream
                .consume_reference()
                .map_err(|_| ParseError::InvalidEntity)?
            {
                xmlparser::Reference::Char(character) => {
                    result
                        .try_reserve(character.len_utf8())
                        .map_err(|_| ParseError::Allocation)?;
                    result.push(character);
                }
                xmlparser::Reference::Entity(_) => return Err(ParseError::UnknownEntity),
            }
        }
        if stream.pos() <= start {
            return Err(ParseError::InvalidEntity);
        }
    }
    Ok(result)
}

fn bounded_copy(value: &str) -> Result<String, ParseError> {
    if value.len() > MAX_XML_BYTES {
        return Err(ParseError::TooLarge);
    }
    let mut result = String::new();
    result
        .try_reserve_exact(value.len())
        .map_err(|_| ParseError::Allocation)?;
    result.push_str(value);
    Ok(result)
}

fn parse_geometry(raw: RawGeometry) -> Result<Geometry, ParseError> {
    let relative = match raw.relative.as_deref() {
        None => false,
        Some("1") => true,
        _ => return Err(ParseError::InvalidTopology),
    };
    if raw.as_geometry.as_deref() != Some("geometry") {
        return Err(ParseError::InvalidTopology);
    }
    if relative {
        if raw.x.is_some() || raw.y.is_some() || raw.width.is_some() || raw.height.is_some() {
            return Err(ParseError::InvalidTopology);
        }
    } else {
        for value in [&raw.x, &raw.y, &raw.width, &raw.height] {
            value
                .as_deref()
                .ok_or(ParseError::InvalidTopology)?
                .parse::<usize>()
                .map_err(|_| ParseError::InvalidTopology)?;
        }
    }
    Ok(Geometry {
        x: raw.x,
        y: raw.y,
        width: raw.width,
        height: raw.height,
        relative: raw.relative,
        as_geometry: raw.as_geometry,
    })
}

fn candidates_are_canonical(candidates: &[String]) -> Result<bool, ParseError> {
    let mut previous: Option<[String; 4]> = None;
    for candidate in candidates {
        let current = stable_identity(candidate)?;
        if identity_components_id("n", [&current[0], &current[1], &current[2], &current[3]])
            != *candidate
            || previous.as_ref().is_some_and(|prior| prior >= &current)
        {
            return Ok(false);
        }
        previous = Some(current);
    }
    Ok(true)
}

fn close_frame(
    stack: &mut Vec<Frame>,
    document: &mut Document,
    close: Option<(&str, &str)>,
) -> Result<(), ParseError> {
    let mut frame = stack.pop().ok_or(ParseError::Malformed)?;
    if close.is_some_and(|(prefix, name)| prefix != frame.prefix || name != frame.name) {
        return Err(ParseError::Malformed);
    }
    if stack.is_empty() {
        if frame.name != "mxGraphModel" || !document.model_root || document.root_closed {
            return Err(ParseError::Malformed);
        }
        document.root_closed = true;
    } else if stack.len() == 1 {
        if frame.name != "root" || !document.model_root || document.wrapped {
            return Err(ParseError::Malformed);
        }
        document.wrapped = true;
    }
    if let Some(raw_geometry) = frame.geometry {
        let parent = stack.last_mut().ok_or(ParseError::Malformed)?;
        let cell = parent.cell.as_mut().ok_or(ParseError::Malformed)?;
        if cell
            .geometry
            .replace(parse_geometry(raw_geometry)?)
            .is_some()
        {
            return Err(ParseError::InvalidTopology);
        }
        return Ok(());
    }
    let Some(cell) = frame.cell.take() else {
        return Ok(());
    };
    if cell.id.is_empty() {
        return Err(ParseError::MissingCellId);
    }
    let id = cell.id.clone();
    if !document.cell_ids.insert(id.clone()) {
        return Err(ParseError::DuplicateCellId);
    }
    if cell.id == "0" {
        if cell.parent.is_some() || cell.vertex || cell.edge {
            return Err(ParseError::Malformed);
        }
        return Ok(());
    }
    if cell.id == "1" {
        if cell.parent.as_deref() != Some("0") || cell.vertex || cell.edge {
            return Err(ParseError::Malformed);
        }
        return Ok(());
    }
    if cell.parent.as_deref() != Some("1") || cell.vertex == cell.edge {
        return Err(ParseError::Malformed);
    }
    if cell.vertex {
        document.vertex_ids.insert(id);
        document.vertices.push(cell);
    } else if cell.edge {
        document.edge_cells.push(cell);
    }
    Ok(())
}

fn set_once(slot: &mut Option<String>, value: String) -> Result<(), ParseError> {
    if slot.replace(value).is_some() {
        return Err(ParseError::DuplicateAttribute);
    }
    Ok(())
}

fn store_attribute(cell: &mut Cell, name: &str, value: String) -> Result<(), ParseError> {
    if let Some(suffix) = name.strip_prefix("candidate") {
        let index = suffix
            .parse::<usize>()
            .map_err(|_| ParseError::InvalidTopology)?;
        if index >= MAX_EDGE_CANDIDATES
            || index != cell.candidates.len()
            || name != format!("candidate{index}")
        {
            return Err(ParseError::InvalidTopology);
        }
        cell.candidates
            .try_reserve(1)
            .map_err(|_| ParseError::Allocation)?;
        cell.candidates.push(value);
        return Ok(());
    }
    if let Some(suffix) = name.strip_prefix("evidenceKey") {
        let index = suffix
            .parse::<usize>()
            .map_err(|_| ParseError::InvalidTopology)?;
        if index >= MAX_EDGE_EVIDENCE_KEYS
            || index != cell.evidence_keys.len()
            || name != format!("evidenceKey{index}")
        {
            return Err(ParseError::InvalidTopology);
        }
        cell.evidence_keys
            .try_reserve(1)
            .map_err(|_| ParseError::Allocation)?;
        cell.evidence_keys.push(value);
        return Ok(());
    }
    match name {
        "value" => set_once(&mut cell.value, value),
        "source" => set_once(&mut cell.source, value),
        "target" => set_once(&mut cell.target, value),
        "parent" => set_once(&mut cell.parent, value),
        "targetAccount" => set_once(&mut cell.target_account, value),
        "targetRegion" => set_once(&mut cell.target_region, value),
        "targetKind" => set_once(&mut cell.target_kind, value),
        "targetValue" => set_once(&mut cell.target_value, value),
        "account" => set_once(&mut cell.account, value),
        "region" => set_once(&mut cell.region, value),
        "kind" => set_once(&mut cell.kind, value),
        "resolution" => set_once(&mut cell.resolution, value),
        "provenance" => set_once(&mut cell.provenance, value),
        "vertex" if !cell.vertex && value == "1" => {
            cell.vertex = true;
            Ok(())
        }
        "edge" if !cell.edge && value == "1" => {
            cell.edge = true;
            Ok(())
        }
        _ => Ok(()),
    }
}

fn begin_element(
    stack: &mut Vec<Frame>,
    prefix: &str,
    name: &str,
    token_count: usize,
) -> Result<(), ParseError> {
    if stack.len() >= MAX_XML_DEPTH {
        return Err(ParseError::DepthLimit);
    }
    let mut frame = Frame::default();
    frame
        .prefix
        .try_reserve(prefix.len().min(MAX_XML_BYTES))
        .map_err(|_| ParseError::Allocation)?;
    frame.prefix.push_str(prefix);
    frame
        .name
        .try_reserve(name.len().min(MAX_XML_BYTES))
        .map_err(|_| ParseError::Allocation)?;
    frame.name.push_str(name);
    if name == "mxGeometry" {
        frame.geometry = Some(RawGeometry::default());
    }
    if name == "mxCell" {
        frame.cell = Some(Cell {
            id: String::new(),
            value: None,
            vertex: false,
            edge: false,
            source: None,
            target: None,
            parent: None,
            target_account: None,
            target_region: None,
            target_kind: None,
            target_value: None,
            account: None,
            region: None,
            kind: None,
            resolution: None,
            provenance: None,
            evidence_keys: Vec::new(),
            candidates: Vec::new(),
            geometry: None,
        });
    }
    stack.try_reserve(1).map_err(|_| ParseError::Allocation)?;
    stack.push(frame);
    if token_count > MAX_XML_TOKENS {
        return Err(ParseError::TokenLimit);
    }
    Ok(())
}

fn attribute(
    stack: &mut [Frame],
    document: &mut Document,
    prefix: &str,
    name: &str,
    raw_value: &str,
    count: &mut usize,
) -> Result<(), ParseError> {
    *count = count.checked_add(1).ok_or(ParseError::TokenLimit)?;
    if *count > MAX_XML_ATTRIBUTES {
        return Err(ParseError::AttributeLimit);
    }
    let Some(frame) = stack.last_mut() else {
        return Err(ParseError::Malformed);
    };
    if frame.name == "mxGraphModel" && prefix.is_empty() {
        let attribute_name = bounded_copy(name)?;
        if !document.root_attributes.insert(attribute_name) {
            return Err(ParseError::DuplicateAttribute);
        }
        return Ok(());
    }
    let qualified_size = prefix
        .len()
        .checked_add(name.len())
        .and_then(|size| size.checked_add(1))
        .ok_or(ParseError::TooLarge)?;
    if qualified_size > MAX_XML_BYTES {
        return Err(ParseError::TooLarge);
    }
    let mut qualified_name = String::new();
    qualified_name
        .try_reserve_exact(qualified_size)
        .map_err(|_| ParseError::Allocation)?;
    qualified_name.push_str(prefix);
    qualified_name.push(':');
    qualified_name.push_str(name);
    if !frame.seen_attributes.insert(qualified_name) {
        return Err(ParseError::DuplicateAttribute);
    }
    if name == "id" && frame.name == "mxCell" {
        let cell = frame.cell.as_mut().ok_or(ParseError::Malformed)?;
        cell.id = decode_references(raw_value)?;
        return Ok(());
    }
    if prefix.is_empty() {
        if let Some(cell) = frame.cell.as_mut() {
            return store_attribute(cell, name, decode_references(raw_value)?);
        }
        if let Some(geometry) = frame.geometry.as_mut() {
            let slot = match name {
                "x" => &mut geometry.x,
                "y" => &mut geometry.y,
                "width" => &mut geometry.width,
                "height" => &mut geometry.height,
                "relative" => &mut geometry.relative,
                "as" => &mut geometry.as_geometry,
                _ => return Ok(()),
            };
            return set_once(slot, decode_references(raw_value)?);
        }
    }
    Ok(())
}

fn finish_document(stack: Vec<Frame>, document: Document) -> Result<Document, ParseError> {
    if !stack.is_empty() {
        return Err(ParseError::Malformed);
    }
    if !document.model_root || !document.root_closed || !document.wrapped {
        return Err(ParseError::MissingRoot);
    }
    let cells = document
        .vertices
        .len()
        .checked_add(document.edge_cells.len())
        .and_then(|count| count.checked_add(2))
        .ok_or(ParseError::InvalidTopology)?;
    if !document.cell_ids.contains("0")
        || !document.cell_ids.contains("1")
        || document.cell_ids.len() != cells
    {
        return Err(ParseError::InvalidTopology);
    }
    let mut vertex_positions = BTreeSet::new();
    for (index, vertex) in document.vertices.iter().enumerate() {
        let identity_fields = [
            vertex
                .account
                .as_deref()
                .ok_or(ParseError::InvalidTopology)?,
            vertex
                .region
                .as_deref()
                .ok_or(ParseError::InvalidTopology)?,
            vertex.kind.as_deref().ok_or(ParseError::InvalidTopology)?,
            vertex.value.as_deref().ok_or(ParseError::InvalidTopology)?,
        ];
        if vertex.id != identity_components_id("n", identity_fields) {
            return Err(ParseError::InvalidTopology);
        }
        let geometry = vertex
            .geometry
            .as_ref()
            .ok_or(ParseError::InvalidTopology)?;
        let x = geometry
            .x
            .as_deref()
            .and_then(|value| value.parse::<usize>().ok());
        let y = geometry
            .y
            .as_deref()
            .and_then(|value| value.parse::<usize>().ok());
        let expected_x = index
            .checked_rem(64)
            .and_then(|column| column.checked_mul(COLUMN_PITCH));
        let expected_y = index
            .checked_div(64)
            .and_then(|row| row.checked_mul(ROW_PITCH));
        let expected_right = expected_x.and_then(|left| left.checked_add(NODE_WIDTH));
        let next_expected_left = index
            .checked_add(1)
            .filter(|next| next % 64 != 0)
            .and_then(|next| (next % 64).checked_mul(COLUMN_PITCH));
        let expected_bottom = expected_y.and_then(|top| top.checked_add(NODE_HEIGHT));
        let next_row_top = index
            .checked_add(1)
            .filter(|next| next % 64 == 0)
            .and_then(|next| (next / 64).checked_mul(ROW_PITCH));
        let row_wraps_after = index.checked_add(1).is_some_and(|next| next % 64 == 0);
        if vertex.account.is_none()
            || vertex.region.is_none()
            || vertex.kind.is_none()
            || vertex.value.is_none()
            || x.is_none()
            || y.is_none()
            || x != expected_x
            || y != expected_y
            || geometry
                .width
                .as_deref()
                .and_then(|value| value.parse::<usize>().ok())
                != Some(NODE_WIDTH)
            || geometry
                .height
                .as_deref()
                .and_then(|value| value.parse::<usize>().ok())
                != Some(NODE_HEIGHT)
            || geometry.relative.is_some()
            || geometry.as_geometry.as_deref() != Some("geometry")
            || !vertex_positions.insert((x, y))
            || expected_right
                .is_none_or(|right| next_expected_left.is_some_and(|next_left| right > next_left))
            || (row_wraps_after
                && expected_bottom
                    .is_none_or(|bottom| next_row_top.is_none_or(|next_top| bottom > next_top)))
        {
            return Err(ParseError::InvalidTopology);
        }
    }
    for edge in &document.edge_cells {
        let geometry = edge.geometry.as_ref().ok_or(ParseError::InvalidTopology)?;
        if edge.evidence_keys.windows(2).any(|pair| pair[0] > pair[1]) {
            return Err(ParseError::InvalidTopology);
        }
        if edge.evidence_keys.iter().any(|key| {
            key.is_empty()
                || key.len() > 128
                || !key.bytes().all(|byte| (0x21..=0x7e).contains(&byte))
        }) {
            return Err(ParseError::InvalidTopology);
        }
        let resolution_valid = matches!(
            edge.resolution.as_deref(),
            Some(
                "verified-resolved"
                    | "unverified-resolved"
                    | "verified-ambiguous"
                    | "unverified-ambiguous"
                    | "unresolved"
            )
        );
        let target_identity_count = [
            edge.target_account.is_some(),
            edge.target_region.is_some(),
            edge.target_kind.is_some(),
            edge.target_value.is_some(),
        ]
        .into_iter()
        .filter(|present| *present)
        .count();
        let target_evidence_valid = if edge.target.is_some() {
            target_identity_count == 0
        } else {
            target_identity_count == 4
        };
        if edge.value.is_none()
            || !resolution_valid
            || (edge.resolution.as_deref() == Some("verified-resolved") && edge.target.is_none())
            || (edge.resolution.as_deref() == Some("unverified-resolved") && edge.target.is_some())
            || (edge.resolution.as_deref() == Some("verified-ambiguous") && edge.target.is_some())
            || (edge.resolution.as_deref() == Some("unverified-ambiguous") && edge.target.is_some())
            || (edge.resolution.as_deref() == Some("unresolved") && edge.target.is_some())
            || edge
                .provenance
                .as_deref()
                .is_none_or(|value| !matches!(value, "model" | "reviewed-rule" | "inferred-exact"))
            || !target_evidence_valid
            || edge.evidence_keys.is_empty()
            || edge.evidence_keys.len() > MAX_EDGE_EVIDENCE_KEYS
            || (matches!(
                edge.resolution.as_deref(),
                Some("verified-ambiguous" | "unverified-ambiguous")
            ) && !(2..=MAX_EDGE_CANDIDATES).contains(&edge.candidates.len()))
            || (!matches!(
                edge.resolution.as_deref(),
                Some("verified-ambiguous" | "unverified-ambiguous")
            ) && !edge.candidates.is_empty())
            || !candidates_are_canonical(&edge.candidates)?
            || geometry.relative.as_deref() != Some("1")
            || geometry.as_geometry.as_deref() != Some("geometry")
            || geometry.x.is_some()
            || geometry.y.is_some()
            || geometry.width.is_some()
            || geometry.height.is_some()
        {
            return Err(ParseError::InvalidTopology);
        }
        let source_exists = edge
            .source
            .as_ref()
            .is_some_and(|source| document.vertex_ids.contains(source));
        let target_exists = edge
            .target
            .as_ref()
            .is_some_and(|target| document.vertex_ids.contains(target));
        let unresolved_target = edge.target.is_none()
            && matches!(
                edge.resolution.as_deref(),
                Some(
                    "verified-ambiguous"
                        | "unresolved"
                        | "unverified-resolved"
                        | "unverified-ambiguous"
                )
            )
            && edge.target_account.is_some()
            && edge.target_region.is_some()
            && edge.target_kind.is_some()
            && edge.target_value.is_some();
        if !source_exists
            || !(target_exists || unresolved_target)
            || (edge.target.is_some()
                && (edge.target_account.is_some()
                    || edge.target_region.is_some()
                    || edge.target_kind.is_some()
                    || edge.target_value.is_some()))
        {
            return Err(ParseError::InvalidTopology);
        }
    }
    Ok(document)
}

pub(crate) fn parse(xml: &str) -> Result<Document, ParseError> {
    if xml.len() > MAX_XML_BYTES {
        return Err(ParseError::TooLarge);
    }
    let mut stack: Vec<Frame> = Vec::new();
    let mut document = Document {
        model_root: false,
        root_closed: false,
        wrapped: false,
        root_attributes: BTreeSet::new(),
        cell_ids: BTreeSet::new(),
        vertex_ids: BTreeSet::new(),
        vertices: Vec::new(),
        edge_cells: Vec::new(),
    };
    let mut tokens = 0usize;
    let mut attributes = 0usize;
    for token in Tokenizer::from(xml) {
        tokens = tokens.checked_add(1).ok_or(ParseError::TokenLimit)?;
        if tokens > MAX_XML_TOKENS {
            return Err(ParseError::TokenLimit);
        }
        match token.map_err(|_| ParseError::Malformed)? {
            Token::Declaration { .. } => {}
            Token::ProcessingInstruction { .. } | Token::Comment { .. } => {}
            Token::DtdStart { .. }
            | Token::EmptyDtd { .. }
            | Token::EntityDeclaration { .. }
            | Token::DtdEnd { .. } => return Err(ParseError::UnsupportedMarkup),
            Token::ElementStart { prefix, local, .. } => {
                if stack.is_empty() {
                    if document.model_root || local.as_str() != "mxGraphModel" || !prefix.is_empty()
                    {
                        return Err(ParseError::Malformed);
                    }
                    document.model_root = true;
                } else if stack.len() == 1
                    && (stack
                        .last()
                        .is_none_or(|frame| frame.name != "mxGraphModel")
                        || local.as_str() != "root")
                {
                    return Err(ParseError::Malformed);
                } else if stack.len() == 2
                    && (stack.last().is_none_or(|frame| frame.name != "root")
                        || local.as_str() != "mxCell")
                {
                    return Err(ParseError::Malformed);
                } else if stack.len() == 3
                    && (stack.last().is_none_or(|frame| frame.name != "mxCell")
                        || local.as_str() != "mxGeometry")
                {
                    return Err(ParseError::Malformed);
                } else if stack.len() >= 4 {
                    return Err(ParseError::Malformed);
                }
                begin_element(&mut stack, prefix.as_str(), local.as_str(), tokens)?;
                attributes = 0;
            }
            Token::Attribute {
                prefix,
                local,
                value,
                ..
            } => attribute(
                &mut stack,
                &mut document,
                prefix.as_str(),
                local.as_str(),
                value.as_str(),
                &mut attributes,
            )?,
            Token::ElementEnd { end, .. } => match end {
                ElementEnd::Open => {}
                ElementEnd::Empty => close_frame(&mut stack, &mut document, None)?,
                ElementEnd::Close(prefix, local) => {
                    close_frame(
                        &mut stack,
                        &mut document,
                        Some((prefix.as_str(), local.as_str())),
                    )?;
                }
            },
            Token::Text { text } => {
                if let Some(frame) = stack.last_mut() {
                    append_text(&mut frame.text, text.as_str())?;
                }
            }
            Token::Cdata { .. } => return Err(ParseError::UnsupportedMarkup),
        }
    }
    finish_document(stack, document)
}

pub(crate) fn identity_id(prefix: &str, key: &ResourceKey) -> String {
    identity_components_id(
        prefix,
        [
            key.account.as_str(),
            key.region.as_str(),
            key.kind.as_str(),
            key.id.as_str(),
        ],
    )
}

fn identity_components_id(prefix: &str, fields: [&str; 4]) -> String {
    let mut result = String::new();
    result.push_str(prefix);
    for field in fields {
        result.push_str(&format!("{:016x}:", field.len()));
        for byte in field.bytes() {
            result.push_str(&format!("{byte:02x}"));
        }
    }
    result
}
