use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ScopeOutcome,
    ServiceId,
};
use inventory_core::record::ContentHash;
use serde_json::{Map, Value, json};
use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::HashSet;
use std::io::{self, Write};

use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceProvenance,
    FactError, Finding, MAX_CONFIDENCE_PERMILLE, MAX_EVIDENCE_SOURCE_BYTES, MAX_PROVENANCE_SOURCES,
    MAX_RULE_ID_BYTES, MAX_RULE_VERSION_BYTES, MAX_SCOPE_ID_BYTES, MAX_SUBJECT_KEY_BYTES,
    NextAction, ReasonCode, ResourceScope, STABLE_ID_BYTES, SnapshotEnvelope, stable_digest,
};
use crate::evidence::view::{
    AssessmentView, MAX_FINDINGS, MAX_RESOURCE_COVERAGE, MAX_SCOPE_EXPLANATION_BYTES,
    MAX_SCOPE_OUTCOMES, MAX_SECTION_HISTORY, MAX_SECTION_ID_BYTES, MAX_SECTIONS,
    MAX_SOURCE_LINK_BYTES, MAX_SOURCE_LINKS, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, ScopeExplanation, ScopeOutcomeEvidence, SectionStatus, SectionView,
    SourceLink, finding_context_matches_resource_account,
};

mod decision;
#[cfg(any(test, kani, inventory_verus))]
mod proofs;

pub const SUPPORTED_SCHEMA_VERSION: u64 = decision::SUPPORTED_VERSION;
pub const MAX_ASSESSMENT_JSON_BYTES: usize = inventory_core::record::MAX_RECORD_BYTES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FindingRank(u32);

impl FindingRank {
    fn new(value: u32) -> Result<Self, JsonError> {
        if value == 0 {
            Err(JsonError::InvalidField("rank"))
        } else {
            Ok(Self(value))
        }
    }

    fn value(self) -> u32 {
        self.0
    }
}

fn canonical_finding_rank(index: usize) -> Result<FindingRank, JsonError> {
    let rank = index
        .checked_add(1)
        .and_then(|rank| u32::try_from(rank).ok())
        .ok_or(JsonError::InvalidField("rank"))?;
    FindingRank::new(rank)
}

