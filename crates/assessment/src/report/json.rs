use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ScopeOutcome,
    ServiceId,
};
use inventory_core::record::ContentHash;
use serde_json::{Map, Value, json, value::RawValue};
use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::io::{self, Write};
use std::sync::Arc;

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
use crate::ops::rds_exposure::RdsCostReport;
use crate::report::finance::FinanceAttributionReport;

mod decision;
#[cfg(any(test, inventory_verus))]
mod proofs;
mod rds_support;

pub const SUPPORTED_SCHEMA_VERSION: u64 = decision::SUPPORTED_VERSION;
pub const MAX_ASSESSMENT_JSON_BYTES: usize = inventory_core::record::MAX_RECORD_BYTES;
const MAX_JSON_NESTING_DEPTH: usize = 127;
const MAX_JSON_NUMBER_TOKENS: usize = 65_536;
const MAX_JSON_NUMBER_PATH_BYTES: usize = 4 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum JsonPathSegment {
    Key(String),
    Index(usize),
}

type JsonPath = Vec<JsonPathSegment>;
type RawJsonNumbers = HashMap<JsonPath, String>;

#[derive(Default)]
struct JsonNumberBudget {
    tokens: usize,
    path_bytes: usize,
    path_segments: usize,
}

#[derive(Default)]
struct JsonNumberScan {
    raw_numbers: RawJsonNumbers,
    inexact_extensions: Vec<(usize, usize)>,
    inexact_extension_roots: HashSet<String>,
    extension_value_spans: HashMap<String, (usize, usize)>,
}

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
    #[error("assessment JSON allocation failed")]
    Allocation,
    #[error("assessment JSON encoding or decoding failed: {0}")]
    Serde(String),
}

#[derive(Clone, Debug)]
pub struct AssessmentJson {
    coverage_state: CoverageState,
    is_green: bool,
    sections: Vec<Value>,
    historical_sections: Vec<Value>,
    finance_attribution: Option<Value>,
    compute_finance_attribution: Option<Value>,
    extensions: Map<String, Value>,
    raw_extensions: HashMap<String, Arc<RawValue>>,
    raw_numbers: RawJsonNumbers,
}

#[derive(Debug, Default)]
pub struct AssessmentJsonPublication {
    canonical_json: Option<String>,
    assessment: Option<AssessmentJson>,
}

impl AssessmentJsonPublication {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn republish(&mut self, candidate: &str) -> Result<&AssessmentJson, JsonError> {
        self.canonical_json = None;
        self.assessment = None;
        let (assessment, canonical_json) = decode_for_publication(candidate)?;
        self.canonical_json = Some(canonical_json);
        self.assessment = Some(assessment);
        self.assessment
            .as_ref()
            .ok_or(JsonError::InvalidField("publication"))
    }

    pub fn publish_view(
        &mut self,
        view: &AssessmentView<'_>,
    ) -> Result<&AssessmentJson, JsonError> {
        self.canonical_json = None;
        self.assessment = None;
        let candidate = encode(view)?;
        self.republish(&candidate)
    }

    pub fn published(&self) -> Option<&AssessmentJson> {
        self.assessment.as_ref()
    }

    pub fn published_json(&self) -> Option<&str> {
        self.canonical_json.as_deref()
    }
}

impl PartialEq for AssessmentJson {
    fn eq(&self, other: &Self) -> bool {
        self.coverage_state == other.coverage_state
            && self.is_green == other.is_green
            && self.sections == other.sections
            && self.historical_sections == other.historical_sections
            && self.finance_attribution == other.finance_attribution
            && self.compute_finance_attribution == other.compute_finance_attribution
            && self.extensions == other.extensions
            && self.raw_numbers == other.raw_numbers
            && self.raw_extensions.len() == other.raw_extensions.len()
            && self.raw_extensions.iter().all(|(key, raw)| {
                other
                    .raw_extensions
                    .get(key)
                    .is_some_and(|other| other.get() == raw.get())
            })
    }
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

    pub fn finance_attribution(&self) -> Option<&Value> {
        self.finance_attribution.as_ref()
    }

    pub fn compute_finance_attribution(&self) -> Option<&Value> {
        self.compute_finance_attribution.as_ref()
    }

    pub fn extensions(&self) -> &Map<String, Value> {
        &self.extensions
    }

    pub fn raw_extension(&self, key: &str) -> Option<&RawValue> {
        self.raw_extensions.get(key).map(Arc::as_ref)
    }

    pub fn raw_extensions(&self) -> impl Iterator<Item = (&str, &RawValue)> {
        self.raw_extensions
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_ref()))
    }

    pub fn raw_extension_number(&self, path: &[JsonPathSegment]) -> Option<&str> {
        self.raw_numbers
            .get(path)
            .filter(|_| !is_known_report_path(path))
            .map(String::as_str)
    }

    pub fn raw_extension_numbers(&self) -> impl Iterator<Item = (&[JsonPathSegment], &str)> + '_ {
        self.raw_numbers.iter().filter_map(|(path, lexeme)| {
            (!is_known_report_path(path)).then_some((path.as_slice(), lexeme.as_str()))
        })
    }

    pub fn into_json_string(self) -> Result<String, JsonError> {
        let raw_numbers = self.raw_numbers;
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
        if let Some(finance_attribution) = self.finance_attribution {
            root.insert("finance_attribution".to_owned(), finance_attribution);
        }
        if let Some(compute_finance_attribution) = self.compute_finance_attribution {
            root.insert(
                "compute_finance_attribution".to_owned(),
                compute_finance_attribution,
            );
        }
        let mut value = Value::Object(root);
        canonicalize_unknown_denominators_in_document(&mut value);
        canonicalize_json_keys(&mut value);
        let encoded = serialize_canonical_json_value(&value, &raw_numbers)?;
        if encoded.len() > MAX_ASSESSMENT_JSON_BYTES {
            return Err(JsonError::InvalidField("json_bytes"));
        }
        Ok(encoded)
    }
}

pub fn encode(view: &AssessmentView<'_>) -> Result<String, JsonError> {
    encode_with_extension(view, None)
}

pub fn encode_with_rds_support(
    view: &AssessmentView<'_>,
    report: &RdsCostReport<'_>,
) -> Result<String, JsonError> {
    encode_with_extension(
        view,
        Some(("rds_extended_support", rds_support::cost_json(report)?)),
    )
}

/// Encodes the view with one extra root key. A key the report format itself
/// uses (`is_known_root_field`) is refused: the known fields are written after
/// the extensions and would silently replace it.
pub fn encode_with_extension(
    view: &AssessmentView<'_>,
    extension: Option<(&str, Value)>,
) -> Result<String, JsonError> {
    let finance_report = view.finance_attribution();
    let finance_attribution = finance_report.map(crate::report::finance_json::encode);
    let compute_report = view.compute_finance_attribution();
    let compute_finance_attribution = compute_report.map(crate::report::finance_json::encode);
    let mut extensions = Map::new();
    if view.has_rejected_sections() {
        extensions.insert("has_rejected_sections".to_owned(), Value::Bool(true));
    }
    if let Some((key, value)) = extension {
        if extensions.contains_key(key) || is_known_root_field(key) {
            return Err(JsonError::InvalidField("extensions"));
        }
        extensions.insert(key.to_owned(), value);
    }
    preflight_json_size(view, finance_report, compute_report, &extensions)?;
    let sections = view.sections().iter().map(section_json).collect();
    let historical_sections = view
        .historical_sections()
        .iter()
        .map(section_json)
        .collect();
    let coverage_state = coverage_state(view.sections().len());
    AssessmentJson {
        coverage_state,
        is_green: view.is_green(),
        sections,
        historical_sections,
        finance_attribution,
        compute_finance_attribution,
        extensions,
        raw_extensions: HashMap::new(),
        raw_numbers: RawJsonNumbers::new(),
    }
    .into_json_string()
}

fn coverage_state(section_count: usize) -> CoverageState {
    match decision::coverage_state_code(section_count) {
        decision::COVERAGE_EMPTY => CoverageState::Empty,
        _ => CoverageState::Reported,
    }
}

fn canonicalize_unknown_denominators_in_document(value: &mut Value) {
    let Some(root) = value.as_object_mut() else {
        return;
    };
    for field in ["sections", "historical_sections"] {
        if let Some(sections) = root.get_mut(field).and_then(Value::as_array_mut) {
            sections
                .iter_mut()
                .for_each(canonicalize_unknown_denominators);
        }
    }
}

fn canonicalize_unknown_denominators(section: &mut Value) {
    let Some(coverage) = section.get_mut("coverage").and_then(Value::as_object_mut) else {
        return;
    };
    for field in ["eligible_resources", "default_resources", "expected_scopes"] {
        let is_legacy_unknown = coverage
            .get(field)
            .and_then(Value::as_object)
            .and_then(|denominator| denominator.get("state"))
            .and_then(Value::as_str)
            == Some("unknown");
        if is_legacy_unknown {
            coverage.insert(field.to_owned(), Value::Null);
        }
    }
}

fn canonicalize_json_keys(value: &mut Value) {
    let mut pending = vec![value];
    while let Some(value) = pending.pop() {
        match value {
            Value::Array(values) => pending.extend(values.iter_mut()),
            Value::Object(object) => {
                object.sort_keys();
                pending.extend(object.values_mut());
            }
            _ => {}
        }
    }
}

fn serialize_canonical_json_value(
    value: &Value,
    raw_numbers: &RawJsonNumbers,
) -> Result<String, JsonError> {
    let mut output = String::new();
    let mut path = JsonPath::new();
    write_canonical_json_object(
        value.as_object().ok_or(JsonError::InvalidRoot)?,
        raw_numbers,
        &mut path,
        &mut output,
        None,
    )?;
    Ok(output)
}

fn write_canonical_json_value(
    value: &Value,
    raw_numbers: &RawJsonNumbers,
    path: &mut JsonPath,
    output: &mut String,
) -> Result<(), JsonError> {
    if let Some(raw) = raw_numbers.get(path) {
        output.push_str(raw);
        return Ok(());
    }
    match value {
        Value::Null => output.push_str("null"),
        Value::Bool(value) => output.push_str(if *value { "true" } else { "false" }),
        Value::Number(value) => output.push_str(&value.to_string()),
        Value::String(value) => output.push_str(
            &serde_json::to_string(value).map_err(|error| JsonError::Serde(error.to_string()))?,
        ),
        Value::Array(values) => {
            write_canonical_json_array(values, raw_numbers, path, output)?;
        }
        Value::Object(values) => {
            write_canonical_json_object(values, raw_numbers, path, output, None)?;
        }
    }
    Ok(())
}

fn write_canonical_json_array(
    values: &[Value],
    raw_numbers: &RawJsonNumbers,
    path: &mut JsonPath,
    output: &mut String,
) -> Result<(), JsonError> {
    output.push('[');
    for (index, value) in values.iter().enumerate() {
        if index != 0 {
            output.push(',');
        }
        path.try_reserve(1)
            .map_err(|_| JsonError::InvalidField("json_path_memory"))?;
        path.push(JsonPathSegment::Index(index));
        write_canonical_json_value(value, raw_numbers, path, output)?;
        pop_json_path(path)?;
    }
    output.push(']');
    Ok(())
}

fn write_canonical_json_object(
    values: &Map<String, Value>,
    raw_numbers: &RawJsonNumbers,
    path: &mut JsonPath,
    output: &mut String,
    skip_field: Option<&str>,
) -> Result<(), JsonError> {
    let mut entries = Vec::new();
    entries
        .try_reserve(values.len())
        .map_err(|_| JsonError::InvalidField("json_sort_memory"))?;
    entries.extend(values.iter());
    entries.sort_unstable_by_key(|(key, _)| *key);
    output.push('{');
    let mut first = true;
    for (key, value) in entries {
        if skip_field.is_some_and(|field| field == key) {
            continue;
        }
        if !first {
            output.push(',');
        }
        first = false;
        output.push_str(
            &serde_json::to_string(key).map_err(|error| JsonError::Serde(error.to_string()))?,
        );
        output.push(':');
        path.try_reserve(1)
            .map_err(|_| JsonError::InvalidField("json_path_memory"))?;
        path.push(JsonPathSegment::Key(key.clone()));
        write_canonical_json_value(value, raw_numbers, path, output)?;
        pop_json_path(path)?;
    }
    output.push('}');
    Ok(())
}

fn checked_schema_version(version: u64) -> Result<(), JsonError> {
    if decision::schema_version_supported(version) {
        Ok(())
    } else {
        Err(JsonError::UnsupportedSchemaVersion { version })
    }
}