fn canonical_stable_id(
    rule_id: &[u8],
    rule_version: &[u8],
    subject_key: &[u8],
    evidence_source: &[u8],
) -> Result<[u8; STABLE_ID_BYTES], JsonError> {
    stable_digest(rule_id, rule_version, subject_key, evidence_source)
        .map_err(|_| JsonError::InvalidField("stable_id"))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CoverageState {
    Empty,
    Reported,
    Unknown(String),
}

impl CoverageState {
    fn as_str(&self) -> &str {
        match self {
            Self::Empty => "empty",
            Self::Reported => "reported",
            Self::Unknown(value) => value,
        }
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum JsonError {
    #[error("invalid assessment JSON root")]
    InvalidRoot,
    #[error("assessment JSON schema version is missing or invalid")]
    InvalidSchemaVersion,
    #[error("unsupported assessment JSON schema version {version}")]
    UnsupportedSchemaVersion { version: u64 },
    #[error("assessment JSON field {0} is missing or invalid")]
    InvalidField(&'static str),
    #[error("assessment JSON encoding or decoding failed: {0}")]
    Serde(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct AssessmentJson {
    coverage_state: CoverageState,
    is_green: bool,
    sections: Vec<Value>,
    historical_sections: Vec<Value>,
    extensions: Map<String, Value>,
}

impl AssessmentJson {
    pub fn schema_version(&self) -> u64 {
        SUPPORTED_SCHEMA_VERSION
    }

    pub fn coverage_state(&self) -> &CoverageState {
        &self.coverage_state
    }

    pub fn is_green(&self) -> bool {
        self.is_green
    }

    pub fn sections(&self) -> &[Value] {
        &self.sections
    }

    pub fn historical_sections(&self) -> &[Value] {
        &self.historical_sections
    }

    pub fn extensions(&self) -> &Map<String, Value> {
        &self.extensions
    }

    pub fn into_json_string(self) -> Result<String, JsonError> {
        let mut root = self.extensions;
        root.insert("schema_version".to_owned(), json!(SUPPORTED_SCHEMA_VERSION));
        root.insert(
            "coverage_state".to_owned(),
            json!(self.coverage_state.as_str()),
        );
        root.insert("is_green".to_owned(), Value::Bool(self.is_green));
        root.insert("sections".to_owned(), Value::Array(self.sections));
        root.insert(
            "historical_sections".to_owned(),
            Value::Array(self.historical_sections),
        );
        let encoded = serde_json::to_string(&Value::Object(root))
            .map_err(|error| JsonError::Serde(error.to_string()))?;
        if encoded.len() > MAX_ASSESSMENT_JSON_BYTES {
            return Err(JsonError::InvalidField("json_bytes"));
        }
        Ok(encoded)
    }
}

pub fn encode(view: &AssessmentView<'_>) -> Result<String, JsonError> {
    preflight_json_size(view)?;
    let sections = view.sections().iter().map(section_json).collect();
    let historical_sections = view
        .historical_sections()
        .iter()
        .map(section_json)
        .collect();
    let coverage_state = coverage_state(view.sections().len());
    let mut extensions = Map::new();
    if view.has_rejected_sections() {
        extensions.insert("has_rejected_sections".to_owned(), Value::Bool(true));
    }
    AssessmentJson {
        coverage_state,
        is_green: view.is_green(),
        sections,
        historical_sections,
        extensions,
    }
    .into_json_string()
}

fn coverage_state(section_count: usize) -> CoverageState {
    match decision::coverage_state_code(section_count) {
        decision::COVERAGE_EMPTY => CoverageState::Empty,
        _ => CoverageState::Reported,
    }
}

fn checked_schema_version(version: u64) -> Result<(), JsonError> {
    if decision::schema_version_supported(version) {
        Ok(())
    } else {
        Err(JsonError::UnsupportedSchemaVersion { version })
    }
}

fn preflight_json_size(view: &AssessmentView<'_>) -> Result<(), JsonError> {
    let mut extensions = Map::new();
    if view.has_rejected_sections() {
        extensions.insert("has_rejected_sections".to_owned(), Value::Bool(true));
    }
    let base_size = AssessmentJson {
        coverage_state: coverage_state(view.sections().len()),
        is_green: view.is_green(),
        sections: Vec::new(),
        historical_sections: Vec::new(),
        extensions,
    }
    .into_json_string()?
    .len();
    let base_content_size = base_size
        .checked_sub(4)
        .ok_or(JsonError::InvalidField("json_bytes"))?;
    let remaining = MAX_ASSESSMENT_JSON_BYTES
        .checked_sub(base_content_size)
        .ok_or(JsonError::InvalidField("json_bytes"))?;
    let sections_size = section_array_payload_size(view.sections(), remaining)?;
    let remaining = remaining
        .checked_sub(sections_size)
        .ok_or(JsonError::InvalidField("json_bytes"))?;
    section_array_payload_size(view.historical_sections(), remaining)?;
    Ok(())
}

fn section_array_payload_size(
    sections: &[SectionView<'_>],
    limit: usize,
) -> Result<usize, JsonError> {
    if limit < 2 {
        return Err(JsonError::InvalidField("json_bytes"));
    }
    let mut writer = JsonSizeWriter {
        bytes: 0,
        limit,
        exceeded: false,
    };
    write_json_bytes(&mut writer, b"[")?;
    for (index, section) in sections.iter().enumerate() {
        if index > 0 {
            write_json_bytes(&mut writer, b",")?;
        }
        write_section_size(&mut writer, section)?;
    }
    write_json_bytes(&mut writer, b"]")?;
    if writer.exceeded {
        Err(JsonError::InvalidField("json_bytes"))
    } else {
        Ok(writer.bytes)
    }
}

fn write_section_size(
    writer: &mut JsonSizeWriter,
    section: &SectionView<'_>,
) -> Result<(), JsonError> {
    write_json_bytes(writer, b"{\"coverage\":")?;
    write_coverage_size(writer, section)?;
    write_json_field(
        writer,
        "coverage_complete",
        &Value::Bool(section.coverage_complete()),
        true,
    )?;
    write_json_bytes(writer, b",\"findings\":")?;
    write_json_array(writer, section.findings(), |finding| {
        finding_json(finding.finding(), finding.resource(), finding.rank())
    })?;
    write_json_field(writer, "id", &json!(section.id()), true)?;
    write_json_field(writer, "is_green", &Value::Bool(section.is_green()), true)?;
    write_json_field(
        writer,
        "observed_at_ms",
        &json!(section.observed_at_ms()),
        true,
    )?;
    write_array_field(
        writer,
        "source_links",
        section.source_links(),
        source_link_json,
        true,
    )?;
    write_json_field(
        writer,
        "status",
        &json!(section_status(section.status())),
        true,
    )?;
    write_json_bytes(writer, b"}")
}

fn write_coverage_size(
    writer: &mut JsonSizeWriter,
    section: &SectionView<'_>,
) -> Result<(), JsonError> {
    write_json_bytes(writer, b"{")?;
    write_json_field(
        writer,
        "complete_scopes",
        &json!(section.complete_scopes()),
        false,
    )?;
    write_json_field(
        writer,
        "default_resources",
        &resource_denominator(section.default_resources()),
        true,
    )?;
    write_json_field(
        writer,
        "eligible_resources",
        &resource_denominator(section.eligible_resources()),
        true,
    )?;
    write_json_field(
        writer,
        "expected_scopes",
        &scope_denominator(section.expected_scopes()),
        true,
    )?;
    write_array_field(
        writer,
        "explanations",
        section.scope_explanations(),
        scope_explanation_json,
        true,
    )?;
    write_json_field(
        writer,
        "partial_scopes",
        &json!(section.partial_scopes()),
        true,
    )?;
    write_array_field(
        writer,
        "resources",
        section.resource_coverage(),
        resource_coverage_json,
        true,
    )?;
    write_array_field(
        writer,
        "scopes",
        section.scope_outcomes(),
        scope_outcome_json,
        true,
    )?;
    write_json_field(
        writer,
        "unknown_resources",
        &json!(section.unknown_resources()),
        true,
    )?;
    write_json_field(
        writer,
        "unknown_scopes",
        &json!(section.unknown_scopes()),
        true,
    )?;
    write_json_field(
        writer,
        "unavailable_scopes",
        &json!(section.unavailable_scopes()),
        true,
    )?;
    write_json_bytes(writer, b"}")
}

fn write_json_field(
    writer: &mut JsonSizeWriter,
    key: &str,
    value: &Value,
    comma: bool,
) -> Result<(), JsonError> {
    if comma {
        write_json_bytes(writer, b",")?;
    }
    write_json_serialized(writer, key)?;
    write_json_bytes(writer, b":")?;
    write_json_serialized(writer, value)
}

fn write_array_field<T>(
    writer: &mut JsonSizeWriter,
    key: &str,
    items: &[T],
    mut to_value: impl FnMut(&T) -> Value,
    comma: bool,
) -> Result<(), JsonError> {
    if comma {
        write_json_bytes(writer, b",")?;
    }
    write_json_serialized(writer, key)?;
    write_json_bytes(writer, b":")?;
    write_json_bytes(writer, b"[")?;
    for (index, item) in items.iter().enumerate() {
        if index > 0 {
            write_json_bytes(writer, b",")?;
        }
        write_json_serialized(writer, &to_value(item))?;
    }
    write_json_bytes(writer, b"]")
}

fn write_json_array<T>(
    writer: &mut JsonSizeWriter,
    items: &[T],
    mut to_value: impl FnMut(&T) -> Value,
) -> Result<(), JsonError> {
    write_json_bytes(writer, b"[")?;
    for (index, item) in items.iter().enumerate() {
        if index > 0 {
            write_json_bytes(writer, b",")?;
        }
        write_json_serialized(writer, &to_value(item))?;
    }
    write_json_bytes(writer, b"]")
}

fn write_json_serialized<T: serde::Serialize + ?Sized>(
    writer: &mut JsonSizeWriter,
    value: &T,
) -> Result<(), JsonError> {
    if writer.exceeded {
        return Err(JsonError::InvalidField("json_bytes"));
    }
    serde_json::to_writer(&mut *writer, value).map_err(|error| {
        if writer.exceeded {
            JsonError::InvalidField("json_bytes")
        } else {
            JsonError::Serde(error.to_string())
        }
    })?;
    if writer.exceeded {
        Err(JsonError::InvalidField("json_bytes"))
    } else {
        Ok(())
    }
}

fn write_json_bytes(writer: &mut JsonSizeWriter, bytes: &[u8]) -> Result<(), JsonError> {
    writer
        .write_all(bytes)
        .map_err(|_| JsonError::InvalidField("json_bytes"))?;
    if writer.exceeded {
        Err(JsonError::InvalidField("json_bytes"))
    } else {
        Ok(())
    }
}

struct JsonSizeWriter {
    bytes: usize,
    limit: usize,
    exceeded: bool,
}

impl Write for JsonSizeWriter {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        let remaining = self.limit.saturating_sub(self.bytes);
        if buffer.len() > remaining {
            self.exceeded = true;
            self.bytes = self.limit;
            return Err(io::Error::other("JSON size limit exceeded"));
        }
        self.bytes = self.bytes.saturating_add(buffer.len());
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub fn decode(input: &str) -> Result<AssessmentJson, JsonError> {
    if input.len() > MAX_ASSESSMENT_JSON_BYTES {
        return Err(JsonError::InvalidField("json_bytes"));
    }
    let value: Value =
        serde_json::from_str(input).map_err(|error| JsonError::Serde(error.to_string()))?;
    reject_duplicate_json_fields(input)?;
    let Value::Object(mut root) = value else {
        return Err(JsonError::InvalidRoot);
    };
    let version = root
        .get("schema_version")
        .and_then(Value::as_u64)
        .ok_or(JsonError::InvalidSchemaVersion)?;
    checked_schema_version(version)?;
    root.remove("schema_version");
    let coverage_state = match root.remove("coverage_state") {
        Some(Value::String(value)) => match value.as_str() {
            "empty" => CoverageState::Empty,
            "reported" => CoverageState::Reported,
            _ => CoverageState::Unknown(value),
        },
        _ => return Err(JsonError::InvalidField("coverage_state")),
    };
    let rejected = match root.get("has_rejected_sections") {
        None => false,
        Some(Value::Bool(value)) => *value,
        Some(_) => return Err(JsonError::InvalidField("has_rejected_sections")),
    };
    let is_green = root
        .remove("is_green")
        .and_then(|value| value.as_bool())
        .ok_or(JsonError::InvalidField("is_green"))?;
    let sections = match root.remove("sections") {
        Some(Value::Array(sections)) => sections,
        _ => return Err(JsonError::InvalidField("sections")),
    };
    let historical_sections = match root.remove("historical_sections") {
        Some(Value::Array(sections)) => sections,
        _ => return Err(JsonError::InvalidField("historical_sections")),
    };
    if sections.len() > MAX_SECTIONS || historical_sections.len() > MAX_SECTION_HISTORY {
        return Err(JsonError::InvalidField("sections"));
    }
    if let CoverageState::Unknown(value) = &coverage_state {
        root.insert("coverage_state".to_owned(), Value::String(value.clone()));
    }
    sections.iter().try_for_each(validate_section)?;
    validate_unique_active_section_ids(&sections)?;
    historical_sections.iter().try_for_each(validate_section)?;
    let empty = decision::coverage_state_code(sections.len()) == decision::COVERAGE_EMPTY;
    if (coverage_state == CoverageState::Empty && !empty)
        || (coverage_state == CoverageState::Reported && empty)
    {
        return Err(JsonError::InvalidField("coverage_state"));
    }
    if is_green && matches!(&coverage_state, CoverageState::Unknown(_)) {
        return Err(JsonError::InvalidField("coverage_state"));
    }
    if is_green
        != (!rejected && !empty && sections.iter().all(|section| section["is_green"] == true))
    {
        return Err(JsonError::InvalidField("is_green"));
    }
    Ok(AssessmentJson {
        coverage_state,
        is_green,
        sections,
        historical_sections,
        extensions: root,
    })
}

fn reject_duplicate_json_fields(input: &str) -> Result<(), JsonError> {
    let mut cursor = 0;
    scan_json_value(input, &mut cursor)?;
    skip_json_whitespace(input, &mut cursor);
    if cursor == input.len() {
        Ok(())
    } else {
        Err(JsonError::Serde("invalid JSON structure".to_owned()))
    }
}

fn scan_json_value(input: &str, cursor: &mut usize) -> Result<(), JsonError> {
    skip_json_whitespace(input, cursor);
    match input.as_bytes().get(*cursor).copied() {
        Some(b'{') => scan_json_object(input, cursor),
        Some(b'[') => scan_json_array(input, cursor),
        Some(b'"') => scan_json_string(input, cursor),
        Some(_) => scan_json_primitive(input, cursor),
        None => Err(JsonError::Serde("invalid JSON structure".to_owned())),
    }
}

fn scan_json_object(input: &str, cursor: &mut usize) -> Result<(), JsonError> {
    consume_json_byte(input, cursor, b'{')?;
    skip_json_whitespace(input, cursor);
    if next_json_byte(input, cursor) == Some(b'}') {
        advance_json_cursor(cursor, 1).ok_or_else(invalid_json_structure)?;
        return Ok(());
    }
    let mut keys = HashSet::new();
    loop {
        skip_json_whitespace(input, cursor);
        let start = *cursor;
        scan_json_string(input, cursor)?;
        let raw_key_bytes = input
            .as_bytes()
            .get(start..*cursor)
            .ok_or_else(invalid_json_structure)?;
        let raw_key = std::str::from_utf8(raw_key_bytes)
            .map_err(|error| JsonError::Serde(error.to_string()))?;
        let key = if raw_key_bytes.contains(&b'\\') {
            Cow::Owned(
                serde_json::from_str(raw_key)
                    .map_err(|error| JsonError::Serde(error.to_string()))?,
            )
        } else {
            let key_bytes = raw_key_bytes
                .split_first()
                .and_then(|(_, rest)| rest.split_last().map(|(_, inner)| inner))
                .ok_or_else(invalid_json_structure)?;
            Cow::Borrowed(
                std::str::from_utf8(key_bytes)
                    .map_err(|error| JsonError::Serde(error.to_string()))?,
            )
        };
        if keys.contains(&key) {
            return Err(JsonError::Serde("duplicate JSON object field".to_owned()));
        }
        keys.insert(key);
        skip_json_whitespace(input, cursor);
        consume_json_byte(input, cursor, b':')?;
        scan_json_value(input, cursor)?;
        skip_json_whitespace(input, cursor);
        match next_json_byte(input, cursor) {
            Some(b',') => {
                advance_json_cursor(cursor, 1).ok_or_else(invalid_json_structure)?;
            }
            Some(b'}') => {
                advance_json_cursor(cursor, 1).ok_or_else(invalid_json_structure)?;
                return Ok(());
            }
            _ => return Err(invalid_json_structure()),
        }
    }
}

fn scan_json_array(input: &str, cursor: &mut usize) -> Result<(), JsonError> {
    consume_json_byte(input, cursor, b'[')?;
    skip_json_whitespace(input, cursor);
    if next_json_byte(input, cursor) == Some(b']') {
        advance_json_cursor(cursor, 1).ok_or_else(invalid_json_structure)?;
        return Ok(());
    }
    loop {
        scan_json_value(input, cursor)?;
        skip_json_whitespace(input, cursor);
        match next_json_byte(input, cursor) {
            Some(b',') => {
                advance_json_cursor(cursor, 1).ok_or_else(invalid_json_structure)?;
            }
            Some(b']') => {
                advance_json_cursor(cursor, 1).ok_or_else(invalid_json_structure)?;
                return Ok(());
            }
            _ => return Err(invalid_json_structure()),
        }
    }
}

fn scan_json_string(input: &str, cursor: &mut usize) -> Result<(), JsonError> {
    consume_json_byte(input, cursor, b'"')?;
    while let Some(byte) = next_json_byte(input, cursor) {
        match byte {
            b'"' => {
                advance_json_cursor(cursor, 1).ok_or_else(invalid_json_string)?;
                return Ok(());
            }
            b'\\' => {
                if advance_json_cursor(cursor, 2).is_none() {
                    return Err(invalid_json_string());
                }
            }
            _ => {
                if advance_json_cursor(cursor, 1).is_none() {
                    return Err(invalid_json_string());
                }
            }
        }
    }
    Err(invalid_json_string())
}

fn scan_json_primitive(input: &str, cursor: &mut usize) -> Result<(), JsonError> {
    let start = *cursor;
    while let Some(byte) = next_json_byte(input, cursor) {
        if matches!(byte, b',' | b']' | b'}' | b' ' | b'\n' | b'\r' | b'\t') {
            break;
        }
        if advance_json_cursor(cursor, 1).is_none() {
            break;
        }
    }
    if *cursor == start {
        Err(JsonError::Serde("invalid JSON value".to_owned()))
    } else {
        Ok(())
    }
}

fn skip_json_whitespace(input: &str, cursor: &mut usize) {
    while matches!(
        next_json_byte(input, cursor),
        Some(b' ' | b'\n' | b'\r' | b'\t')
    ) {
        if advance_json_cursor(cursor, 1).is_none() {
            break;
        }
    }
}

fn next_json_byte(input: &str, cursor: &usize) -> Option<u8> {
    input.as_bytes().get(*cursor).copied()
}

fn consume_json_byte(input: &str, cursor: &mut usize, expected: u8) -> Result<(), JsonError> {
    if next_json_byte(input, cursor) == Some(expected) {
        advance_json_cursor(cursor, 1).ok_or_else(invalid_json_structure)
    } else {
        Err(invalid_json_structure())
    }
}

fn advance_json_cursor(cursor: &mut usize, amount: usize) -> Option<()> {
    *cursor = (*cursor).checked_add(amount)?;
    Some(())
}

fn invalid_json_structure() -> JsonError {
    JsonError::Serde("invalid JSON structure".to_owned())
}

fn invalid_json_string() -> JsonError {
    JsonError::Serde("invalid JSON string".to_owned())
}

fn validate_section(value: &Value) -> Result<(), JsonError> {
    let section = value
        .as_object()
        .ok_or(JsonError::InvalidField("sections[]"))?;
    let id = section
        .get("id")
        .and_then(Value::as_str)
        .ok_or(JsonError::InvalidField("id"))?;
    if id.is_empty() || id.len() > MAX_SECTION_ID_BYTES {
        return Err(JsonError::InvalidField("id"));
    }
    require_string(section, "status")?;
    require_u64(section, "observed_at_ms")?;
    let status = section
        .get("status")
        .and_then(Value::as_str)
        .ok_or(JsonError::InvalidField("status"))?;
    if status.is_empty() {
        return Err(JsonError::InvalidField("status"));
    }
    require_bool(section, "is_green")?;
    require_bool(section, "coverage_complete")?;
    let findings = require_array_bounded(section, "findings", MAX_FINDINGS)?;
    let source_links = require_array_bounded(section, "source_links", MAX_SOURCE_LINKS)?;
    let coverage = section
        .get("coverage")
        .and_then(Value::as_object)
        .ok_or(JsonError::InvalidField("coverage"))?;
    require_u64(coverage, "unknown_resources")?;
    let resources = require_array_bounded(coverage, "resources", MAX_RESOURCE_COVERAGE)?;
    let scopes = require_array_bounded(coverage, "scopes", MAX_SCOPE_OUTCOMES)?;
    let explanations = require_array_bounded(coverage, "explanations", MAX_SCOPE_OUTCOMES)?;
    require_denominator(coverage, "eligible_resources", "eligible", "observed")?;
    require_denominator(coverage, "default_resources", "eligible", "observed")?;
    require_scope_denominator(coverage, "expected_scopes")?;
    for field in [
        "complete_scopes",
        "partial_scopes",
        "unavailable_scopes",
        "unknown_scopes",
    ] {
        require_u64(coverage, field)?;
    }
    resources.iter().try_for_each(validate_resource_coverage)?;
    scopes.iter().try_for_each(validate_scope_outcome)?;
    explanations
        .iter()
        .try_for_each(validate_scope_explanation)?;
    validate_canonical_finding_order(findings)?;
    for (index, finding) in findings.iter().enumerate() {
        validate_finding(finding, canonical_finding_rank(index)?)?;
    }
    source_links.iter().try_for_each(validate_source_link)?;
    validate_coverage_consistency(
        section,
        coverage,
        resources,
        scopes,
        explanations,
        findings,
        source_links,
    )
}

#[derive(Default)]
struct CoverageCounts {
    eligible: u64,
    observed_eligible: u64,
    defaults: u64,
    observed_defaults: u64,
    unknown_resources: u64,
    complete_scopes: u64,
    partial_scopes: u64,
    unavailable_scopes: u64,
    unknown_scopes: u64,
}

fn validate_unique_active_section_ids(sections: &[Value]) -> Result<(), JsonError> {
    for (index, section) in sections.iter().enumerate() {
        let id = section
            .get("id")
            .and_then(Value::as_str)
            .ok_or(JsonError::InvalidField("id"))?;
        let previous = sections
            .get(..index)
            .ok_or(JsonError::InvalidField("sections"))?;
        if previous
            .iter()
            .any(|candidate| candidate.get("id").and_then(Value::as_str) == Some(id))
        {
            return Err(JsonError::InvalidField("id"));
        }
    }
    Ok(())
}

fn validate_canonical_finding_order(findings: &[Value]) -> Result<(), JsonError> {
    for pair in findings.windows(2) {
        let Some((left, right)) = pair.split_first() else {
            continue;
        };
        let Some(right) = right.first() else {
            continue;
        };
        if compare_json_findings(left, right)? == Ordering::Greater {
            return Err(JsonError::InvalidField("findings"));
        }
    }
    Ok(())
}

fn compare_json_findings(left: &Value, right: &Value) -> Result<Ordering, JsonError> {
    let left_envelope = json_field(left, "envelope")?;
    let right_envelope = json_field(right, "envelope")?;
    let mut order = json_coverage_rank(left_envelope)?.cmp(&json_coverage_rank(right_envelope)?);
    order = compare_then(order, || compare_byte_fields(left, right, "rule_id"))?;
    order = compare_then(order, || compare_byte_fields(left, right, "rule_version"))?;
    order = compare_then(order, || compare_byte_fields(left, right, "subject_key"))?;
    order = compare_then(order, || compare_byte_fields(left, right, "stable_id"))?;
    order = compare_then(order, || {
        compare_byte_fields(left, right, "evidence_source")
    })?;
    order = compare_then(order, || compare_u64_fields(left, right, "period"))?;
    order = compare_then(order, || {
        compare_json_envelopes(left_envelope, right_envelope)
    })?;
    compare_then(order, || compare_json_provenance(left, right))
}

fn compare_json_provenance(left: &Value, right: &Value) -> Result<Ordering, JsonError> {
    let left = json_field(left, "provenance")?
        .as_array()
        .ok_or(JsonError::InvalidField("provenance"))?;
    let right = json_field(right, "provenance")?
        .as_array()
        .ok_or(JsonError::InvalidField("provenance"))?;
    for (left_source, right_source) in left.iter().zip(right) {
        let mut order = compare_byte_fields(left_source, right_source, "source")?;
        order = compare_then(order, || {
            compare_byte_fields(left_source, right_source, "evidence_reference")
        })?;
        order = compare_then(order, || {
            compare_json_envelopes(
                json_field(left_source, "observation")?,
                json_field(right_source, "observation")?,
            )
        })?;
        if order != Ordering::Equal {
            return Ok(order);
        }
    }
    Ok(left.len().cmp(&right.len()))
}

fn compare_json_envelopes(left: &Value, right: &Value) -> Result<Ordering, JsonError> {
    let mut order = compare_ranked_text(
        json_coverage_rank(left)?,
        json_coverage_rank(right)?,
        json_string(left, "coverage")?,
        json_string(right, "coverage")?,
        5,
    );
    order = compare_then(order, || {
        Ok(compare_ranked_text(
            json_reason_rank(left)?,
            json_reason_rank(right)?,
            json_string(left, "reason")?,
            json_string(right, "reason")?,
            7,
        ))
    })?;
    order = compare_then(order, || compare_u64_fields(left, right, "observed_at_ms"))?;
    order = compare_then(order, || {
        compare_u64_fields(left, right, "confidence_permille")
    })?;
    order = compare_then(order, || compare_json_basis(left, right))?;
    order = compare_then(order, || {
        Ok(json_basis_micros(left)?.cmp(&json_basis_micros(right)?))
    })?;
    order = compare_then(order, || {
        compare_json_context(json_field(left, "context")?, json_field(right, "context")?)
    })?;
    compare_then(order, || compare_future_envelope_values(left, right))
}

fn compare_json_basis(left: &Value, right: &Value) -> Result<Ordering, JsonError> {
    let left = json_field(left, "amount_basis")?;
    let right = json_field(right, "amount_basis")?;
    Ok(compare_ranked_text(
        json_basis_rank(left)?,
        json_basis_rank(right)?,
        json_string(left, "state")?,
        json_string(right, "state")?,
        5,
    ))
}

fn compare_json_context(left: &Value, right: &Value) -> Result<Ordering, JsonError> {
    let left_eligibility = json_string(left, "eligibility")?;
    let right_eligibility = json_string(right, "eligibility")?;
    let order = compare_ranked_text(
        eligibility_rank(left_eligibility),
        eligibility_rank(right_eligibility),
        left_eligibility,
        right_eligibility,
        3,
    );
    compare_then(order, || {
        compare_json_scopes(json_field(left, "scope")?, json_field(right, "scope")?)
    })
}

fn compare_json_scopes(left: &Value, right: &Value) -> Result<Ordering, JsonError> {
    let left_state = json_string(left, "state")?;
    let right_state = json_string(right, "state")?;
    let rank = |state| match state {
        "known" => 0,
        "unknown" => 1,
        _ => 2,
    };
    let order = rank(left_state).cmp(&rank(right_state));
    compare_then(order, || match rank(left_state) {
        0 => compare_byte_fields(left, right, "id"),
        1 => Ok(Ordering::Equal),
        _ => Ok(left_state.cmp(right_state)),
    })
}

fn compare_future_envelope_values(left: &Value, right: &Value) -> Result<Ordering, JsonError> {
    let mut order = compare_unknown_text(
        left,
        right,
        "coverage",
        json_coverage_rank(left)?,
        json_coverage_rank(right)?,
        5,
    )?;
    order = compare_then(order, || {
        compare_unknown_text(
            left,
            right,
            "reason",
            json_reason_rank(left)?,
            json_reason_rank(right)?,
            7,
        )
    })?;
    compare_then(order, || {
        let left_basis = json_field(left, "amount_basis")?;
        let right_basis = json_field(right, "amount_basis")?;
        compare_unknown_text(
            left_basis,
            right_basis,
            "state",
            json_basis_rank(left)?,
            json_basis_rank(right)?,
            5,
        )
    })
}

fn compare_unknown_text(
    left: &Value,
    right: &Value,
    field: &'static str,
    left_rank: u8,
    right_rank: u8,
    unknown_rank: u8,
) -> Result<Ordering, JsonError> {
    if left_rank == unknown_rank && right_rank == unknown_rank {
        compare_string_fields(left, right, field)
    } else {
        Ok(Ordering::Equal)
    }
}

fn compare_ranked_text(
    left_rank: u8,
    right_rank: u8,
    left: &str,
    right: &str,
    unknown_rank: u8,
) -> Ordering {
    left_rank.cmp(&right_rank).then_with(|| {
        if left_rank == unknown_rank {
            left.cmp(right)
        } else {
            Ordering::Equal
        }
    })
}

fn eligibility_rank(value: &str) -> u8 {
    match value {
        "eligible" => 0,
        "default_resource" => 1,
        "unknown" => 2,
        _ => 3,
    }
}

fn compare_then(
    current: Ordering,
    next: impl FnOnce() -> Result<Ordering, JsonError>,
) -> Result<Ordering, JsonError> {
    if current == Ordering::Equal {
        next()
    } else {
        Ok(current)
    }
}

fn compare_byte_fields(
    left: &Value,
    right: &Value,
    field: &'static str,
) -> Result<Ordering, JsonError> {
    compare_byte_arrays(json_field(left, field)?, json_field(right, field)?, field)
}

fn compare_byte_arrays(
    left: &Value,
    right: &Value,
    field: &'static str,
) -> Result<Ordering, JsonError> {
    let left = left.as_array().ok_or(JsonError::InvalidField(field))?;
    let right = right.as_array().ok_or(JsonError::InvalidField(field))?;
    for (left, right) in left.iter().zip(right) {
        let order = left
            .as_u64()
            .ok_or(JsonError::InvalidField(field))?
            .cmp(&right.as_u64().ok_or(JsonError::InvalidField(field))?);
        if order != Ordering::Equal {
            return Ok(order);
        }
    }
    Ok(left.len().cmp(&right.len()))
}

fn compare_u64_fields(
    left: &Value,
    right: &Value,
    field: &'static str,
) -> Result<Ordering, JsonError> {
    Ok(json_field(left, field)?
        .as_u64()
        .ok_or(JsonError::InvalidField(field))?
        .cmp(
            &json_field(right, field)?
                .as_u64()
                .ok_or(JsonError::InvalidField(field))?,
        ))
}

fn compare_string_fields(
    left: &Value,
    right: &Value,
    field: &'static str,
) -> Result<Ordering, JsonError> {
    Ok(json_string(left, field)?.cmp(json_string(right, field)?))
}

fn json_field<'a>(value: &'a Value, field: &'static str) -> Result<&'a Value, JsonError> {
    value.get(field).ok_or(JsonError::InvalidField(field))
}

fn json_string<'a>(value: &'a Value, field: &'static str) -> Result<&'a str, JsonError> {
    json_field(value, field)?
        .as_str()
        .ok_or(JsonError::InvalidField(field))
}

fn json_coverage_rank(value: &Value) -> Result<u8, JsonError> {
    Ok(match json_string(value, "coverage")? {
        "fresh" => 0,
        "partial" => 1,
        "stale" => 2,
        "unreadable" => 3,
        "no_coverage" => 4,
        _ => 5,
    })
}

fn json_reason_rank(value: &Value) -> Result<u8, JsonError> {
    Ok(match json_string(value, "reason")? {
        "field_absent" => 0,
        "partial_coverage" => 1,
        "stale_window" => 2,
        "source_unreadable" => 3,
        "rule_version_mismatch" => 4,
        "suppression_expired" => 5,
        "none" => 6,
        _ => 7,
    })
}

fn json_basis_rank(value: &Value) -> Result<u8, JsonError> {
    Ok(match json_string(value, "state")? {
        "absent" => 0,
        "known_zero" => 1,
        "gross" => 2,
        "incremental" => 3,
        "uncertain" => 4,
        _ => 5,
    })
}

fn json_basis_micros(value: &Value) -> Result<u64, JsonError> {
    let basis = json_field(value, "amount_basis")?;
    match json_string(basis, "state")? {
        "gross" | "incremental" | "uncertain" => json_u64(basis, "usd_micros"),
        _ => Ok(0),
    }
}

fn validate_coverage_consistency(
    section: &Map<String, Value>,
    coverage: &Map<String, Value>,
    resources: &[Value],
    scopes: &[Value],
    explanations: &[Value],
    findings: &[Value],
    source_links: &[Value],
) -> Result<(), JsonError> {
    let counts = count_coverage(resources, scopes)?;
    validate_resource_denominators(coverage, &counts)?;
    validate_scope_denominators(coverage, scopes, explanations, &counts)?;
    validate_coverage_rows(resources, scopes, explanations, source_links)?;
    let eligible = resource_denominator_counts(coverage, "eligible_resources")?;
    let defaults = resource_denominator_counts(coverage, "default_resources")?;
    let expected = scope_denominator_count(coverage, "expected_scopes")?;
    let complete = coverage_is_complete(eligible, defaults, expected, &counts);
    if section.get("coverage_complete").and_then(Value::as_bool) != Some(complete) {
        return Err(JsonError::InvalidField("coverage_complete"));
    }
    let is_green = section.get("is_green").and_then(Value::as_bool) == Some(true);
    let status_is_complete = section.get("status").and_then(Value::as_str) == Some("complete");
    if section.get("is_green").and_then(Value::as_bool).is_none()
        || section.get("status").and_then(Value::as_str).is_none()
    {
        return Err(JsonError::InvalidField("coverage"));
    }
    let findings_coverage_complete = findings.iter().all(|finding| {
        finding_coverage_is_complete(finding, resources, source_links, status_is_complete)
    });
    if !findings_coverage_complete {
        return Err(JsonError::InvalidField("findings"));
    }
    if !findings.iter().all(finding_envelope_observations_valid) {
        return Err(JsonError::InvalidField("observed_at_ms"));
    }
    let evidence_complete = counts.unknown_resources == 0
        && scopes.iter().all(scope_is_complete)
        && findings.iter().all(finding_evidence_complete)
        && findings_coverage_complete;
    if is_green != status_is_complete || (is_green && (!complete || !evidence_complete)) {
        return Err(JsonError::InvalidField("is_green"));
    }
    if is_green && resources.is_empty() && scopes.is_empty() && findings.is_empty() {
        return Err(JsonError::InvalidField("is_green"));
    }
    Ok(())
}

fn finding_envelope_observations_valid(finding: &Value) -> bool {
    let Some(envelope) = finding.get("envelope") else {
        return false;
    };
    let Some(observed_at) = envelope.get("observed_at_ms").and_then(Value::as_u64) else {
        return false;
    };
    if i64::try_from(observed_at).is_err() {
        return false;
    }
    let Some(confidence) = envelope.get("confidence_permille").and_then(Value::as_u64) else {
        return false;
    };
    if confidence > u64::from(MAX_CONFIDENCE_PERMILLE)
        || unreadable_envelope_confidence(envelope, confidence)
    {
        return false;
    }
    let Some(provenance) = finding.get("provenance").and_then(Value::as_array) else {
        return false;
    };
    provenance.iter().all(|entry| {
        let Some(observation) = entry.get("observation") else {
            return false;
        };
        let Some(observed) = observation.get("observed_at_ms").and_then(Value::as_u64) else {
            return false;
        };
        let Some(confidence) = observation
            .get("confidence_permille")
            .and_then(Value::as_u64)
        else {
            return false;
        };
        observed == observed_at
            && i64::try_from(observed).is_ok()
            && confidence <= u64::from(MAX_CONFIDENCE_PERMILLE)
            && !unreadable_envelope_confidence(observation, confidence)
    })
}

fn unreadable_envelope_confidence(envelope: &Value, confidence: u64) -> bool {
    envelope.get("coverage").and_then(Value::as_str) == Some("unreadable")
        && confidence >= u64::from(MAX_CONFIDENCE_PERMILLE)
}

fn finding_evidence_complete(finding: &Value) -> bool {
    let Some(envelope) = finding.get("envelope") else {
        return false;
    };
    let Some(context) = envelope.get("context") else {
        return false;
    };
    let amount_state = envelope
        .get("amount_basis")
        .and_then(|amount| amount.get("state"))
        .and_then(Value::as_str);
    envelope.get("coverage").and_then(Value::as_str) == Some("fresh")
        && envelope.get("reason").and_then(Value::as_str) == Some("none")
        && matches!(amount_state, Some("known_zero" | "gross"))
        && context.get("eligibility").and_then(Value::as_str) == Some("eligible")
        && context
            .get("scope")
            .and_then(|scope| scope.get("state"))
            .and_then(Value::as_str)
            == Some("known")
}

fn finding_coverage_is_complete(
    finding: &Value,
    resources: &[Value],
    source_links: &[Value],
    require_observed: bool,
) -> bool {
    let Some(source) = finding.get("evidence_source") else {
        return false;
    };
    let Some(subject) = finding.get("subject_key").and_then(Value::as_array) else {
        return false;
    };
    let key = match finding.get("resource") {
        Some(key) => key,
        None => {
            let mut links = source_links.iter().filter(|link| {
                link.get("evidence_source") == Some(source)
                    && link
                        .get("resource")
                        .and_then(|resource| resource.get("id"))
                        .and_then(Value::as_str)
                        .is_some_and(|id| byte_array_matches(subject, id))
            });
            let Some(link) = links.next() else {
                return false;
            };
            if links.next().is_some() {
                return false;
            }
            let Some(key) = link.get("resource") else {
                return false;
            };
            key
        }
    };
    let Some(id) = key.get("id").and_then(Value::as_str) else {
        return false;
    };
    if !byte_array_matches(subject, id)
        || !finding_resource_account_matches(finding, key)
        || !source_links.iter().any(|link| {
            link.get("evidence_source") == Some(source)
                && link
                    .get("resource")
                    .is_some_and(|link_key| resource_key_matches(link_key, key))
        })
    {
        return false;
    }
    let mut coverage_rows = resources.iter().filter(|resource| {
        resource
            .get("resource")
            .is_some_and(|resource_key| resource_key_matches(resource_key, key))
    });
    let Some(resource) = coverage_rows.next() else {
        return false;
    };
    if coverage_rows.next().is_some() {
        return false;
    }
    resource.get("evidence_source") == Some(source)
        && (!require_observed || resource.get("observed").and_then(Value::as_bool) == Some(true))
        && resource.get("eligibility")
            == finding
                .get("envelope")
                .and_then(|envelope| envelope.get("context"))
                .and_then(|context| context.get("eligibility"))
}

fn finding_resource_account_matches(finding: &Value, resource: &Value) -> bool {
    let Some(context) = finding
        .get("envelope")
        .and_then(|envelope| envelope.get("context"))
    else {
        return false;
    };
    let Some(scope) = context.get("scope") else {
        return false;
    };
    let Some(resource_account) = resource.get("account").and_then(Value::as_str) else {
        return false;
    };
    match scope.get("state").and_then(Value::as_str) {
        Some("unknown") => true,
        Some("known") => {
            let Some(scope_id) = scope.get("id").and_then(Value::as_array) else {
                return false;
            };
            finding_context_matches_resource_account(
                true,
                scope_id.len(),
                |index| {
                    scope_id
                        .get(index)
                        .and_then(Value::as_u64)
                        .and_then(|byte| u8::try_from(byte).ok())
                },
                resource_account,
            )
        }
        _ => false,
    }
}

fn byte_array_matches(bytes: &[Value], text: &str) -> bool {
    bytes.len() == text.len()
        && bytes
            .iter()
            .zip(text.as_bytes())
            .all(|(byte, expected)| byte.as_u64() == Some(u64::from(*expected)))
}

fn validate_resource_denominators(
    coverage: &Map<String, Value>,
    counts: &CoverageCounts,
) -> Result<(), JsonError> {
    if coverage.get("unknown_resources").and_then(Value::as_u64) != Some(counts.unknown_resources) {
        return Err(JsonError::InvalidField("unknown_resources"));
    }
    for (field, actual) in [
        (
            "eligible_resources",
            (counts.eligible, counts.observed_eligible),
        ),
        (
            "default_resources",
            (counts.defaults, counts.observed_defaults),
        ),
    ] {
        let declared = resource_denominator_counts(coverage, field)?;
        let expected = (counts.unknown_resources == 0).then_some(actual);
        if declared != expected {
            return Err(JsonError::InvalidField(field));
        }
    }
    Ok(())
}

fn validate_scope_denominators(
    coverage: &Map<String, Value>,
    scopes: &[Value],
    explanations: &[Value],
    counts: &CoverageCounts,
) -> Result<(), JsonError> {
    let expected = scope_denominator_count(coverage, "expected_scopes")?;
    if expected.is_some_and(|value| u64::try_from(scopes.len()).ok() != Some(value)) {
        return Err(JsonError::InvalidField("expected_scopes"));
    }
    for (field, actual) in [
        ("complete_scopes", counts.complete_scopes),
        ("partial_scopes", counts.partial_scopes),
        ("unavailable_scopes", counts.unavailable_scopes),
        ("unknown_scopes", counts.unknown_scopes),
    ] {
        if coverage.get(field).and_then(Value::as_u64) != Some(actual) {
            return Err(JsonError::InvalidField(field));
        }
    }
    let incomplete = scopes
        .iter()
        .filter(|scope| !scope_is_complete(scope))
        .count();
    if explanations.len() != incomplete {
        return Err(JsonError::InvalidField("explanations"));
    }
    Ok(())
}

fn coverage_is_complete(
    eligible: Option<(u64, u64)>,
    defaults: Option<(u64, u64)>,
    expected: Option<u64>,
    counts: &CoverageCounts,
) -> bool {
    matches!((eligible, defaults, expected),
        (Some((eligible, observed)), Some((defaults, observed_defaults)), Some(expected))
            if counts.unknown_resources == 0
                && observed == eligible
                && observed_defaults == defaults
                && counts.complete_scopes == expected
                && counts.unknown_scopes == 0
    )
}

fn validate_coverage_rows(
    resources: &[Value],
    scopes: &[Value],
    explanations: &[Value],
    source_links: &[Value],
) -> Result<(), JsonError> {
    validate_unique_resource_rows(resources)?;
    validate_unique_scope_rows(scopes)?;
    validate_unique_source_links(source_links)?;
    validate_resource_links(resources, source_links)?;
    validate_scope_links(resources, scopes, source_links)?;
    validate_scope_explanations(scopes, explanations)
}

fn validate_unique_resource_rows(resources: &[Value]) -> Result<(), JsonError> {
    for (index, resource) in resources.iter().enumerate() {
        let key = resource
            .get("resource")
            .ok_or(JsonError::InvalidField("resource"))?;
        if resources.iter().take(index).any(|previous| {
            previous
                .get("resource")
                .is_some_and(|previous| resource_key_matches(previous, key))
        }) {
            return Err(JsonError::InvalidField("resources"));
        }
    }
    Ok(())
}

fn validate_unique_scope_rows(scopes: &[Value]) -> Result<(), JsonError> {
    for (index, scope) in scopes.iter().enumerate() {
        let key = scope.get("scope").ok_or(JsonError::InvalidField("scope"))?;
        if scopes.iter().take(index).any(|previous| {
            previous
                .get("scope")
                .is_some_and(|previous| scope_key_matches(previous, key))
        }) {
            return Err(JsonError::InvalidField("scopes"));
        }
    }
    Ok(())
}

fn validate_unique_source_links(source_links: &[Value]) -> Result<(), JsonError> {
    for (index, link) in source_links.iter().enumerate() {
        let resource = link
            .get("resource")
            .ok_or(JsonError::InvalidField("resource"))?;
        let source = link
            .get("evidence_source")
            .ok_or(JsonError::InvalidField("evidence_source"))?;
        if source_links.iter().take(index).any(|previous| {
            previous
                .get("resource")
                .is_some_and(|previous| resource_key_matches(previous, resource))
                && previous.get("evidence_source") == Some(source)
        }) {
            return Err(JsonError::InvalidField("source_links"));
        }
    }
    Ok(())
}

fn validate_resource_links(resources: &[Value], source_links: &[Value]) -> Result<(), JsonError> {
    for resource in resources {
        let key = resource
            .get("resource")
            .ok_or(JsonError::InvalidField("resource"))?;
        let source = resource
            .get("evidence_source")
            .ok_or(JsonError::InvalidField("evidence_source"))?;
        if !source_links.iter().any(|link| {
            link.get("resource")
                .is_some_and(|link_key| resource_key_matches(link_key, key))
                && link.get("evidence_source") == Some(source)
        }) {
            return Err(JsonError::InvalidField("source_links"));
        }
    }
    Ok(())
}

fn validate_scope_links(
    resources: &[Value],
    scopes: &[Value],
    source_links: &[Value],
) -> Result<(), JsonError> {
    for scope in scopes {
        let key = scope.get("scope").ok_or(JsonError::InvalidField("scope"))?;
        let Some(parent) = key.get("parent").filter(|parent| !parent.is_null()) else {
            continue;
        };
        if !resources.iter().any(|resource| {
            resource
                .get("resource")
                .is_some_and(|resource_key| resource_key_matches(resource_key, parent))
        }) {
            return Err(JsonError::InvalidField("resources"));
        }
        let source = scope
            .get("evidence_source")
            .ok_or(JsonError::InvalidField("evidence_source"))?;
        if !source_links.iter().any(|link| {
            link.get("resource")
                .is_some_and(|link_key| resource_key_matches(link_key, parent))
                && link.get("evidence_source") == Some(source)
        }) {
            return Err(JsonError::InvalidField("source_links"));
        }
    }
    Ok(())
}

fn validate_scope_explanations(scopes: &[Value], explanations: &[Value]) -> Result<(), JsonError> {
    for scope in scopes.iter().filter(|scope| !scope_is_complete(scope)) {
        let key = scope.get("scope").ok_or(JsonError::InvalidField("scope"))?;
        let outcome = scope
            .get("outcome")
            .ok_or(JsonError::InvalidField("outcome"))?;
        let source = scope
            .get("evidence_source")
            .ok_or(JsonError::InvalidField("evidence_source"))?;
        let matches = explanations
            .iter()
            .filter(|explanation| {
                explanation
                    .get("scope")
                    .is_some_and(|explanation_key| scope_key_matches(explanation_key, key))
                    && explanation.get("outcome") == Some(outcome)
                    && explanation.get("evidence_source") == Some(source)
            })
            .count();
        if matches != 1 {
            return Err(JsonError::InvalidField("explanations"));
        }
    }
    Ok(())
}

fn resource_key_matches(left: &Value, right: &Value) -> bool {
    ["account", "region", "kind", "id"]
        .into_iter()
        .all(|field| left.get(field) == right.get(field))
}

fn scope_key_matches(left: &Value, right: &Value) -> bool {
    [
        "account",
        "region",
        "service",
        "operation",
        "parent",
        "branch",
        "context",
    ]
    .into_iter()
    .all(|field| {
        if field == "parent" {
            match (left.get(field), right.get(field)) {
                (Some(Value::Null), Some(Value::Null)) => true,
                (Some(left), Some(right)) => resource_key_matches(left, right),
                _ => false,
            }
        } else {
            left.get(field) == right.get(field)
        }
    })
}

fn scope_is_complete(scope: &Value) -> bool {
    scope.get("outcome").and_then(Value::as_str) == Some("complete")
}

fn count_coverage(resources: &[Value], scopes: &[Value]) -> Result<CoverageCounts, JsonError> {
    let mut counts = CoverageCounts::default();
    for resource in resources {
        let resource = object(resource, "resources[]")?;
        let eligibility = resource
            .get("eligibility")
            .and_then(Value::as_str)
            .ok_or(JsonError::InvalidField("eligibility"))?;
        match eligibility {
            "eligible" => {
                increment(&mut counts.eligible, "eligible_resources")?;
                if resource.get("observed").and_then(Value::as_bool) == Some(true) {
                    increment(&mut counts.observed_eligible, "eligible_resources")?;
                }
            }
            "default_resource" => {
                increment(&mut counts.defaults, "default_resources")?;
                if resource.get("observed").and_then(Value::as_bool) == Some(true) {
                    increment(&mut counts.observed_defaults, "default_resources")?;
                }
            }
            _ => increment(&mut counts.unknown_resources, "unknown_resources")?,
        }
    }
    for scope in scopes {
        let scope = object(scope, "scopes[]")?;
        let outcome = scope
            .get("outcome")
            .and_then(Value::as_str)
            .ok_or(JsonError::InvalidField("outcome"))?;
        match outcome {
            "complete" => increment(&mut counts.complete_scopes, "complete_scopes")?,
            "partial" => increment(&mut counts.partial_scopes, "partial_scopes")?,
            "inaccessible" | "unsupported" | "failed" => {
                increment(&mut counts.unavailable_scopes, "unavailable_scopes")?
            }
            _ => increment(&mut counts.unknown_scopes, "unknown_scopes")?,
        }
    }
    Ok(counts)
}

fn increment(count: &mut u64, field: &'static str) -> Result<(), JsonError> {
    *count = count.checked_add(1).ok_or(JsonError::InvalidField(field))?;
    Ok(())
}

fn resource_denominator_counts(
    coverage: &Map<String, Value>,
    field: &'static str,
) -> Result<Option<(u64, u64)>, JsonError> {
    let value = coverage
        .get(field)
        .and_then(Value::as_object)
        .ok_or(JsonError::InvalidField(field))?;
    match value.get("state").and_then(Value::as_str) {
        Some("known") => Ok(Some((
            value
                .get("eligible")
                .and_then(Value::as_u64)
                .ok_or(JsonError::InvalidField(field))?,
            value
                .get("observed")
                .and_then(Value::as_u64)
                .ok_or(JsonError::InvalidField(field))?,
        ))),
        Some("unknown") => Ok(None),
        _ => Err(JsonError::InvalidField(field)),
    }
}

fn scope_denominator_count(
    coverage: &Map<String, Value>,
    field: &'static str,
) -> Result<Option<u64>, JsonError> {
    let value = coverage
        .get(field)
        .and_then(Value::as_object)
        .ok_or(JsonError::InvalidField(field))?;
    match value.get("state").and_then(Value::as_str) {
        Some("known") => Ok(Some(
            value
                .get("expected")
                .and_then(Value::as_u64)
                .ok_or(JsonError::InvalidField(field))?,
        )),
        Some("unknown") => Ok(None),
        _ => Err(JsonError::InvalidField(field)),
    }
}

fn validate_resource_coverage(value: &Value) -> Result<(), JsonError> {
    let object = object(value, "resources[]")?;
    validate_resource_key(
        object
            .get("resource")
            .ok_or(JsonError::InvalidField("resource"))?,
    )?;
    let eligibility = object
        .get("eligibility")
        .and_then(Value::as_str)
        .ok_or(JsonError::InvalidField("eligibility"))?;
    if eligibility.is_empty() {
        return Err(JsonError::InvalidField("eligibility"));
    }
    require_bool(object, "observed")?;
    require_bytes_bounded(object, "evidence_source", MAX_SOURCE_LINK_BYTES)
}

fn validate_scope_outcome(value: &Value) -> Result<(), JsonError> {
    let object = object(value, "scopes[]")?;
    if object.len() != 3 {
        return Err(JsonError::InvalidField("scopes[]"));
    }
    validate_scope_key(
        object
            .get("scope")
            .ok_or(JsonError::InvalidField("scope"))?,
    )?;
    let outcome = object
        .get("outcome")
        .and_then(Value::as_str)
        .ok_or(JsonError::InvalidField("outcome"))?;
    if outcome.is_empty() {
        return Err(JsonError::InvalidField("outcome"));
    }
    require_bytes_bounded(object, "evidence_source", MAX_SOURCE_LINK_BYTES)
}

fn validate_scope_explanation(value: &Value) -> Result<(), JsonError> {
    let object = object(value, "explanations[]")?;
    if object.len() != 4 {
        return Err(JsonError::InvalidField("explanations[]"));
    }
    validate_scope_key(
        object
            .get("scope")
            .ok_or(JsonError::InvalidField("scope"))?,
    )?;
    let outcome = object
        .get("outcome")
        .and_then(Value::as_str)
        .ok_or(JsonError::InvalidField("outcome"))?;
    if outcome.is_empty() {
        return Err(JsonError::InvalidField("outcome"));
    }
    require_bytes_bounded(object, "evidence_source", MAX_SOURCE_LINK_BYTES)?;
    require_bytes_bounded(object, "explanation", MAX_SCOPE_EXPLANATION_BYTES)
}

fn validate_finding(value: &Value, expected_rank: FindingRank) -> Result<(), JsonError> {
    let object = object(value, "findings[]")?;
    if object.get("rank").and_then(Value::as_u64) != Some(u64::from(expected_rank.value())) {
        return Err(JsonError::InvalidField("rank"));
    }
    let (rule_id, rule_id_len) = bounded_byte_array::<MAX_RULE_ID_BYTES>(object, "rule_id")?;
    let (rule_version, rule_version_len) =
        bounded_byte_array::<MAX_RULE_VERSION_BYTES>(object, "rule_version")?;
    let (subject_key, subject_key_len) =
        bounded_byte_array::<MAX_SUBJECT_KEY_BYTES>(object, "subject_key")?;
    let (evidence_source, evidence_source_len) =
        bounded_byte_array::<MAX_EVIDENCE_SOURCE_BYTES>(object, "evidence_source")?;
    if evidence_source_len > MAX_EVIDENCE_SOURCE_BYTES {
        return Err(JsonError::InvalidField("evidence_source"));
    }
    let stable_id = fixed_byte_array::<STABLE_ID_BYTES>(object, "stable_id")?;
    let expected_stable_id = canonical_stable_id(
        rule_id
            .get(..rule_id_len)
            .ok_or(JsonError::InvalidField("rule_id"))?,
        rule_version
            .get(..rule_version_len)
            .ok_or(JsonError::InvalidField("rule_version"))?,
        subject_key
            .get(..subject_key_len)
            .ok_or(JsonError::InvalidField("subject_key"))?,
        evidence_source
            .get(..evidence_source_len)
            .ok_or(JsonError::InvalidField("evidence_source"))?,
    )?;
    if stable_id != expected_stable_id {
        return Err(JsonError::InvalidField("stable_id"));
    }
    require_u64(object, "period")?;
    if let Some(resource) = object.get("resource") {
        validate_resource_key(resource)?;
    }
    let envelope = object
        .get("envelope")
        .ok_or(JsonError::InvalidField("envelope"))?;
    validate_envelope(envelope)?;
    let provenance = require_array_bounded(object, "provenance", MAX_PROVENANCE_SOURCES)?;
    let selected = provenance
        .first()
        .ok_or(JsonError::InvalidField("provenance"))?;
    provenance.iter().try_for_each(validate_provenance)?;
    if selected.get("source") != object.get("evidence_source")
        || !provenance_observation_matches(selected, envelope)
    {
        return Err(JsonError::InvalidField("provenance"));
    }
    Ok(())
}

fn provenance_observation_matches(provenance: &Value, envelope: &Value) -> bool {
    let Some(observation) = provenance.get("observation") else {
        return false;
    };
    [
        "coverage",
        "reason",
        "next_action",
        "observed_at_ms",
        "confidence_permille",
        "amount_basis",
        "context",
    ]
    .into_iter()
    .all(|field| observation.get(field) == envelope.get(field))
}

fn bounded_byte_array<const N: usize>(
    object: &Map<String, Value>,
    field: &'static str,
) -> Result<([u8; N], usize), JsonError> {
    let values = object
        .get(field)
        .and_then(Value::as_array)
        .filter(|values| !values.is_empty() && values.len() <= N)
        .ok_or(JsonError::InvalidField(field))?;
    let mut bytes = [0; N];
    for (slot, value) in bytes.iter_mut().zip(values) {
        *slot = value
            .as_u64()
            .and_then(|byte| u8::try_from(byte).ok())
            .ok_or(JsonError::InvalidField(field))?;
    }
    Ok((bytes, values.len()))
}

fn validate_provenance(value: &Value) -> Result<(), JsonError> {
    let object = object(value, "provenance[]")?;
    require_bytes_bounded(object, "source", MAX_EVIDENCE_SOURCE_BYTES)?;
    require_fixed_bytes::<STABLE_ID_BYTES>(object, "evidence_reference")?;
    validate_envelope(
        object
            .get("observation")
            .ok_or(JsonError::InvalidField("observation"))?,
    )
}

fn validate_envelope(value: &Value) -> Result<(), JsonError> {
    let object = object(value, "envelope")?;
    require_string(object, "coverage")?;
    require_string(object, "reason")?;
    let action = object
        .get("next_action")
        .and_then(Value::as_str)
        .ok_or(JsonError::InvalidField("next_action"))?;
    let observed_at_ms = object
        .get("observed_at_ms")
        .and_then(Value::as_u64)
        .ok_or(JsonError::InvalidField("observed_at_ms"))?;
    if i64::try_from(observed_at_ms).is_err() {
        return Err(JsonError::InvalidField("observed_at_ms"));
    }
    let confidence = object
        .get("confidence_permille")
        .and_then(Value::as_u64)
        .ok_or(JsonError::InvalidField("confidence_permille"))?;
    if confidence > u64::from(MAX_CONFIDENCE_PERMILLE) {
        return Err(JsonError::InvalidField("confidence_permille"));
    }
    if object.get("coverage").and_then(Value::as_str) == Some("unreadable")
        && confidence >= u64::from(MAX_CONFIDENCE_PERMILLE)
    {
        return Err(JsonError::InvalidField("confidence_permille"));
    }
    validate_amount_basis(
        object
            .get("amount_basis")
            .ok_or(JsonError::InvalidField("amount_basis"))?,
    )?;
    validate_known_envelope(value)?;
    let context = object
        .get("context")
        .and_then(Value::as_object)
        .ok_or(JsonError::InvalidField("context"))?;
    let eligibility = context
        .get("eligibility")
        .and_then(Value::as_str)
        .ok_or(JsonError::InvalidField("eligibility"))?;
    if eligibility.is_empty() {
        return Err(JsonError::InvalidField("eligibility"));
    }
    validate_resource_scope(
        context
            .get("scope")
            .ok_or(JsonError::InvalidField("scope"))?,
    )?;
    let expected_action = expected_next_action(object);
    if is_known_next_action(action) && expected_action != Some(action) {
        return Err(JsonError::InvalidField("next_action"));
    }
    Ok(())
}

fn validate_known_envelope(value: &Value) -> Result<(), JsonError> {
    let Ok(coverage) = parse_coverage_class(json_string(value, "coverage")?) else {
        return Ok(());
    };
    let Ok(reason) = parse_reason_code(json_string(value, "reason")?) else {
        return Ok(());
    };
    let Some(basis) = json_field(value, "amount_basis")
        .ok()
        .and_then(parse_amount_basis)
    else {
        return Ok(());
    };
    let Some(context) = json_field(value, "context")
        .ok()
        .and_then(parse_evidence_context)
    else {
        return Ok(());
    };
    let observed_at_ms = json_u64(value, "observed_at_ms")?;
    let confidence = u16::try_from(json_u64(value, "confidence_permille")?)
        .map_err(|_| JsonError::InvalidField("confidence_permille"))?;
    Envelope::new(context, coverage, reason, observed_at_ms, confidence, basis)
        .map(|_| ())
        .map_err(map_fact_error)
}

fn map_fact_error(error: FactError) -> JsonError {
    match error {
        FactError::InvalidObservationTime => JsonError::InvalidField("observed_at_ms"),
        FactError::ConfidenceOutOfRange { .. } => JsonError::InvalidField("confidence_permille"),
        FactError::EnvelopeInconsistent { .. } => JsonError::InvalidField("envelope"),
        FactError::UnverifiedKnownZero => JsonError::InvalidField("amount_basis"),
        _ => JsonError::InvalidField("envelope"),
    }
}

fn json_u64(value: &Value, field: &'static str) -> Result<u64, JsonError> {
    json_field(value, field)?
        .as_u64()
        .ok_or(JsonError::InvalidField(field))
}

fn parse_coverage_class(value: &str) -> Result<CoverageClass, JsonError> {
    match value {
        "fresh" => Ok(CoverageClass::Fresh),
        "stale" => Ok(CoverageClass::Stale),
        "partial" => Ok(CoverageClass::Partial),
        "no_coverage" => Ok(CoverageClass::NoCoverage),
        "unreadable" => Ok(CoverageClass::Unreadable),
        _ => Err(JsonError::InvalidField("coverage")),
    }
}

fn parse_reason_code(value: &str) -> Result<ReasonCode, JsonError> {
    match value {
        "field_absent" => Ok(ReasonCode::FieldAbsent),
        "partial_coverage" => Ok(ReasonCode::PartialCoverage),
        "stale_window" => Ok(ReasonCode::StaleWindow),
        "source_unreadable" => Ok(ReasonCode::SourceUnreadable),
        "rule_version_mismatch" => Ok(ReasonCode::RuleVersionMismatch),
        "suppression_expired" => Ok(ReasonCode::SuppressionExpired),
        "none" => Ok(ReasonCode::None),
        _ => Err(JsonError::InvalidField("reason")),
    }
}

fn expected_next_action(envelope: &Map<String, Value>) -> Option<&'static str> {
    let coverage = match envelope.get("coverage")?.as_str()? {
        "fresh" => CoverageClass::Fresh,
        "stale" => CoverageClass::Stale,
        "partial" => CoverageClass::Partial,
        "no_coverage" => CoverageClass::NoCoverage,
        "unreadable" => CoverageClass::Unreadable,
        _ => return None,
    };
    let reason = match envelope.get("reason")?.as_str()? {
        "field_absent" => ReasonCode::FieldAbsent,
        "partial_coverage" => ReasonCode::PartialCoverage,
        "stale_window" => ReasonCode::StaleWindow,
        "source_unreadable" => ReasonCode::SourceUnreadable,
        "rule_version_mismatch" => ReasonCode::RuleVersionMismatch,
        "suppression_expired" => ReasonCode::SuppressionExpired,
        "none" => ReasonCode::None,
        _ => return None,
    };
    let basis = parse_amount_basis(envelope.get("amount_basis")?)?;
    let context = parse_evidence_context(envelope.get("context")?)?;
    let derived = Envelope::new(context, coverage, reason, 0, 0, basis).ok()?;
    Some(next_action(derived.next_action()))
}

fn parse_amount_basis(value: &Value) -> Option<AmountBasis> {
    let object = value.as_object()?;
    match object.get("state")?.as_str()? {
        "absent" => Some(AmountBasis::Absent),
        "known_zero" => Some(AmountBasis::KnownZero),
        "gross" => Some(AmountBasis::Gross {
            usd_micros: object.get("usd_micros")?.as_u64()?,
        }),
        "incremental" => Some(AmountBasis::Incremental {
            usd_micros: object.get("usd_micros")?.as_u64()?,
        }),
        "uncertain" => Some(AmountBasis::Uncertain {
            usd_micros: object.get("usd_micros")?.as_u64()?,
        }),
        _ => None,
    }
}

fn parse_evidence_context(value: &Value) -> Option<EvidenceContext> {
    let object = value.as_object()?;
    let eligibility = match object.get("eligibility")?.as_str()? {
        "eligible" => Eligibility::Eligible,
        "default_resource" => Eligibility::DefaultResource,
        "unknown" => Eligibility::Unknown,
        _ => return None,
    };
    let scope = object.get("scope")?.as_object()?;
    match scope.get("state")?.as_str()? {
        "unknown" => Some(EvidenceContext::unknown_scope(eligibility)),
        "known" => {
            let bytes = scope.get("id")?.as_array()?;
            let mut scope_id = [0; MAX_SCOPE_ID_BYTES];
            for (slot, byte) in scope_id.iter_mut().zip(bytes) {
                *slot = u8::try_from(byte.as_u64()?).ok()?;
            }
            EvidenceContext::known(eligibility, scope_id.get(..bytes.len())?).ok()
        }
        _ => None,
    }
}

fn is_known_next_action(value: &str) -> bool {
    matches!(
        value,
        "assess"
            | "refresh"
            | "collect_missing"
            | "restore_access"
            | "review_rule"
            | "review_suppression"
            | "review_eligibility"
            | "resolve_scope"
    )
}

fn validate_amount_basis(value: &Value) -> Result<(), JsonError> {
    let object = object(value, "amount_basis")?;
    match object.get("state").and_then(Value::as_str) {
        Some("absent" | "known_zero") if object.len() == 1 => Ok(()),
        Some("absent" | "known_zero") => Err(JsonError::InvalidField("amount_basis")),
        Some("gross" | "incremental" | "uncertain") if object.len() == 2 => {
            require_u64(object, "usd_micros")
        }
        Some("gross" | "incremental" | "uncertain") => Err(JsonError::InvalidField("amount_basis")),
        Some(_) => Ok(()),
        None => Err(JsonError::InvalidField("amount_basis.state")),
    }
}

fn validate_resource_scope(value: &Value) -> Result<(), JsonError> {
    let object = object(value, "scope")?;
    match object.get("state").and_then(Value::as_str) {
        Some("unknown") if object.len() == 1 => Ok(()),
        Some("known") if object.len() == 2 => {
            let bytes = object
                .get("id")
                .and_then(Value::as_array)
                .ok_or(JsonError::InvalidField("scope.id"))?;
            if bytes.is_empty()
                || bytes.len() > MAX_SCOPE_ID_BYTES
                || !bytes.iter().all(|byte| {
                    byte.as_u64()
                        .is_some_and(|value| value <= u64::from(u8::MAX))
                })
            {
                Err(JsonError::InvalidField("scope.id"))
            } else {
                Ok(())
            }
        }
        Some(state) if !state.is_empty() => Ok(()),
        _ => Err(JsonError::InvalidField("scope.state")),
    }
}

fn validate_source_link(value: &Value) -> Result<(), JsonError> {
    let object = object(value, "source_links[]")?;
    validate_resource_key(
        object
            .get("resource")
            .ok_or(JsonError::InvalidField("resource"))?,
    )?;
    require_bytes_bounded(object, "evidence_source", MAX_SOURCE_LINK_BYTES)
}

fn validate_resource_key(value: &Value) -> Result<(), JsonError> {
    parse_resource_key(value).map(|_| ())
}

fn parse_resource_key(value: &Value) -> Result<ResourceKey, JsonError> {
    let object = object(value, "resource")?;
    let account = AccountId::parse(string_field(object, "account")?)
        .map_err(|_| JsonError::InvalidField("account"))?;
    let region = Region::parse(string_field(object, "region")?)
        .map_err(|_| JsonError::InvalidField("region"))?;
    let kind =
        Kind::parse(string_field(object, "kind")?).map_err(|_| JsonError::InvalidField("kind"))?;
    let id = ResourceId::parse(string_field(object, "id")?)
        .map_err(|_| JsonError::InvalidField("id"))?;
    Ok(ResourceKey {
        account,
        region,
        kind,
        id,
    })
}

fn validate_scope_key(value: &Value) -> Result<(), JsonError> {
    let object = object(value, "scope")?;
    if object.len() != 7 {
        return Err(JsonError::InvalidField("scope"));
    }
    let account = AccountId::parse(string_field(object, "account")?)
        .map_err(|_| JsonError::InvalidField("account"))?;
    let region = Region::parse(string_field(object, "region")?)
        .map_err(|_| JsonError::InvalidField("region"))?;
    let service = ServiceId::parse(string_field(object, "service")?)
        .map_err(|_| JsonError::InvalidField("service"))?;
    let operation = OperationId::parse(string_field(object, "operation")?)
        .map_err(|_| JsonError::InvalidField("operation"))?;
    let parent = match object.get("parent") {
        Some(Value::Null) => None,
        Some(parent) => Some(parse_resource_key(parent)?),
        None => return Err(JsonError::InvalidField("parent")),
    };
    let mut scope = ScopeKey::new(account, region, service, operation, parent)
        .map_err(|_| JsonError::InvalidField("scope"))?;
    scope = match object.get("branch") {
        Some(Value::Null) => scope,
        Some(Value::String(branch)) => scope
            .with_branch(branch.clone())
            .map_err(|_| JsonError::InvalidField("branch"))?,
        _ => return Err(JsonError::InvalidField("branch")),
    };
    match object.get("context") {
        Some(Value::Null) => {}
        Some(Value::Array(_)) => {
            let context = fixed_byte_array::<32>(object, "context")?;
            scope = scope.with_context(ContentHash::from_bytes(context));
        }
        _ => return Err(JsonError::InvalidField("context")),
    }
    let _ = scope;
    Ok(())
}

fn string_field<'a>(
    object: &'a Map<String, Value>,
    field: &'static str,
) -> Result<&'a str, JsonError> {
    object
        .get(field)
        .and_then(Value::as_str)
        .ok_or(JsonError::InvalidField(field))
}

fn object<'a>(value: &'a Value, field: &'static str) -> Result<&'a Map<String, Value>, JsonError> {
    value.as_object().ok_or(JsonError::InvalidField(field))
}

fn require_bytes_bounded(
    object: &Map<String, Value>,
    field: &'static str,
    maximum: usize,
) -> Result<(), JsonError> {
    let bytes = object
        .get(field)
        .and_then(Value::as_array)
        .ok_or(JsonError::InvalidField(field))?;
    if !bytes.is_empty()
        && bytes.len() <= maximum
        && bytes.iter().all(|byte| {
            byte.as_u64()
                .is_some_and(|value| value <= u64::from(u8::MAX))
        })
    {
        Ok(())
    } else {
        Err(JsonError::InvalidField(field))
    }
}

fn require_fixed_bytes<const N: usize>(
    object: &Map<String, Value>,
    field: &'static str,
) -> Result<(), JsonError> {
    fixed_byte_array::<N>(object, field).map(|_| ())
}

fn fixed_byte_array<const N: usize>(
    object: &Map<String, Value>,
    field: &'static str,
) -> Result<[u8; N], JsonError> {
    let bytes = object
        .get(field)
        .and_then(Value::as_array)
        .filter(|bytes| bytes.len() == N)
        .ok_or(JsonError::InvalidField(field))?;
    let mut result = [0; N];
    for (slot, byte) in result.iter_mut().zip(bytes) {
        *slot = byte
            .as_u64()
            .and_then(|value| u8::try_from(value).ok())
            .ok_or(JsonError::InvalidField(field))?;
    }
    Ok(result)
}

fn require_scope_denominator(
    object: &Map<String, Value>,
    field: &'static str,
) -> Result<(), JsonError> {
    let value = object
        .get(field)
        .and_then(Value::as_object)
        .ok_or(JsonError::InvalidField(field))?;
    match value.get("state").and_then(Value::as_str) {
        Some("known") if value.len() == 2 => require_u64(value, "expected"),
        Some("unknown") if value.len() == 1 => Ok(()),
        _ => Err(JsonError::InvalidField(field)),
    }
}

fn require_denominator(
    object: &Map<String, Value>,
    field: &'static str,
    total: &'static str,
    count: &'static str,
) -> Result<(), JsonError> {
    let value = object
        .get(field)
        .and_then(Value::as_object)
        .ok_or(JsonError::InvalidField(field))?;
    let state = value
        .get("state")
        .and_then(Value::as_str)
        .ok_or(JsonError::InvalidField(field))?;
    match state {
        "known" if value.len() == 3 => {
            let total_value = value
                .get(total)
                .and_then(Value::as_u64)
                .ok_or(JsonError::InvalidField(field))?;
            let count_value = value
                .get(count)
                .and_then(Value::as_u64)
                .ok_or(JsonError::InvalidField(field))?;
            if count_value <= total_value {
                Ok(())
            } else {
                Err(JsonError::InvalidField(field))
            }
        }
        "unknown" if value.len() == 1 => Ok(()),
        "unknown" => Err(JsonError::InvalidField(field)),
        _ => Err(JsonError::InvalidField(field)),
    }
}

fn require_string(object: &Map<String, Value>, field: &'static str) -> Result<(), JsonError> {
    object
        .get(field)
        .and_then(Value::as_str)
        .map(|_| ())
        .ok_or(JsonError::InvalidField(field))
}

fn require_bool(object: &Map<String, Value>, field: &'static str) -> Result<(), JsonError> {
    object
        .get(field)
        .and_then(Value::as_bool)
        .map(|_| ())
        .ok_or(JsonError::InvalidField(field))
}

fn require_u64(object: &Map<String, Value>, field: &'static str) -> Result<(), JsonError> {
    object
        .get(field)
        .and_then(Value::as_u64)
        .map(|_| ())
        .ok_or(JsonError::InvalidField(field))
}

fn require_array<'a>(
    object: &'a Map<String, Value>,
    field: &'static str,
) -> Result<&'a [Value], JsonError> {
    object
        .get(field)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .ok_or(JsonError::InvalidField(field))
}

fn require_array_bounded<'a>(
    object: &'a Map<String, Value>,
    field: &'static str,
    maximum: usize,
) -> Result<&'a [Value], JsonError> {
    let values = require_array(object, field)?;
    if values.len() > maximum {
        Err(JsonError::InvalidField(field))
    } else {
        Ok(values)
    }
}

fn section_json(section: &SectionView<'_>) -> Value {
    json!({
        "id": section.id(),
        "status": section_status(section.status()),
        "observed_at_ms": section.observed_at_ms(),
        "is_green": section.is_green(),
        "coverage_complete": section.coverage_complete(),
        "coverage": {
            "eligible_resources": resource_denominator(section.eligible_resources()),
            "default_resources": resource_denominator(section.default_resources()),
            "unknown_resources": section.unknown_resources(),
            "expected_scopes": scope_denominator(section.expected_scopes()),
            "complete_scopes": section.complete_scopes(),
            "partial_scopes": section.partial_scopes(),
            "unavailable_scopes": section.unavailable_scopes(),
            "unknown_scopes": section.unknown_scopes(),
            "resources": section.resource_coverage().iter().map(resource_coverage_json).collect::<Vec<_>>(),
            "scopes": section.scope_outcomes().iter().map(scope_outcome_json).collect::<Vec<_>>(),
            "explanations": section.scope_explanations().iter().map(scope_explanation_json).collect::<Vec<_>>(),
        },
        "findings": section.findings().iter().map(|finding| finding_json(finding.finding(), finding.resource(), finding.rank())).collect::<Vec<_>>(),
        "source_links": section.source_links().iter().map(source_link_json).collect::<Vec<_>>(),
    })
}

fn resource_denominator(value: ResourceDenominator) -> Value {
    match value {
        ResourceDenominator::Known { eligible, observed } => json!({
            "state": "known",
            "eligible": eligible,
            "observed": observed,
        }),
        ResourceDenominator::Unknown => json!({ "state": "unknown" }),
    }
}

fn scope_denominator(value: ScopeDenominator) -> Value {
    match value {
        ScopeDenominator::Known { expected } => json!({
            "state": "known",
            "expected": expected,
        }),
        ScopeDenominator::Unknown => json!({ "state": "unknown" }),
    }
}

fn resource_coverage_json(value: &ResourceCoverageEvidence<'_>) -> Value {
    json!({
        "resource": resource_key_json(value.resource()),
        "eligibility": eligibility(value.eligibility()),
        "observed": value.observed(),
        "evidence_source": bytes(value.evidence_source()),
    })
}

fn scope_outcome_json(value: &ScopeOutcomeEvidence<'_>) -> Value {
    json!({
        "scope": scope_key_json(value.scope()),
        "outcome": scope_outcome(value.outcome()),
        "evidence_source": bytes(value.evidence_source()),
    })
}

fn scope_explanation_json(value: &ScopeExplanation<'_>) -> Value {
    json!({
        "scope": scope_key_json(value.scope()),
        "outcome": scope_outcome(value.outcome()),
        "evidence_source": bytes(value.evidence_source()),
        "explanation": bytes(value.explanation()),
    })
}

fn source_link_json(value: &SourceLink<'_>) -> Value {
    json!({
        "resource": resource_key_json(value.resource()),
        "evidence_source": bytes(value.evidence_source()),
    })
}

fn finding_json(finding: &Finding, resource: &ResourceKey, rank: u32) -> Value {
    json!({
        "rank": rank,
        "resource": resource_key_json(resource),
        "rule_id": bytes(finding.rule_id()),
        "rule_version": bytes(finding.rule_version()),
        "subject_key": bytes(finding.subject_key()),
        "stable_id": bytes(finding.stable_id().as_bytes()),
        "period": finding.period(),
        "evidence_source": bytes(finding.evidence_source()),
        "envelope": envelope_json(finding.envelope()),
        "provenance": finding.provenance().iter().map(provenance_json).collect::<Vec<_>>(),
    })
}

fn provenance_json(value: &EvidenceProvenance) -> Value {
    json!({
        "source": bytes(value.source()),
        "evidence_reference": bytes(value.evidence_reference().as_bytes()),
        "observation": envelope_json(value.observation()),
    })
}

fn envelope_json(value: &SnapshotEnvelope) -> Value {
    json!({
        "coverage": coverage_class(value.coverage_class()),
        "reason": reason_code(value.reason_code()),
        "next_action": next_action(value.next_action()),
        "observed_at_ms": value.observed_at_ms(),
        "confidence_permille": value.confidence_permille(),
        "amount_basis": amount_basis(value.amount_basis()),
        "context": evidence_context(value.context()),
    })
}

fn evidence_context(value: EvidenceContext) -> Value {
    let scope = match value.scope() {
        ResourceScope::Known(scope) => json!({ "state": "known", "id": bytes(scope.as_bytes()) }),
        ResourceScope::Unknown => json!({ "state": "unknown" }),
    };
    json!({
        "eligibility": eligibility(value.eligibility()),
        "scope": scope,
    })
}

fn amount_basis(value: AmountBasis) -> Value {
    match value {
        AmountBasis::Absent => json!({ "state": "absent" }),
        AmountBasis::KnownZero => json!({ "state": "known_zero" }),
        AmountBasis::Gross { usd_micros } => json!({ "state": "gross", "usd_micros": usd_micros }),
        AmountBasis::Incremental { usd_micros } => {
            json!({ "state": "incremental", "usd_micros": usd_micros })
        }
        AmountBasis::Uncertain { usd_micros } => {
            json!({ "state": "uncertain", "usd_micros": usd_micros })
        }
    }
}

fn resource_key_json(value: &ResourceKey) -> Value {
    json!({
        "account": value.account.as_str(),
        "region": value.region.as_str(),
        "kind": value.kind.as_str(),
        "id": value.id.as_str(),
    })
}

fn scope_key_json(value: &ScopeKey) -> Value {
    json!({
        "account": value.account().as_str(),
        "region": value.region().as_str(),
        "service": value.service().as_str(),
        "operation": value.operation().as_str(),
        "parent": value.parent().map(resource_key_json),
        "branch": value.branch().map(str::to_owned),
        "context": value.context().map(|context| bytes(context.as_bytes())),
    })
}

fn bytes(value: &[u8]) -> Value {
    Value::Array(value.iter().copied().map(Value::from).collect())
}

fn section_status(value: SectionStatus) -> &'static str {
    match value {
        SectionStatus::Unknown => "unknown",
        SectionStatus::Complete => "complete",
        SectionStatus::Partial => "partial",
        SectionStatus::Unavailable => "unavailable",
    }
}

fn eligibility(value: Eligibility) -> &'static str {
    match value {
        Eligibility::Eligible => "eligible",
        Eligibility::DefaultResource => "default_resource",
        Eligibility::Unknown => "unknown",
    }
}

fn scope_outcome(value: ScopeOutcome) -> &'static str {
    match value {
        ScopeOutcome::Complete => "complete",
        ScopeOutcome::Partial => "partial",
        ScopeOutcome::Inaccessible => "inaccessible",
        ScopeOutcome::Unsupported => "unsupported",
        ScopeOutcome::Failed => "failed",
        ScopeOutcome::Unobserved => "unobserved",
    }
}

fn coverage_class(value: CoverageClass) -> &'static str {
    match value {
        CoverageClass::Fresh => "fresh",
        CoverageClass::Stale => "stale",
        CoverageClass::Partial => "partial",
        CoverageClass::NoCoverage => "no_coverage",
        CoverageClass::Unreadable => "unreadable",
    }
}

fn reason_code(value: ReasonCode) -> &'static str {
    match value {
        ReasonCode::FieldAbsent => "field_absent",
        ReasonCode::PartialCoverage => "partial_coverage",
        ReasonCode::StaleWindow => "stale_window",
        ReasonCode::SourceUnreadable => "source_unreadable",
        ReasonCode::RuleVersionMismatch => "rule_version_mismatch",
        ReasonCode::SuppressionExpired => "suppression_expired",
        ReasonCode::None => "none",
    }
}

fn next_action(value: NextAction) -> &'static str {
    match value {
        NextAction::Assess => "assess",
        NextAction::Refresh => "refresh",
        NextAction::CollectMissing => "collect_missing",
        NextAction::RestoreAccess => "restore_access",
        NextAction::ReviewRule => "review_rule",
        NextAction::ReviewSuppression => "review_suppression",
        NextAction::ReviewEligibility => "review_eligibility",
        NextAction::ResolveScope => "resolve_scope",
    }
}