fn preflight_json_size(
    view: &AssessmentView<'_>,
    finance_report: Option<&FinanceAttributionReport<'_>>,
    compute_report: Option<&FinanceAttributionReport<'_>>,
    extensions: &Map<String, Value>,
) -> Result<(), JsonError> {
    let base_size = AssessmentJson {
        coverage_state: coverage_state(view.sections().len()),
        is_green: view.is_green(),
        sections: Vec::new(),
        historical_sections: Vec::new(),
        finance_attribution: None,
        compute_finance_attribution: None,
        extensions: extensions.clone(),
        raw_extensions: HashMap::new(),
        raw_numbers: RawJsonNumbers::new(),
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
    let history_size = section_array_payload_size(view.historical_sections(), remaining)?;
    let mut remaining = remaining
        .checked_sub(history_size)
        .ok_or(JsonError::InvalidField("json_bytes"))?;
    let finance_size = match finance_report {
        Some(report) => crate::report::finance_json::encoded_size(report, remaining)?,
        None => 0,
    };
    remaining = remaining
        .checked_sub(finance_size)
        .ok_or(JsonError::InvalidField("json_bytes"))?;
    let compute_size = match compute_report {
        Some(report) => crate::report::finance_json::encoded_compute_size(report, remaining)?,
        None => 0,
    };
    remaining
        .checked_sub(compute_size)
        .ok_or(JsonError::InvalidField("json_bytes"))?;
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
    decode_internal(input, false).map(|(assessment, _)| assessment)
}

fn decode_for_publication(input: &str) -> Result<(AssessmentJson, String), JsonError> {
    let (assessment, canonical_json) = decode_internal(input, true)?;
    let canonical_json = canonical_json.ok_or(JsonError::InvalidField("json_bytes"))?;
    Ok((assessment, canonical_json))
}

fn decode_internal(
    input: &str,
    build_canonical_json: bool,
) -> Result<(AssessmentJson, Option<String>), JsonError> {
    if input.len() > MAX_ASSESSMENT_JSON_BYTES {
        return Err(JsonError::InvalidField("json_bytes"));
    }
    let mut number_scan = collect_json_numbers(input)?;
    let mut value = parse_json_value(input, &number_scan)?;
    let raw_numbers = std::mem::take(&mut number_scan.raw_numbers);
    let Value::Object(root) = &value else {
        return Err(JsonError::InvalidRoot);
    };
    let version = root
        .get("schema_version")
        .and_then(Value::as_u64)
        .ok_or(JsonError::InvalidSchemaVersion)?;
    checked_schema_version(version)?;
    let sections = root
        .get("sections")
        .and_then(Value::as_array)
        .ok_or(JsonError::InvalidField("sections"))?;
    let historical_sections = root
        .get("historical_sections")
        .and_then(Value::as_array)
        .ok_or(JsonError::InvalidField("historical_sections"))?;
    if sections.len() > MAX_SECTIONS || historical_sections.len() > MAX_SECTION_HISTORY {
        return Err(JsonError::InvalidField("sections"));
    }
    sections
        .iter()
        .enumerate()
        .try_for_each(|(index, section)| {
            validate_section(
                section,
                &[
                    JsonPathSegment::Key("sections".to_owned()),
                    JsonPathSegment::Index(index),
                ],
                &raw_numbers,
            )
        })?;
    validate_unique_active_section_ids(sections)?;
    historical_sections
        .iter()
        .enumerate()
        .try_for_each(|(index, section)| {
            validate_section(
                section,
                &[
                    JsonPathSegment::Key("historical_sections".to_owned()),
                    JsonPathSegment::Index(index),
                ],
                &raw_numbers,
            )
        })?;
    canonicalize_unknown_denominators_in_document(&mut value);
    if build_canonical_json {
        canonicalize_json_keys(&mut value);
    }
    let raw_extensions = build_raw_extensions(
        input,
        &number_scan.extension_value_spans,
        &number_scan.inexact_extension_roots,
    )?;
    let canonical_json = if build_canonical_json {
        let canonical = serialize_canonical_json_value(&value, &raw_numbers)?;
        if canonical.len() > MAX_ASSESSMENT_JSON_BYTES {
            return Err(JsonError::InvalidField("json_bytes"));
        }
        Some(canonical)
    } else {
        None
    };
    let Value::Object(mut root) = value else {
        return Err(JsonError::InvalidRoot);
    };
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
    let finance_attribution = root.remove("finance_attribution");
    if let Some(report) = &finance_attribution {
        crate::report::finance_json::validate(report)?;
    }
    let compute_finance_attribution = root.remove("compute_finance_attribution");
    if let Some(report) = &compute_finance_attribution {
        crate::report::finance_json::validate_compute(report)?;
    }
    if let CoverageState::Unknown(value) = &coverage_state {
        root.insert("coverage_state".to_owned(), Value::String(value.clone()));
    }
    let empty = decision::coverage_state_code(sections.len()) == decision::COVERAGE_EMPTY;
    if !matches!(&coverage_state, CoverageState::Unknown(_))
        && ((coverage_state == CoverageState::Empty && !empty)
            || (coverage_state == CoverageState::Reported && empty))
    {
        return Err(JsonError::InvalidField("coverage_state"));
    }
    if !decision::decoder_root_consistent(
        is_green,
        sections.len(),
        rejected,
        matches!(&coverage_state, CoverageState::Unknown(_)),
        sections
            .iter()
            .all(|section| section.get("is_green") == Some(&Value::Bool(true))),
    ) {
        return Err(JsonError::InvalidField("is_green"));
    }
    let mut extensions = Map::new();
    for (key, value) in root {
        extensions.insert(key, value);
    }
    Ok((
        AssessmentJson {
            coverage_state,
            is_green,
            sections,
            historical_sections,
            finance_attribution,
            compute_finance_attribution,
            extensions,
            raw_extensions,
            raw_numbers,
        },
        canonical_json,
    ))
}

fn build_raw_extensions(
    input: &str,
    spans: &HashMap<String, (usize, usize)>,
    keys: &HashSet<String>,
) -> Result<HashMap<String, Arc<RawValue>>, JsonError> {
    let mut extensions = HashMap::new();
    extensions
        .try_reserve(keys.len())
        .map_err(|_| JsonError::InvalidField("json_memory"))?;
    for key in keys {
        let (start, end) = spans
            .get(key)
            .copied()
            .ok_or(JsonError::InvalidField("extensions"))?;
        let raw = input.get(start..end).ok_or_else(invalid_json_structure)?;
        let raw = copy_raw_json_value(raw)?;
        extensions.insert(key.clone(), raw);
    }
    Ok(extensions)
}

fn copy_raw_json_value(raw: &str) -> Result<Arc<RawValue>, JsonError> {
    let mut owned = String::new();
    owned
        .try_reserve(raw.len())
        .map_err(|_| JsonError::InvalidField("json_memory"))?;
    owned.push_str(raw);
    RawValue::from_string(owned)
        .map(Arc::from)
        .map_err(|error| JsonError::Serde(error.to_string()))
}

fn parse_json_value(input: &str, scan: &JsonNumberScan) -> Result<Value, JsonError> {
    if scan.inexact_extensions.is_empty() {
        return serde_json::from_str(input).map_err(|error| JsonError::Serde(error.to_string()));
    }
    let mut normalized = String::new();
    normalized
        .try_reserve(input.len())
        .map_err(|_| JsonError::InvalidField("json_memory"))?;
    let mut cursor = 0;
    for (start, end) in &scan.inexact_extensions {
        normalized.push_str(
            input
                .get(cursor..*start)
                .ok_or_else(invalid_json_structure)?,
        );
        normalized.push_str("null");
        cursor = *end;
    }
    normalized.push_str(input.get(cursor..).ok_or_else(invalid_json_structure)?);
    serde_json::from_str(&normalized).map_err(|error| JsonError::Serde(error.to_string()))
}

fn collect_json_numbers(input: &str) -> Result<JsonNumberScan, JsonError> {
    let mut cursor = 0;
    let mut path = JsonPath::new();
    let mut scan = JsonNumberScan::default();
    let mut budget = JsonNumberBudget::default();
    scan_json_value(input, &mut cursor, 0, &mut path, &mut scan, &mut budget)?;
    skip_json_whitespace(input, &mut cursor);
    if cursor != input.len() {
        return Err(JsonError::Serde("invalid JSON structure".to_owned()));
    }
    Ok(scan)
}

fn scan_json_value(
    input: &str,
    cursor: &mut usize,
    depth: usize,
    path: &mut JsonPath,
    numbers: &mut JsonNumberScan,
    budget: &mut JsonNumberBudget,
) -> Result<(), JsonError> {
    skip_json_whitespace(input, cursor);
    match next_json_byte(input, cursor) {
        Some(b'{') if depth >= MAX_JSON_NESTING_DEPTH => {
            Err(JsonError::Serde("JSON nesting limit exceeded".to_owned()))
        }
        Some(b'[') if depth >= MAX_JSON_NESTING_DEPTH => {
            Err(JsonError::Serde("JSON nesting limit exceeded".to_owned()))
        }
        Some(b'{') => scan_json_object(input, cursor, depth, path, numbers, budget),
        Some(b'[') => scan_json_array(input, cursor, depth, path, numbers, budget),
        Some(b'"') => scan_json_string(input, cursor),
        Some(_) => scan_json_primitive(input, cursor, path, numbers, budget),
        None => Err(JsonError::Serde("invalid JSON structure".to_owned())),
    }
}

fn scan_json_object(
    input: &str,
    cursor: &mut usize,
    depth: usize,
    path: &mut JsonPath,
    numbers: &mut JsonNumberScan,
    budget: &mut JsonNumberBudget,
) -> Result<(), JsonError> {
    consume_json_byte(input, cursor, b'{')?;
    skip_json_whitespace(input, cursor);
    if next_json_byte(input, cursor) == Some(b'}') {
        advance_json_cursor(cursor, 1).ok_or_else(invalid_json_structure)?;
        return Ok(());
    }
    let mut keys = HashSet::new();
    loop {
        skip_json_whitespace(input, cursor);
        let key = scan_json_object_key(input, cursor)?;
        if key == "$serde_json::private::Number" {
            return Err(JsonError::Serde(
                "reserved JSON number representation".to_owned(),
            ));
        }
        let key = key.into_owned();
        let extension_key = (path.is_empty() && !is_known_root_field(&key)).then_some(key.as_str());
        keys.try_reserve(1)
            .map_err(|_| JsonError::InvalidField("json_key_memory"))?;
        if !keys.insert(key.clone()) {
            return Err(JsonError::Serde("duplicate JSON object field".to_owned()));
        }
        skip_json_whitespace(input, cursor);
        consume_json_byte(input, cursor, b':')?;
        path.try_reserve(1)
            .map_err(|_| JsonError::InvalidField("json_path_memory"))?;
        path.push(JsonPathSegment::Key(key.clone()));
        skip_json_whitespace(input, cursor);
        let value_start = *cursor;
        scan_json_value(
            input,
            cursor,
            depth
                .checked_add(1)
                .ok_or(JsonError::InvalidField("json_depth"))?,
            path,
            numbers,
            budget,
        )?;
        pop_json_path(path)?;
        record_extension_value_span(numbers, extension_key, value_start, *cursor)?;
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

fn record_extension_value_span(
    numbers: &mut JsonNumberScan,
    extension_key: Option<&str>,
    start: usize,
    end: usize,
) -> Result<(), JsonError> {
    if let Some(key) = extension_key.filter(|key| numbers.inexact_extension_roots.contains(*key)) {
        numbers
            .extension_value_spans
            .try_reserve(1)
            .map_err(|_| JsonError::InvalidField("json_number_memory"))?;
        numbers
            .extension_value_spans
            .insert(key.to_owned(), (start, end));
    }
    Ok(())
}

fn scan_json_object_key<'a>(input: &'a str, cursor: &mut usize) -> Result<Cow<'a, str>, JsonError> {
    let start = *cursor;
    scan_json_string(input, cursor)?;
    let raw_key_bytes = input
        .as_bytes()
        .get(start..*cursor)
        .ok_or_else(invalid_json_structure)?;
    let raw_key =
        std::str::from_utf8(raw_key_bytes).map_err(|error| JsonError::Serde(error.to_string()))?;
    if raw_key_bytes.contains(&b'\\') {
        serde_json::from_str(raw_key)
            .map(Cow::Owned)
            .map_err(|error| JsonError::Serde(error.to_string()))
    } else {
        let key_bytes = raw_key_bytes
            .split_first()
            .and_then(|(_, rest)| rest.split_last().map(|(_, inner)| inner))
            .ok_or_else(invalid_json_structure)?;
        std::str::from_utf8(key_bytes)
            .map(Cow::Borrowed)
            .map_err(|error| JsonError::Serde(error.to_string()))
    }
}

fn scan_json_array(
    input: &str,
    cursor: &mut usize,
    depth: usize,
    path: &mut JsonPath,
    numbers: &mut JsonNumberScan,
    budget: &mut JsonNumberBudget,
) -> Result<(), JsonError> {
    consume_json_byte(input, cursor, b'[')?;
    skip_json_whitespace(input, cursor);
    if next_json_byte(input, cursor) == Some(b']') {
        advance_json_cursor(cursor, 1).ok_or_else(invalid_json_structure)?;
        return Ok(());
    }
    let mut index = 0usize;
    loop {
        path.try_reserve(1)
            .map_err(|_| JsonError::InvalidField("json_path_memory"))?;
        path.push(JsonPathSegment::Index(index));
        scan_json_value(
            input,
            cursor,
            depth
                .checked_add(1)
                .ok_or(JsonError::InvalidField("json_depth"))?,
            path,
            numbers,
            budget,
        )?;
        pop_json_path(path)?;
        skip_json_whitespace(input, cursor);
        match next_json_byte(input, cursor) {
            Some(b',') => {
                advance_json_cursor(cursor, 1).ok_or_else(invalid_json_structure)?;
                index = index
                    .checked_add(1)
                    .ok_or(JsonError::InvalidField("json_array_index"))?;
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

fn scan_json_primitive(
    input: &str,
    cursor: &mut usize,
    path: &mut JsonPath,
    numbers: &mut JsonNumberScan,
    budget: &mut JsonNumberBudget,
) -> Result<(), JsonError> {
    let start = *cursor;
    while let Some(byte) = next_json_byte(input, cursor) {
        if matches!(byte, b',' | b']' | b'}' | b' ' | b'\n' | b'\r' | b'\t') {
            break;
        }
        advance_json_cursor(cursor, 1).ok_or_else(invalid_json_structure)?;
    }
    if *cursor == start {
        return Err(JsonError::Serde("invalid JSON value".to_owned()));
    }
    let raw = input
        .get(start..*cursor)
        .ok_or_else(invalid_json_structure)?;
    if raw.as_bytes().first().is_some_and(u8::is_ascii_digit) || raw.starts_with('-') {
        if !valid_json_number_lexeme(raw) {
            return Err(JsonError::Serde("invalid JSON number".to_owned()));
        }
        let path_bytes = json_path_bytes(path)?;
        budget.tokens = budget
            .tokens
            .checked_add(1)
            .filter(|tokens| *tokens <= MAX_JSON_NUMBER_TOKENS)
            .ok_or(JsonError::InvalidField("json_number_tokens"))?;
        budget.path_bytes = budget
            .path_bytes
            .checked_add(path_bytes)
            .and_then(|bytes| bytes.checked_add(raw.len()))
            .filter(|bytes| *bytes <= MAX_JSON_NUMBER_PATH_BYTES)
            .ok_or(JsonError::InvalidField("json_number_bytes"))?;
        budget.path_segments = budget
            .path_segments
            .checked_add(path.len())
            .filter(|segments| *segments <= 262_144)
            .ok_or(JsonError::InvalidField("json_number_paths"))?;
        numbers
            .raw_numbers
            .try_reserve(1)
            .map_err(|_| JsonError::InvalidField("json_number_memory"))?;
        drop(numbers.raw_numbers.insert(path.clone(), raw.to_owned()));
        if !is_exact_json_integer(raw) && !is_known_report_path(path) {
            let root = match path.first() {
                Some(JsonPathSegment::Key(root)) => Some(root),
                _ => None,
            };
            numbers
                .inexact_extensions
                .try_reserve(1)
                .map_err(|_| JsonError::InvalidField("json_number_memory"))?;
            numbers.inexact_extensions.push((start, *cursor));
            if let Some(root) = root.filter(|root| !is_known_root_field(root))
                && !numbers.inexact_extension_roots.contains(root)
            {
                numbers
                    .inexact_extension_roots
                    .try_reserve(1)
                    .map_err(|_| JsonError::InvalidField("json_number_memory"))?;
                numbers.inexact_extension_roots.insert(root.clone());
            }
        }
    }
    Ok(())
}

fn is_exact_json_integer(value: &str) -> bool {
    !value
        .as_bytes()
        .iter()
        .any(|byte| matches!(*byte, b'.' | b'e' | b'E'))
        && serde_json::from_str::<serde_json::Number>(value)
            .is_ok_and(|number| number.as_i64().is_some() || number.as_u64().is_some())
}

fn valid_json_number_lexeme(value: &str) -> bool {
    let bytes = value.as_bytes();
    let mut cursor = if bytes.first() == Some(&b'-') { 1 } else { 0 };
    match bytes.get(cursor) {
        Some(b'0') => {
            cursor = cursor.saturating_add(1);
            if bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
                return false;
            }
        }
        Some(b'1'..=b'9') => {
            cursor = cursor.saturating_add(1);
            while bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
                cursor = cursor.saturating_add(1);
            }
        }
        _ => return false,
    }
    if bytes.get(cursor) == Some(&b'.') {
        cursor = cursor.saturating_add(1);
        let first_fraction_digit = cursor;
        while bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
            cursor = cursor.saturating_add(1);
        }
        if cursor == first_fraction_digit {
            return false;
        }
    }
    if matches!(bytes.get(cursor), Some(b'e' | b'E')) {
        cursor = cursor.saturating_add(1);
        if matches!(bytes.get(cursor), Some(b'+' | b'-')) {
            cursor = cursor.saturating_add(1);
        }
        let first_exponent_digit = cursor;
        while bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
            cursor = cursor.saturating_add(1);
        }
        if cursor == first_exponent_digit {
            return false;
        }
    }
    cursor == bytes.len()
}

fn is_known_root_field(key: &str) -> bool {
    matches!(
        key,
        "schema_version"
            | "coverage_state"
            | "is_green"
            | "sections"
            | "historical_sections"
            | "has_rejected_sections"
            | "finance_attribution"
            | "compute_finance_attribution"
    )
}

fn is_known_report_path(path: &[JsonPathSegment]) -> bool {
    if path.len() == 1 && path_key(path, 0, "schema_version") {
        return true;
    }
    if path.len() == 1 && key_at(path, 0).is_some_and(is_known_root_field) {
        return true;
    }
    if !is_section_path(path) {
        return false;
    }
    is_section_scalar_path(path)
        || is_coverage_number_path(path)
        || is_section_byte_array_path(path)
        || is_finding_number_path(path)
}

fn is_section_byte_array_path(path: &[JsonPathSegment]) -> bool {
    let section_root = (path_key(path, 0, "sections") || path_key(path, 0, "historical_sections"))
        && path_index(path, 1);
    if !section_root {
        return false;
    }
    (path.len() == 6
        && path_key(path, 2, "source_links")
        && path_index(path, 3)
        && path_key(path, 4, "evidence_source")
        && path_index(path, 5))
        || is_coverage_byte_array_path(path)
        || (path.len() == 8
            && path_key(path, 2, "coverage")
            && matches!(key_at(path, 3), Some("scopes" | "explanations"))
            && path_index(path, 4)
            && path_key(path, 5, "scope")
            && path_key(path, 6, "context")
            && path_index(path, 7))
}

fn is_coverage_byte_array_path(path: &[JsonPathSegment]) -> bool {
    if path.len() != 7
        || !path_key(path, 2, "coverage")
        || !path_index(path, 4)
        || !path_index(path, 6)
    {
        return false;
    }
    matches!(
        (key_at(path, 3), key_at(path, 5)),
        (Some("resources" | "scopes"), Some("evidence_source"))
            | (
                Some("explanations"),
                Some("evidence_source" | "explanation")
            )
    )
}

fn is_section_path(path: &[JsonPathSegment]) -> bool {
    path.len() >= 3
        && (path_key(path, 0, "sections") || path_key(path, 0, "historical_sections"))
        && path_index(path, 1)
}

fn is_section_scalar_path(path: &[JsonPathSegment]) -> bool {
    path.len() == 3 && path_key(path, 2, "observed_at_ms")
}

fn is_coverage_number_path(path: &[JsonPathSegment]) -> bool {
    if path.len() == 4 && path_key(path, 2, "coverage") {
        return matches!(
            key_at(path, 3),
            Some(
                "unknown_resources"
                    | "complete_scopes"
                    | "partial_scopes"
                    | "unavailable_scopes"
                    | "unknown_scopes"
            )
        );
    }
    if path.len() == 5 && path_key(path, 2, "coverage") {
        return matches!(
            (key_at(path, 3), key_at(path, 4)),
            (
                Some("eligible_resources" | "default_resources"),
                Some("eligible" | "observed")
            ) | (Some("expected_scopes"), Some("expected"))
        );
    }
    false
}

fn is_finding_number_path(path: &[JsonPathSegment]) -> bool {
    let finding_root = path.len() >= 5 && path_key(path, 2, "findings") && path_index(path, 3);
    finding_root
        && ((path.len() == 5 && matches!(key_at(path, 4), Some("rank" | "period")))
            || is_finding_envelope_number_path(path)
            || is_finding_provenance_number_path(path)
            || is_finding_byte_array_path(path))
}

fn is_finding_envelope_number_path(path: &[JsonPathSegment]) -> bool {
    (path.len() == 6
        && path_key(path, 4, "envelope")
        && matches!(
            key_at(path, 5),
            Some("observed_at_ms" | "confidence_permille")
        ))
        || (path.len() == 7
            && path_key(path, 4, "envelope")
            && path_key(path, 5, "amount_basis")
            && path_key(path, 6, "usd_micros"))
}

fn is_finding_provenance_number_path(path: &[JsonPathSegment]) -> bool {
    (path.len() == 8
        && path_key(path, 4, "provenance")
        && path_index(path, 5)
        && path_key(path, 6, "observation")
        && matches!(
            key_at(path, 7),
            Some("observed_at_ms" | "confidence_permille")
        ))
        || (path.len() == 9
            && path_key(path, 4, "provenance")
            && path_index(path, 5)
            && path_key(path, 6, "observation")
            && path_key(path, 7, "amount_basis")
            && path_key(path, 8, "usd_micros"))
}

fn is_finding_byte_array_path(path: &[JsonPathSegment]) -> bool {
    (path.len() == 6
        && path_index(path, 5)
        && matches!(
            key_at(path, 4),
            Some("rule_id" | "rule_version" | "subject_key" | "stable_id" | "evidence_source")
        ))
        || (path.len() == 8
            && path_key(path, 4, "provenance")
            && path_index(path, 5)
            && matches!(key_at(path, 6), Some("source" | "evidence_reference"))
            && path_index(path, 7))
        || (path.len() == 9
            && path_key(path, 4, "envelope")
            && path_key(path, 5, "context")
            && path_key(path, 6, "scope")
            && path_key(path, 7, "id")
            && path_index(path, 8))
        || (path.len() == 11
            && path_key(path, 4, "provenance")
            && path_index(path, 5)
            && path_key(path, 6, "observation")
            && path_key(path, 7, "context")
            && path_key(path, 8, "scope")
            && path_key(path, 9, "id")
            && path_index(path, 10))
}

fn path_key(path: &[JsonPathSegment], index: usize, expected: &str) -> bool {
    key_at(path, index) == Some(expected)
}

fn key_at(path: &[JsonPathSegment], index: usize) -> Option<&str> {
    match path.get(index) {
        Some(JsonPathSegment::Key(key)) => Some(key),
        _ => None,
    }
}

fn path_index(path: &[JsonPathSegment], index: usize) -> bool {
    matches!(path.get(index), Some(JsonPathSegment::Index(_)))
}

fn pop_json_path(path: &mut JsonPath) -> Result<(), JsonError> {
    match path.pop() {
        Some(_) => Ok(()),
        None => Err(JsonError::InvalidField("json_path")),
    }
}

fn decimal_digits(mut value: usize) -> usize {
    let mut digits: usize = 1;
    while value >= 10 {
        value /= 10;
        digits = digits.saturating_add(1);
    }
    digits
}

fn json_path_bytes(path: &[JsonPathSegment]) -> Result<usize, JsonError> {
    path.iter().try_fold(0usize, |total, segment| {
        let bytes = match segment {
            JsonPathSegment::Key(key) => key.len(),
            JsonPathSegment::Index(index) => decimal_digits(*index),
        };
        total
            .checked_add(bytes)
            .ok_or(JsonError::InvalidField("json_number_bytes"))
    })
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

fn validate_section(
    value: &Value,
    section_path: &[JsonPathSegment],
    raw_numbers: &RawJsonNumbers,
) -> Result<(), JsonError> {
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
    validate_canonical_finding_order(findings, section_path, raw_numbers)?;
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

fn validate_canonical_finding_order(
    findings: &[Value],
    section_path: &[JsonPathSegment],
    raw_numbers: &RawJsonNumbers,
) -> Result<(), JsonError> {
    for (index, pair) in findings.windows(2).enumerate() {
        let Some((left, right)) = pair.split_first() else {
            continue;
        };
        let Some(right) = right.first() else {
            continue;
        };
        let left_path = finding_path(section_path, index);
        let right_index = index
            .checked_add(1)
            .ok_or(JsonError::InvalidField("findings"))?;
        let right_path = finding_path(section_path, right_index);
        if compare_json_findings(left, right, &left_path, &right_path, raw_numbers)?
            == Ordering::Greater
        {
            return Err(JsonError::InvalidField("findings"));
        }
    }
    Ok(())
}

fn finding_path(section_path: &[JsonPathSegment], index: usize) -> JsonPath {
    let mut path = section_path.to_vec();
    path.push(JsonPathSegment::Key("findings".to_owned()));
    path.push(JsonPathSegment::Index(index));
    path
}

fn finding_component_path(finding_path: &[JsonPathSegment], keys: &[&str]) -> JsonPath {
    let mut path = finding_path.to_vec();
    path.extend(
        keys.iter()
            .map(|key| JsonPathSegment::Key((*key).to_owned())),
    );
    path
}

fn finding_index_path(finding_path: &[JsonPathSegment], index: usize, key: &str) -> JsonPath {
    let mut path = finding_path.to_vec();
    path.push(JsonPathSegment::Key("provenance".to_owned()));
    path.push(JsonPathSegment::Index(index));
    path.push(JsonPathSegment::Key(key.to_owned()));
    path
}

fn compare_json_findings(
    left: &Value,
    right: &Value,
    left_path: &[JsonPathSegment],
    right_path: &[JsonPathSegment],
    raw_numbers: &RawJsonNumbers,
) -> Result<Ordering, JsonError> {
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
    let left_envelope_path = finding_component_path(left_path, &["envelope"]);
    let right_envelope_path = finding_component_path(right_path, &["envelope"]);
    order = compare_then(order, || {
        compare_json_envelopes(
            left_envelope,
            right_envelope,
            &left_envelope_path,
            &right_envelope_path,
            raw_numbers,
        )
    })?;
    order = compare_then(order, || {
        compare_json_provenance(left, right, left_path, right_path, raw_numbers)
    })?;
    compare_then(order, || {
        compare_finding_payload(left, right, left_path, right_path, raw_numbers)
    })
}

fn serialize_canonical_json_value_at_path(
    value: &Value,
    raw_numbers: &RawJsonNumbers,
    initial_path: &[JsonPathSegment],
    skip_field: Option<&str>,
) -> Result<String, JsonError> {
    let mut path = JsonPath::new();
    path.try_reserve(initial_path.len())
        .map_err(|_| JsonError::InvalidField("json_path_memory"))?;
    path.extend_from_slice(initial_path);
    let mut output = String::new();
    match value {
        Value::Object(object) => {
            write_canonical_json_object(object, raw_numbers, &mut path, &mut output, skip_field)?
        }
        _ => write_canonical_json_value(value, raw_numbers, &mut path, &mut output)?,
    }
    Ok(output)
}

fn compare_finding_payload(
    left: &Value,
    right: &Value,
    left_path: &[JsonPathSegment],
    right_path: &[JsonPathSegment],
    raw_numbers: &RawJsonNumbers,
) -> Result<Ordering, JsonError> {
    compare_json_extension_at_paths(left, right, left_path, right_path, raw_numbers)
}

fn compare_json_provenance(
    left: &Value,
    right: &Value,
    left_path: &[JsonPathSegment],
    right_path: &[JsonPathSegment],
    raw_numbers: &RawJsonNumbers,
) -> Result<Ordering, JsonError> {
    let left = json_field(left, "provenance")?
        .as_array()
        .ok_or(JsonError::InvalidField("provenance"))?;
    let right = json_field(right, "provenance")?
        .as_array()
        .ok_or(JsonError::InvalidField("provenance"))?;
    for (index, (left_source, right_source)) in left.iter().zip(right).enumerate() {
        let mut order = compare_byte_fields(left_source, right_source, "source")?;
        order = compare_then(order, || {
            compare_byte_fields(left_source, right_source, "evidence_reference")
        })?;
        let left_observation_path = finding_index_path(left_path, index, "observation");
        let right_observation_path = finding_index_path(right_path, index, "observation");
        order = compare_then(order, || {
            compare_json_envelopes(
                json_field(left_source, "observation")?,
                json_field(right_source, "observation")?,
                &left_observation_path,
                &right_observation_path,
                raw_numbers,
            )
        })?;
        if order != Ordering::Equal {
            return Ok(order);
        }
    }
    Ok(left.len().cmp(&right.len()))
}

fn compare_json_extension_at_paths(
    left: &Value,
    right: &Value,
    left_path: &[JsonPathSegment],
    right_path: &[JsonPathSegment],
    raw_numbers: &RawJsonNumbers,
) -> Result<Ordering, JsonError> {
    let left = serialize_canonical_json_value_at_path(left, raw_numbers, left_path, None)?;
    let right = serialize_canonical_json_value_at_path(right, raw_numbers, right_path, None)?;
    Ok(left.cmp(&right))
}

fn compare_json_envelopes(
    left: &Value,
    right: &Value,
    left_path: &[JsonPathSegment],
    right_path: &[JsonPathSegment],
    raw_numbers: &RawJsonNumbers,
) -> Result<Ordering, JsonError> {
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
        compare_json_context(
            json_field(left, "context")?,
            json_field(right, "context")?,
            &finding_component_path(left_path, &["context"]),
            &finding_component_path(right_path, &["context"]),
            raw_numbers,
        )
    })?;
    order = compare_then(order, || {
        compare_future_envelope_values(left, right, left_path, right_path, raw_numbers)
    })?;
    Ok(order)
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

fn compare_json_context(
    left: &Value,
    right: &Value,
    left_path: &[JsonPathSegment],
    right_path: &[JsonPathSegment],
    raw_numbers: &RawJsonNumbers,
) -> Result<Ordering, JsonError> {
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
        let scope_order =
            compare_json_scopes(json_field(left, "scope")?, json_field(right, "scope")?)?;
        let left_scope_path = finding_component_path(left_path, &["scope"]);
        let right_scope_path = finding_component_path(right_path, &["scope"]);
        let scope_order = compare_then(scope_order, || {
            compare_json_extension_at_paths(
                json_field(left, "scope")?,
                json_field(right, "scope")?,
                &left_scope_path,
                &right_scope_path,
                raw_numbers,
            )
        })?;
        compare_then(scope_order, || {
            compare_json_extension_at_paths(left, right, left_path, right_path, raw_numbers)
        })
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

fn compare_future_envelope_values(
    left: &Value,
    right: &Value,
    left_path: &[JsonPathSegment],
    right_path: &[JsonPathSegment],
    raw_numbers: &RawJsonNumbers,
) -> Result<Ordering, JsonError> {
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
    let left_basis = json_field(left, "amount_basis")?;
    let right_basis = json_field(right, "amount_basis")?;
    let left_basis_path = finding_component_path(left_path, &["amount_basis"]);
    let right_basis_path = finding_component_path(right_path, &["amount_basis"]);
    let basis_order = compare_then(order, || {
        compare_unknown_text(
            left_basis,
            right_basis,
            "state",
            json_basis_rank(left_basis)?,
            json_basis_rank(right_basis)?,
            5,
        )
    })?;
    compare_then(basis_order, || {
        compare_json_extension_at_paths(
            left_basis,
            right_basis,
            &left_basis_path,
            &right_basis_path,
            raw_numbers,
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
    let coverage_indexes = validate_coverage_rows(resources, scopes, explanations, source_links)?;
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
        finding_coverage_is_complete(finding, &coverage_indexes, status_is_complete)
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
    indexes: &CoverageIndexes<'_>,
    require_observed: bool,
) -> bool {
    let Some(source) = finding.get("evidence_source").and_then(json_bytes) else {
        return false;
    };
    let Some(subject) = finding.get("subject_key").and_then(json_bytes) else {
        return false;
    };
    let key = match finding.get("resource") {
        Some(value) => match parse_resource_key(value) {
            Ok(key) => key,
            Err(_) => return false,
        },
        None => match indexes
            .finding_links
            .get(&(source.clone(), subject.clone()))
        {
            Some((key, false)) => key.clone(),
            _ => return false,
        },
    };
    let Some(resource) = indexes.resources.get(&key).copied() else {
        return false;
    };
    let Some(resource_key) = resource.get("resource") else {
        return false;
    };
    if subject != key.id.as_str().as_bytes()
        || !finding_resource_account_matches(finding, resource_key)
        || !indexes
            .source_links
            .contains(&(key.clone(), source.clone()))
    {
        return false;
    }
    resource
        .get("evidence_source")
        .and_then(json_bytes)
        .as_ref()
        == Some(&source)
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

type SourceLinkIndex = HashSet<(ResourceKey, Vec<u8>)>;
type FindingLinkIndex = HashMap<(Vec<u8>, Vec<u8>), (ResourceKey, bool)>;

struct CoverageIndexes<'a> {
    resources: HashMap<ResourceKey, &'a Value>,
    source_links: SourceLinkIndex,
    finding_links: FindingLinkIndex,
}

fn json_bytes(value: &Value) -> Option<Vec<u8>> {
    value
        .as_array()?
        .iter()
        .map(|byte| u8::try_from(byte.as_u64()?).ok())
        .collect()
}

fn validate_coverage_rows<'a>(
    resources: &'a [Value],
    scopes: &[Value],
    explanations: &[Value],
    source_links: &[Value],
) -> Result<CoverageIndexes<'a>, JsonError> {
    let resource_index = index_resources(resources)?;
    let (source_index, finding_links) = index_source_links(source_links)?;
    validate_resource_links(&resource_index, &source_index)?;
    let incomplete_scopes = validate_scope_parents(scopes, &resource_index, &source_index)?;
    validate_scope_explanations(&incomplete_scopes, explanations)?;
    Ok(CoverageIndexes {
        resources: resource_index,
        source_links: source_index,
        finding_links,
    })
}

fn index_resources(resources: &[Value]) -> Result<HashMap<ResourceKey, &Value>, JsonError> {
    let mut index = HashMap::with_capacity(resources.len());
    for resource in resources {
        let value = resource
            .get("resource")
            .ok_or(JsonError::InvalidField("resource"))?;
        let key = parse_resource_key(value)?;
        if index.insert(key, resource).is_some() {
            return Err(JsonError::InvalidField("resources"));
        }
    }
    Ok(index)
}

fn index_source_links(
    source_links: &[Value],
) -> Result<(SourceLinkIndex, FindingLinkIndex), JsonError> {
    let mut pairs = HashSet::with_capacity(source_links.len());
    let mut finding_links = HashMap::with_capacity(source_links.len());
    for link in source_links {
        let key = parse_resource_key(
            link.get("resource")
                .ok_or(JsonError::InvalidField("resource"))?,
        )?;
        let source = link
            .get("evidence_source")
            .and_then(json_bytes)
            .ok_or(JsonError::InvalidField("evidence_source"))?;
        if !pairs.insert((key.clone(), source.clone())) {
            return Err(JsonError::InvalidField("source_links"));
        }
        let finding_key = (source, key.id.as_str().as_bytes().to_vec());
        match finding_links.entry(finding_key) {
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert((key, false));
            }
            std::collections::hash_map::Entry::Occupied(mut entry) => {
                entry.get_mut().1 = true;
            }
        }
    }
    Ok((pairs, finding_links))
}

fn validate_resource_links(
    resources: &HashMap<ResourceKey, &Value>,
    source_links: &HashSet<(ResourceKey, Vec<u8>)>,
) -> Result<(), JsonError> {
    for (key, resource) in resources {
        let source = resource
            .get("evidence_source")
            .and_then(json_bytes)
            .ok_or(JsonError::InvalidField("evidence_source"))?;
        if !source_links.contains(&(key.clone(), source)) {
            return Err(JsonError::InvalidField("source_links"));
        }
    }
    Ok(())
}

fn validate_scope_parents<'a>(
    scopes: &'a [Value],
    resources: &HashMap<ResourceKey, &Value>,
    source_links: &HashSet<(ResourceKey, Vec<u8>)>,
) -> Result<Vec<&'a Value>, JsonError> {
    let mut unique = HashSet::with_capacity(scopes.len());
    let mut incomplete = Vec::new();
    for scope in scopes {
        let scope_key =
            parse_scope_key(scope.get("scope").ok_or(JsonError::InvalidField("scope"))?)?;
        if !unique.insert(scope_key.clone()) {
            return Err(JsonError::InvalidField("scopes"));
        }
        if !scope_is_complete(scope) {
            incomplete.push(scope);
        }
        validate_scope_parent(scope, &scope_key, resources, source_links)?;
    }
    Ok(incomplete)
}

fn validate_scope_parent(
    scope: &Value,
    key: &ScopeKey,
    resources: &HashMap<ResourceKey, &Value>,
    source_links: &HashSet<(ResourceKey, Vec<u8>)>,
) -> Result<(), JsonError> {
    let Some(parent) = key.parent() else {
        return Ok(());
    };
    if !resources.contains_key(parent) {
        return Err(JsonError::InvalidField("resources"));
    }
    let source = scope
        .get("evidence_source")
        .and_then(json_bytes)
        .ok_or(JsonError::InvalidField("evidence_source"))?;
    if source_links.contains(&(parent.clone(), source)) {
        Ok(())
    } else {
        Err(JsonError::InvalidField("source_links"))
    }
}

fn validate_scope_explanations(scopes: &[&Value], explanations: &[Value]) -> Result<(), JsonError> {
    let mut expected = HashSet::with_capacity(explanations.len());
    for scope in scopes {
        let key = parse_scope_key(scope.get("scope").ok_or(JsonError::InvalidField("scope"))?)?;
        let outcome = scope
            .get("outcome")
            .and_then(Value::as_str)
            .ok_or(JsonError::InvalidField("outcome"))?
            .to_owned();
        let source = scope
            .get("evidence_source")
            .and_then(json_bytes)
            .ok_or(JsonError::InvalidField("evidence_source"))?;
        if !expected.insert((key, outcome, source)) {
            return Err(JsonError::InvalidField("scopes"));
        }
    }
    for explanation in explanations {
        let key = parse_scope_key(
            explanation
                .get("scope")
                .ok_or(JsonError::InvalidField("scope"))?,
        )?;
        let outcome = explanation
            .get("outcome")
            .and_then(Value::as_str)
            .ok_or(JsonError::InvalidField("outcome"))?
            .to_owned();
        let source = explanation
            .get("evidence_source")
            .and_then(json_bytes)
            .ok_or(JsonError::InvalidField("evidence_source"))?;
        if !expected.remove(&(key, outcome, source)) {
            return Err(JsonError::InvalidField("explanations"));
        }
    }
    if expected.is_empty() {
        Ok(())
    } else {
        Err(JsonError::InvalidField("explanations"))
    }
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
    let value = coverage.get(field).ok_or(JsonError::InvalidField(field))?;
    if value.is_null() {
        return Ok(None);
    }
    let value = value.as_object().ok_or(JsonError::InvalidField(field))?;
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
    let value = coverage.get(field).ok_or(JsonError::InvalidField(field))?;
    if value.is_null() {
        return Ok(None);
    }
    let value = value.as_object().ok_or(JsonError::InvalidField(field))?;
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
    parse_scope_key(value).map(|_| ())
}

fn parse_scope_key(value: &Value) -> Result<ScopeKey, JsonError> {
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
    Ok(scope)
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
    let value = object.get(field).ok_or(JsonError::InvalidField(field))?;
    if value.is_null() {
        return Ok(());
    }
    let value = value.as_object().ok_or(JsonError::InvalidField(field))?;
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
    let value = object.get(field).ok_or(JsonError::InvalidField(field))?;
    if value.is_null() {
        return Ok(());
    }
    let value = value.as_object().ok_or(JsonError::InvalidField(field))?;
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
        ResourceDenominator::Unknown => Value::Null,
    }
}

fn scope_denominator(value: ScopeDenominator) -> Value {
    match value {
        ScopeDenominator::Known { expected } => json!({
            "state": "known",
            "expected": expected,
        }),
        ScopeDenominator::Unknown => Value::Null,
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
