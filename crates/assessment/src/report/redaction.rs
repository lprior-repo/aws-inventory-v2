use inventory_core::inventory::{AccountId, ResourceId, ResourceKey};
use serde_json::Value;

use crate::evidence::view::{AssessmentView, FindingView, MAX_RESOURCE_COVERAGE, MAX_SECTIONS};

use super::json::{MAX_ASSESSMENT_JSON_BYTES, encode};

mod decision;

pub use self::decision::{AppliedCategoryIter, AppliedRedactions, RedactionCategory};

pub const MAX_CONFIGURED_IDENTIFIERS: usize = 256;
pub const MAX_CONTACT_BYTES: usize = 1024;
pub const MAX_OWNER_BINDINGS_PER_RESOURCE: usize = 32;
pub const MAX_OWNER_BINDING_ROWS: usize = 65_536;
const MAX_REPORT_RESOURCE_ROWS: usize = MAX_RESOURCE_COVERAGE * MAX_SECTIONS;
const MAX_REPORT_FINDING_ROWS: usize = crate::evidence::view::MAX_FINDINGS * MAX_SECTIONS * 2;
const MAX_OWNER_TEXT_BYTES: usize = 1024;
const FIXED_REPORT_CODES: &[&str] = &[
    "empty",
    "reported",
    "unknown",
    "complete",
    "partial",
    "unavailable",
    "known",
    "available",
    "redacted",
    "absent",
    "known_zero",
    "gross",
    "incremental",
    "fresh",
    "stale",
    "no_coverage",
    "unreadable",
    "uncertain",
    "eligible",
    "default_resource",
    "inaccessible",
    "unsupported",
    "failed",
    "unobserved",
    "field_absent",
    "partial_coverage",
    "stale_window",
    "source_unreadable",
    "rule_version_mismatch",
    "suppression_expired",
    "none",
    "assess",
    "refresh",
    "collect_missing",
    "restore_access",
    "review_rule",
    "review_suppression",
    "review_eligibility",
    "resolve_scope",
];

fn fixed_code_field(field: &str) -> bool {
    matches!(
        field,
        "coverage_state"
            | "coverage"
            | "status"
            | "state"
            | "eligibility"
            | "outcome"
            | "reason"
            | "next_action"
    )
}

fn fixed_code_value(value: &str) -> bool {
    FIXED_REPORT_CODES.contains(&value)
}

const REDACTED: &str = "[redacted]";
const ALLOWED_FIELDS: &[&str] = &[
    "schema_version",
    "coverage_state",
    "is_green",
    "has_rejected_sections",
    "sections",
    "historical_sections",
    "coverage",
    "coverage_complete",
    "status",
    "findings",
    "id",
    "observed_at_ms",
    "source_links",
    "explanations",
    "complete_scopes",
    "default_resources",
    "eligible_resources",
    "expected_scopes",
    "partial_scopes",
    "resources",
    "scopes",
    "unavailable_scopes",
    "unknown_resources",
    "unknown_scopes",
    "state",
    "eligible",
    "observed",
    "expected",
    "resource",
    "eligibility",
    "scope",
    "outcome",
    "explanation",
    "rank",
    "rule_id",
    "rule_version",
    "subject_key",
    "stable_id",
    "evidence_reference",
    "period",
    "envelope",
    "provenance",
    "evidence_source",
    "report_local_id",
    "reason",
    "next_action",
    "confidence_permille",
    "amount_basis",
    "usd_micros",
    "account",
    "region",
    "kind",
    "service",
    "operation",
    "parent",
    "source",
    "context",
    "branch",
    "observation",
];
const REDACTED_BYTES: &[u8] = b"[redacted]";

#[derive(Clone, Copy, Debug)]
pub struct RedactionPolicy<'a> {
    accounts: &'a [AccountId],
    resources: &'a [ResourceId],
    contacts: &'a [&'a str],
    remove_coverage: bool,
    remove_finding_severity: bool,
    cost_consent: bool,
}

impl<'a> RedactionPolicy<'a> {
    pub const fn new(
        accounts: &'a [AccountId],
        resources: &'a [ResourceId],
        contacts: &'a [&'a str],
    ) -> Self {
        Self {
            accounts,
            resources,
            contacts,
            remove_coverage: false,
            remove_finding_severity: false,
            cost_consent: false,
        }
    }

    pub const fn without_coverage(mut self) -> Self {
        self.remove_coverage = true;
        self
    }

    pub const fn without_finding_severity(mut self) -> Self {
        self.remove_finding_severity = true;
        self
    }

    pub const fn with_cost_consent(mut self) -> Self {
        self.cost_consent = true;
        self
    }

    pub const fn cost_consent(&self) -> bool {
        self.cost_consent
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PolicyError {
    #[error("redaction policy cannot remove report coverage")]
    CoverageRemovalForbidden,
    #[error("redaction policy cannot remove finding severity")]
    FindingSeverityRemovalForbidden,
    #[error("redaction policy contains too many configured values")]
    TooManyConfiguredValues,
    #[error("configured contact value is empty, too long, or contains a control character")]
    InvalidContact,
    #[error("configured value conflicts with a fixed report code or section identity")]
    ConflictsWithReportState,
    #[error("configured owner text is empty or contains a control character")]
    InvalidOwnerText,
}

#[derive(Debug, thiserror::Error)]
pub enum RedactionError {
    #[error("invalid share redaction policy: {0}")]
    InvalidPolicy(#[from] PolicyError),
    #[error("assessment report could not be encoded for sharing")]
    ReportEncoding,
    #[error("share-safe report exceeds the supported size limit")]
    ReportTooLarge,
    #[error("owner bindings do not cover every typed resource row")]
    OwnerBindingMissing,
    #[error("owner bindings contain a duplicate typed owner assignment")]
    OwnerBindingDuplicate,
    #[error("owner bindings include a resource outside this report")]
    OwnerBindingUnmatched,
    #[error("owner bindings exceed the supported resource row limit")]
    OwnerBindingLimit,
    #[error("owner text exceeds the supported byte limit")]
    OwnerTextTooLarge,
    #[error("inventory coverage contains a duplicate typed resource key")]
    InventoryResourceDuplicate,
    #[error("finding bindings exceed the supported report finding row limit")]
    FindingBindingLimit,
}

#[derive(Debug, PartialEq)]
pub struct ShareSafeReport<'a> {
    json: String,
    applied: AppliedRedactions,
    safe_view: Value,
    cost_consent: bool,
    owner_bindings: Vec<Vec<OwnerBinding>>,
    finding_bindings: Vec<FindingView<'a>>,
    unique_finding_bindings: Vec<bool>,
}

impl<'a> ShareSafeReport<'a> {
    fn new(
        json: String,
        applied: AppliedRedactions,
        safe_view: Value,
        cost_consent: bool,
        owner_bindings: Vec<Vec<OwnerBinding>>,
        finding_bindings: Vec<FindingView<'a>>,
        unique_finding_bindings: Vec<bool>,
    ) -> Self {
        Self {
            json,
            applied,
            safe_view,
            cost_consent,
            owner_bindings,
            finding_bindings,
            unique_finding_bindings,
        }
    }

    pub fn json(&self) -> &str {
        &self.json
    }

    pub fn applied_redactions(&self) -> AppliedRedactions {
        self.applied
    }

    pub const fn cost_consent(&self) -> bool {
        self.cost_consent
    }

    pub fn safe_view(&self) -> &Value {
        &self.safe_view
    }

    pub fn resources(&self) -> SafeResourceIter<'_, '_> {
        SafeResourceIter::new(&self.safe_view, None, &self.owner_bindings)
    }

    pub fn inventory_resources(&self) -> SafeResourceIter<'_, '_> {
        self.resources_for_section("inventory")
    }

    pub fn findings(&self) -> SafeFindingIter<'_> {
        SafeFindingIter::new(&self.safe_view)
    }

    pub fn resources_for_section<'report, 'filter>(
        &'report self,
        section_id: &'filter str,
    ) -> SafeResourceIter<'report, 'filter> {
        SafeResourceIter::new(&self.safe_view, Some(section_id), &self.owner_bindings)
    }

    pub fn sections(&self) -> SafeSectionIter<'_> {
        SafeSectionIter::new(&self.safe_view)
    }

    pub fn finding_matches(
        &self,
        report_local_id: u32,
        finding: &crate::evidence::fact::Finding,
        resource: &ResourceKey,
        rank: u32,
    ) -> bool {
        let Ok(index) = usize::try_from(report_local_id) else {
            return false;
        };
        let Some(binding) = self.finding_bindings.get(index) else {
            return false;
        };
        self.unique_finding_bindings.get(index).copied() == Some(true)
            && binding.finding() == finding
            && binding.resource() == resource
            && binding.rank() == rank
    }

    pub fn coverage_state(&self) -> Option<&str> {
        self.safe_view.get("coverage_state").and_then(safe_string)
    }

    pub fn into_parts(self) -> (String, AppliedRedactions) {
        (self.json, self.applied)
    }

    pub fn into_safe_parts(self) -> (Value, AppliedRedactions) {
        (self.safe_view, self.applied)
    }
}

pub fn share_view<'a>(
    view: &AssessmentView<'a>,
    policy: &RedactionPolicy<'_>,
) -> Result<ShareSafeReport<'a>, RedactionError> {
    share_view_inner(view, policy, None)
}

pub fn share_view_with_ownership<'a>(
    view: &AssessmentView<'a>,
    policy: &RedactionPolicy<'_>,
    bindings: &[(&ResourceKey, Option<&str>)],
) -> Result<ShareSafeReport<'a>, RedactionError> {
    share_view_inner(view, policy, Some(bindings))
}

pub fn share_view_json(
    view: &AssessmentView<'_>,
    policy: &RedactionPolicy<'_>,
) -> Result<(String, AppliedRedactions), RedactionError> {
    share_view(view, policy).map(ShareSafeReport::into_parts)
}

fn assign_report_local_ids(
    report: &mut Value,
    bindings: &[FindingView<'_>],
) -> Result<(), RedactionError> {
    let mut ordinal = 0usize;
    for section_key in ["sections", "historical_sections"] {
        let Some(sections) = report.get_mut(section_key).and_then(Value::as_array_mut) else {
            continue;
        };
        for section in sections {
            let Some(findings) = section.get_mut("findings").and_then(Value::as_array_mut) else {
                continue;
            };
            for finding in findings {
                bindings
                    .get(ordinal)
                    .ok_or(RedactionError::ReportEncoding)?;
                let local_id =
                    u32::try_from(ordinal).map_err(|_| RedactionError::FindingBindingLimit)?;
                let object = finding
                    .as_object_mut()
                    .ok_or(RedactionError::ReportEncoding)?;
                object.insert("report_local_id".to_owned(), Value::from(local_id));
                object.remove("stable_id");
                let provenance = object
                    .get_mut("provenance")
                    .and_then(Value::as_array_mut)
                    .ok_or(RedactionError::ReportEncoding)?;
                for item in provenance {
                    let object = item.as_object_mut().ok_or(RedactionError::ReportEncoding)?;
                    object.insert("report_local_id".to_owned(), Value::from(local_id));
                    object.remove("evidence_reference");
                }
                ordinal = ordinal
                    .checked_add(1)
                    .ok_or(RedactionError::FindingBindingLimit)?;
            }
        }
    }
    if ordinal == bindings.len() {
        Ok(())
    } else {
        Err(RedactionError::ReportEncoding)
    }
}

fn unique_finding_bindings(bindings: &[FindingView<'_>]) -> Result<Vec<bool>, RedactionError> {
    let mut identities = Vec::new();
    identities
        .try_reserve(bindings.len())
        .map_err(|_| RedactionError::ReportTooLarge)?;
    for (ordinal, binding) in bindings.iter().enumerate() {
        identities.push((
            binding.finding().stable_id(),
            binding.finding().period(),
            binding.resource(),
            binding.rank(),
            ordinal,
        ));
    }
    identities.sort_unstable();
    let mut unique = Vec::new();
    unique
        .try_reserve(bindings.len())
        .map_err(|_| RedactionError::ReportTooLarge)?;
    unique.resize(bindings.len(), true);
    let mut start = 0;
    while start < identities.len() {
        let identity = identities
            .get(start)
            .ok_or(RedactionError::ReportEncoding)?;
        let mut end = start
            .checked_add(1)
            .ok_or(RedactionError::FindingBindingLimit)?;
        while identities.get(end).is_some_and(|candidate| {
            candidate.0 == identity.0
                && candidate.1 == identity.1
                && candidate.2 == identity.2
                && candidate.3 == identity.3
        }) {
            end = end
                .checked_add(1)
                .ok_or(RedactionError::FindingBindingLimit)?;
        }
        let duplicates = identities
            .get(start..end)
            .ok_or(RedactionError::ReportEncoding)?;
        for (left_index, left) in duplicates.iter().enumerate() {
            let right_start = left_index
                .checked_add(1)
                .ok_or(RedactionError::FindingBindingLimit)?;
            for right in duplicates.iter().skip(right_start) {
                let left_binding = bindings.get(left.4).ok_or(RedactionError::ReportEncoding)?;
                let right_binding = bindings
                    .get(right.4)
                    .ok_or(RedactionError::ReportEncoding)?;
                if left_binding.finding() == right_binding.finding() {
                    *unique
                        .get_mut(left.4)
                        .ok_or(RedactionError::ReportEncoding)? = false;
                    *unique
                        .get_mut(right.4)
                        .ok_or(RedactionError::ReportEncoding)? = false;
                }
            }
        }
        start = end;
    }
    Ok(unique)
}

fn collect_finding_bindings<'data>(
    view: &AssessmentView<'data>,
) -> Result<Vec<FindingView<'data>>, RedactionError> {
    let sections = view.sections().iter().chain(view.historical_sections());
    let count = sections
        .clone()
        .try_fold(0usize, |count, section| {
            count
                .checked_add(section.findings().len())
                .filter(|next| *next <= MAX_REPORT_FINDING_ROWS)
        })
        .ok_or(RedactionError::FindingBindingLimit)?;
    let mut output = Vec::new();
    output
        .try_reserve(count)
        .map_err(|_| RedactionError::ReportTooLarge)?;
    for section in sections {
        output.extend(section.findings().iter().copied());
    }
    Ok(output)
}
fn collect_owner_bindings(
    view: &AssessmentView<'_>,
    bindings: &[(&ResourceKey, Option<&str>)],
    policy: &RedactionPolicy<'_>,
    tracker: &mut RedactionTracker<'_>,
) -> Result<Vec<Vec<OwnerBinding>>, RedactionError> {
    if bindings.len() > MAX_OWNER_BINDING_ROWS {
        return Err(RedactionError::OwnerBindingLimit);
    }
    if bindings
        .iter()
        .any(|(_, owner)| owner.is_some_and(|owner| owner.len() > MAX_OWNER_TEXT_BYTES))
    {
        return Err(RedactionError::OwnerTextTooLarge);
    }
    let mut inventory_keys = Vec::new();
    let row_count = view
        .sections()
        .iter()
        .try_fold(0usize, |count, section| {
            count
                .checked_add(section.resource_coverage().len())
                .filter(|next| *next <= MAX_REPORT_RESOURCE_ROWS)
        })
        .ok_or(RedactionError::OwnerBindingLimit)?;
    inventory_keys
        .try_reserve(row_count)
        .map_err(|_| RedactionError::ReportTooLarge)?;
    inventory_keys.extend(
        view.sections()
            .iter()
            .filter(|section| section.id() == "inventory")
            .flat_map(|section| section.resource_coverage())
            .map(|row| row.resource()),
    );
    inventory_keys.sort_unstable();
    if inventory_keys
        .windows(2)
        .any(|pair| pair.first() == pair.get(1))
    {
        return Err(RedactionError::InventoryResourceDuplicate);
    }
    if bindings
        .iter()
        .any(|(key, _)| inventory_keys.binary_search(key).is_err())
    {
        return Err(RedactionError::OwnerBindingUnmatched);
    }
    let mut ordered = Vec::new();
    ordered
        .try_reserve(bindings.len())
        .map_err(|_| RedactionError::ReportTooLarge)?;
    ordered.extend(bindings.iter().map(|(resource, owner)| OwnerInput {
        resource,
        owner: *owner,
    }));
    ordered.sort_unstable_by(|left, right| {
        left.resource
            .cmp(right.resource)
            .then_with(|| left.owner.cmp(&right.owner))
    });
    if ordered.windows(2).any(|pair| {
        pair.first().zip(pair.get(1)).is_some_and(|(left, right)| {
            left.resource == right.resource && left.owner == right.owner
        })
    }) {
        return Err(RedactionError::OwnerBindingDuplicate);
    }
    if ordered
        .iter()
        .any(|input| inventory_keys.binary_search(&input.resource).is_err())
    {
        return Err(RedactionError::OwnerBindingUnmatched);
    }
    let mut group_start = 0;
    while group_start < ordered.len() {
        let resource = ordered
            .get(group_start)
            .ok_or(RedactionError::OwnerBindingUnmatched)?
            .resource;
        let group_len = ordered
            .get(group_start..)
            .ok_or(RedactionError::OwnerBindingUnmatched)?
            .partition_point(|input| input.resource == resource);
        if group_len > MAX_OWNER_BINDINGS_PER_RESOURCE {
            return Err(RedactionError::OwnerBindingLimit);
        }
        group_start = group_start
            .checked_add(group_len)
            .ok_or(RedactionError::OwnerBindingLimit)?;
    }
    let mut output = Vec::new();
    output
        .try_reserve(
            MAX_REPORT_RESOURCE_ROWS.min(
                view.sections()
                    .iter()
                    .map(|section| section.resource_coverage().len())
                    .sum(),
            ),
        )
        .map_err(|_| RedactionError::ReportTooLarge)?;
    for section in view.sections() {
        if section.id() != "inventory" {
            output.extend(section.resource_coverage().iter().map(|_| Vec::new()));
            continue;
        }
        for row in section.resource_coverage() {
            let group = {
                let start = ordered.partition_point(|input| input.resource < row.resource());
                let candidates = ordered.get(start..).unwrap_or(&[]);
                let count = candidates.partition_point(|input| input.resource == row.resource());
                let matches = candidates.get(..count).unwrap_or(&[]);
                if matches.is_empty() {
                    return Err(RedactionError::OwnerBindingMissing);
                }
                matches
            };
            if group.is_empty() {
                output.push(Vec::new());
                continue;
            }
            if group.len() > MAX_OWNER_BINDINGS_PER_RESOURCE {
                return Err(RedactionError::OwnerBindingLimit);
            }
            let mut safe_group = Vec::new();
            safe_group
                .try_reserve(group.len())
                .map_err(|_| RedactionError::ReportTooLarge)?;
            for input in group {
                let Some(owner) = input.owner else {
                    safe_group.push(OwnerBinding {
                        resolved: false,
                        owner: None,
                    });
                    continue;
                };
                let mut sanitized = String::new();
                sanitized
                    .try_reserve(owner.len())
                    .map_err(|_| RedactionError::ReportTooLarge)?;
                sanitized.push_str(owner);
                let had_sensitive_value = matching_categories(owner.as_bytes(), policy) != 0;
                redact_text(&mut sanitized, policy, tracker)?;
                safe_group.push(OwnerBinding {
                    resolved: true,
                    owner: (!had_sensitive_value
                        && !owner.chars().any(char::is_control)
                        && !owner.is_empty()
                        && row.observed()
                        && row.eligibility() != crate::evidence::fact::Eligibility::Unknown)
                        .then_some(sanitized),
                });
            }
            output.push(safe_group);
        }
    }
    Ok(output)
}

struct OwnerInput<'a> {
    resource: &'a ResourceKey,
    owner: Option<&'a str>,
}

fn share_view_inner<'a>(
    view: &AssessmentView<'a>,
    policy: &RedactionPolicy<'_>,
    bindings: Option<&[(&ResourceKey, Option<&str>)]>,
) -> Result<ShareSafeReport<'a>, RedactionError> {
    validate_policy(view, policy)?;
    let encoded = encode(view).map_err(|_| RedactionError::ReportEncoding)?;
    let mut value: Value =
        serde_json::from_str(&encoded).map_err(|_| RedactionError::ReportEncoding)?;
    let mut tracker = RedactionTracker::new(policy);
    let owner_bindings = match bindings {
        Some(bindings) => collect_owner_bindings(view, bindings, policy, &mut tracker)?,
        None => Vec::new(),
    };
    let finding_bindings = collect_finding_bindings(view)?;
    let unique_finding_bindings = unique_finding_bindings(&finding_bindings)?;
    redact_tree(&mut value, policy, &mut tracker)?;
    if tracker.mask != 0 {
        assign_report_local_ids(&mut value, &finding_bindings)?;
    }
    let json = serde_json::to_string(&value).map_err(|_| RedactionError::ReportEncoding)?;
    if json.len() > MAX_ASSESSMENT_JSON_BYTES {
        return Err(RedactionError::ReportTooLarge);
    }
    verify_no_configured_values(&value, policy)?;
    Ok(ShareSafeReport::new(
        json,
        tracker.applied(),
        value,
        policy.cost_consent,
        owner_bindings,
        finding_bindings,
        unique_finding_bindings,
    ))
}

fn verify_no_configured_values(
    report: &Value,
    policy: &RedactionPolicy<'_>,
) -> Result<(), RedactionError> {
    if value_sensitive_categories(report, policy)? == 0 {
        Ok(())
    } else {
        Err(RedactionError::ReportEncoding)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SafeResourceRow<'a> {
    row: &'a Value,
    section: &'a Value,
    owner_bindings: &'a [OwnerBinding],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SafeOwnerBinding<'a> {
    resolved: bool,
    owner: Option<&'a str>,
}

impl<'a> SafeOwnerBinding<'a> {
    pub const fn resolved(self) -> bool {
        self.resolved
    }

    pub const fn owner(self) -> Option<&'a str> {
        self.owner
    }
}
#[derive(Debug, PartialEq, Eq)]
struct OwnerBinding {
    resolved: bool,
    owner: Option<String>,
}

impl<'a> SafeResourceRow<'a> {
    pub fn section_id(&self) -> Option<&str> {
        safe_string(self.section.get("id")?)
    }

    pub fn account(&self) -> Option<&'a str> {
        safe_string(self.row.get("resource")?.get("account")?)
    }

    pub fn region(&self) -> Option<&'a str> {
        safe_string(self.row.get("resource")?.get("region")?)
    }

    pub fn resource_type(&self) -> Option<&'a str> {
        safe_string(self.row.get("resource")?.get("kind")?)
    }

    pub fn resource_id(&self) -> Option<&'a str> {
        safe_string(self.row.get("resource")?.get("id")?)
    }

    pub fn eligibility(&self) -> Option<&str> {
        self.row.get("eligibility")?.as_str()
    }

    pub fn observed(&self) -> Option<bool> {
        self.row.get("observed")?.as_bool()
    }

    pub fn evidence_available(&self) -> bool {
        let Some(source) = self.row.get("evidence_source") else {
            return false;
        };
        source.get("state").and_then(Value::as_str) == Some("available")
            || source.as_array().is_some_and(|bytes| !bytes.is_empty())
    }

    pub fn risk_score(&self) -> Option<u64> {
        None
    }

    pub fn section_status(&self) -> Option<&str> {
        safe_string(self.section.get("status")?)
    }

    pub fn coverage_status(&self) -> Option<&str> {
        self.section
            .get("coverage_complete")?
            .as_bool()
            .map(|complete| if complete { "complete" } else { "incomplete" })
    }

    pub fn ownership_bindings(&self) -> impl Iterator<Item = SafeOwnerBinding<'_>> + '_ {
        self.owner_bindings.iter().map(|binding| SafeOwnerBinding {
            resolved: binding.resolved,
            owner: binding.owner.as_deref(),
        })
    }
}

pub struct SafeResourceIter<'a, 'filter> {
    sections: &'a [Value],
    section_filter: Option<&'filter str>,
    section_index: usize,
    row_index: usize,
    binding_index: usize,
    owner_bindings: &'a [Vec<OwnerBinding>],
}

impl<'a, 'filter> SafeResourceIter<'a, 'filter> {
    fn new(
        report: &'a Value,
        section_filter: Option<&'filter str>,
        owner_bindings: &'a [Vec<OwnerBinding>],
    ) -> Self {
        Self {
            sections: report
                .get("sections")
                .and_then(Value::as_array)
                .map_or(&[], Vec::as_slice),
            section_filter,
            section_index: 0,
            row_index: 0,
            binding_index: 0,
            owner_bindings,
        }
    }
}

impl<'a, 'filter> Iterator for SafeResourceIter<'a, 'filter> {
    type Item = SafeResourceRow<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let section = self.sections.get(self.section_index)?;
            let matches_filter = self
                .section_filter
                .is_none_or(|filter| section.get("id").and_then(Value::as_str) == Some(filter));
            let rows = section
                .get("coverage")
                .and_then(|coverage| coverage.get("resources"))
                .and_then(Value::as_array);
            if let Some(row) = rows.and_then(|rows| rows.get(self.row_index)) {
                self.row_index = self.row_index.checked_add(1)?;
                let binding_index = self.binding_index;
                self.binding_index = self.binding_index.checked_add(1)?;
                if matches_filter {
                    return Some(SafeResourceRow {
                        row,
                        section,
                        owner_bindings: self
                            .owner_bindings
                            .get(binding_index)
                            .map_or(&[], Vec::as_slice),
                    });
                }
                continue;
            }
            self.section_index = self.section_index.checked_add(1)?;
            self.row_index = 0;
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SafeSectionStatus<'a> {
    section: &'a Value,
}

impl SafeSectionStatus<'_> {
    pub fn id(&self) -> Option<&str> {
        safe_string(self.section.get("id")?)
    }

    pub fn status(&self) -> Option<&str> {
        safe_string(self.section.get("status")?)
    }

    pub fn coverage_complete(&self) -> Option<bool> {
        self.section.get("coverage_complete")?.as_bool()
    }
}

pub struct SafeSectionIter<'a> {
    sections: &'a [Value],
    index: usize,
}

impl<'a> SafeSectionIter<'a> {
    fn new(report: &'a Value) -> Self {
        Self {
            sections: report
                .get("sections")
                .and_then(Value::as_array)
                .map_or(&[], Vec::as_slice),
            index: 0,
        }
    }
}

impl<'a> Iterator for SafeSectionIter<'a> {
    type Item = SafeSectionStatus<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let section = self.sections.get(self.index)?;
        self.index = self.index.saturating_add(1);
        Some(SafeSectionStatus { section })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SafeFindingRow<'a> {
    finding: &'a Value,
}

impl<'a> SafeFindingRow<'a> {
    pub fn report_local_id(&self) -> Option<u32> {
        self.finding
            .get("report_local_id")
            .and_then(Value::as_u64)
            .and_then(|id| u32::try_from(id).ok())
    }

    pub fn rank(&self) -> Option<u32> {
        self.finding
            .get("rank")?
            .as_u64()
            .and_then(|rank| u32::try_from(rank).ok())
    }

    pub fn account(&self) -> Option<&'a str> {
        safe_string(self.finding.get("resource")?.get("account")?)
    }

    pub fn region(&self) -> Option<&'a str> {
        safe_string(self.finding.get("resource")?.get("region")?)
    }

    pub fn resource_type(&self) -> Option<&'a str> {
        safe_string(self.finding.get("resource")?.get("kind")?)
    }

    pub fn resource_id(&self) -> Option<&'a str> {
        safe_string(self.finding.get("resource")?.get("id")?)
    }

    pub fn period(&self) -> Option<u64> {
        self.finding.get("period")?.as_u64()
    }

    pub fn rule_id(&self) -> Option<&Value> {
        self.finding.get("rule_id")
    }

    pub fn resource_matches(&self, expected: &ResourceKey) -> bool {
        self.account() == Some(expected.account.as_str())
            && self.region() == Some(expected.region.as_str())
            && self.resource_type() == Some(expected.kind.as_str())
            && self.resource_id() == Some(expected.id.as_str())
    }

    pub fn amount_basis(&self) -> Option<&'a str> {
        self.finding
            .get("envelope")?
            .get("amount_basis")?
            .get("state")?
            .as_str()
    }

    pub fn amount_micros(&self) -> Option<u64> {
        self.finding
            .get("envelope")?
            .get("amount_basis")?
            .get("usd_micros")?
            .as_u64()
    }

    pub fn evidence_available(&self) -> bool {
        self.finding.get("evidence_source").is_some_and(|source| {
            source.get("state").and_then(Value::as_str) == Some("available")
                || source.as_array().is_some_and(|bytes| !bytes.is_empty())
        })
    }
}

pub struct SafeFindingIter<'a> {
    current: &'a [Value],
    historical: &'a [Value],
    history: bool,
    section_index: usize,
    finding_index: usize,
}

impl<'a> SafeFindingIter<'a> {
    fn new(report: &'a Value) -> Self {
        Self {
            current: report
                .get("sections")
                .and_then(Value::as_array)
                .map_or(&[], Vec::as_slice),
            historical: report
                .get("historical_sections")
                .and_then(Value::as_array)
                .map_or(&[], Vec::as_slice),
            history: false,
            section_index: 0,
            finding_index: 0,
        }
    }
}

impl<'a> Iterator for SafeFindingIter<'a> {
    type Item = SafeFindingRow<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let sections = if self.history {
                self.historical
            } else {
                self.current
            };
            if let Some(section) = sections.get(self.section_index) {
                let findings = section
                    .get("findings")
                    .and_then(Value::as_array)
                    .map_or_else(|| &[][..], Vec::as_slice);
                if let Some(finding) = findings.get(self.finding_index) {
                    self.finding_index = self.finding_index.checked_add(1)?;
                    return Some(SafeFindingRow { finding });
                }
                self.section_index = self.section_index.checked_add(1)?;
                self.finding_index = 0;
                continue;
            }
            if self.history {
                return None;
            }
            self.history = true;
            self.section_index = 0;
        }
    }
}

fn safe_string(value: &Value) -> Option<&str> {
    value.as_str().filter(|text| *text != REDACTED)
}

fn matching_categories_in_span(
    bytes: &[u8],
    start: usize,
    end: usize,
    policy: &RedactionPolicy<'_>,
) -> u8 {
    decision::category_mask(
        policy
            .accounts
            .iter()
            .any(|value| starts_before_end(bytes, start, end, value.as_str().as_bytes())),
        policy
            .resources
            .iter()
            .any(|value| starts_before_end(bytes, start, end, value.as_str().as_bytes())),
        policy
            .contacts
            .iter()
            .any(|value| starts_before_end(bytes, start, end, value.as_bytes())),
    )
}

fn starts_before_end(bytes: &[u8], start: usize, end: usize, needle: &[u8]) -> bool {
    bytes
        .get(start..)
        .and_then(|tail| find_subslice(tail, needle))
        .and_then(|offset| start.checked_add(offset))
        .is_some_and(|match_start| match_start < end)
}

fn validate_policy(
    view: &AssessmentView<'_>,
    policy: &RedactionPolicy<'_>,
) -> Result<(), PolicyError> {
    if !decision::policy_permitted(policy.remove_coverage, policy.remove_finding_severity) {
        if policy.remove_coverage {
            return Err(PolicyError::CoverageRemovalForbidden);
        }
        return Err(PolicyError::FindingSeverityRemovalForbidden);
    }
    if policy.accounts.len() > MAX_CONFIGURED_IDENTIFIERS
        || policy.resources.len() > MAX_CONFIGURED_IDENTIFIERS
        || policy.contacts.len() > MAX_CONFIGURED_IDENTIFIERS
    {
        return Err(PolicyError::TooManyConfiguredValues);
    }
    if policy.contacts.iter().any(|contact| {
        contact.is_empty()
            || contact.len() > MAX_CONTACT_BYTES
            || contact.chars().any(char::is_control)
    }) {
        return Err(PolicyError::InvalidContact);
    }
    let conflicts = view.sections().iter().any(|section| {
        policy
            .accounts
            .iter()
            .any(|value| value.as_str() == section.id())
            || policy
                .resources
                .iter()
                .any(|value| value.as_str() == section.id())
            || policy.contacts.iter().any(|value| *value == section.id())
    });
    if conflicts {
        return Err(PolicyError::ConflictsWithReportState);
    }
    Ok(())
}

pub(crate) struct RedactionTracker<'a> {
    policy: &'a RedactionPolicy<'a>,
    mask: u8,
    expansion: usize,
}

impl<'a> RedactionTracker<'a> {
    pub(crate) fn new(policy: &'a RedactionPolicy<'a>) -> Self {
        Self {
            policy,
            mask: 0,
            expansion: 0,
        }
    }

    pub(crate) fn applied(&self) -> AppliedRedactions {
        AppliedRedactions::from_mask(self.mask)
    }

    fn record(&mut self, categories: u8, removed: usize) -> Result<(), RedactionError> {
        self.mask |= categories;
        let added = REDACTED.len().saturating_sub(removed);
        self.expansion = self
            .expansion
            .checked_add(added)
            .filter(|growth| *growth <= MAX_ASSESSMENT_JSON_BYTES)
            .ok_or(RedactionError::ReportTooLarge)?;
        Ok(())
    }
}

fn value_sensitive_categories(
    root: &Value,
    policy: &RedactionPolicy<'_>,
) -> Result<u8, RedactionError> {
    let mut pending = Vec::new();
    pending
        .try_reserve(1)
        .map_err(|_| RedactionError::ReportTooLarge)?;
    pending.push((root, None));
    let mut categories = 0;
    while let Some((value, field)) = pending.pop() {
        match value {
            Value::String(text)
                if !field
                    .is_some_and(|field| fixed_code_field(field) && fixed_code_value(text)) =>
            {
                categories |= matching_categories(text.as_bytes(), policy);
            }
            Value::String(_) => {}
            Value::Array(items) if is_byte_array(items) => {
                let bytes = items
                    .iter()
                    .map(|item| item.as_u64().and_then(|value| u8::try_from(value).ok()))
                    .collect::<Option<Vec<_>>>()
                    .ok_or(RedactionError::ReportEncoding)?;
                categories |= matching_categories(&bytes, policy);
            }
            Value::Array(items) => {
                pending
                    .try_reserve(items.len())
                    .map_err(|_| RedactionError::ReportTooLarge)?;
                pending.extend(items.iter().map(|item| (item, None)));
            }
            Value::Object(fields) => {
                pending
                    .try_reserve(fields.len())
                    .map_err(|_| RedactionError::ReportTooLarge)?;
                pending.extend(
                    fields
                        .iter()
                        .map(|(field, child)| (child, Some(field.as_str()))),
                );
            }
            Value::Null | Value::Bool(_) | Value::Number(_) => {}
        }
    }
    Ok(categories)
}

fn matching_categories(bytes: &[u8], policy: &RedactionPolicy<'_>) -> u8 {
    decision::category_mask(
        policy
            .accounts
            .iter()
            .any(|value| find_subslice(bytes, value.as_str().as_bytes()).is_some()),
        policy
            .resources
            .iter()
            .any(|value| find_subslice(bytes, value.as_str().as_bytes()).is_some()),
        policy
            .contacts
            .iter()
            .any(|value| find_subslice(bytes, value.as_bytes()).is_some()),
    )
}

fn known_string_field(field: &str) -> bool {
    matches!(
        field,
        "coverage_state"
            | "coverage"
            | "status"
            | "state"
            | "eligibility"
            | "outcome"
            | "reason"
            | "next_action"
            | "account"
            | "region"
            | "kind"
            | "id"
            | "service"
            | "operation"
            | "rule_id"
            | "rule_version"
            | "subject_key"
            | "period"
    )
}

fn redact_tree(
    root: &mut Value,
    policy: &RedactionPolicy<'_>,
    tracker: &mut RedactionTracker<'_>,
) -> Result<(), RedactionError> {
    let mut pending = Vec::new();
    pending
        .try_reserve(1)
        .map_err(|_| RedactionError::ReportTooLarge)?;
    pending.push((root, None));
    while let Some((value, field)) = pending.pop() {
        match value {
            Value::String(text) if text.contains(REDACTED) => {}
            Value::String(text)
                if field.is_some_and(|field| fixed_code_field(field) && fixed_code_value(text)) => {
            }
            Value::String(text) => redact_text(text, policy, tracker)?,
            Value::Array(items) if is_byte_array(items) => {
                redact_byte_array(items, policy, tracker)?;
            }
            Value::Array(items) => {
                pending
                    .try_reserve(items.len())
                    .map_err(|_| RedactionError::ReportTooLarge)?;
                pending.extend(items.iter_mut().map(|item| (item, None)));
            }
            Value::Object(fields) => {
                fields.retain(|key, value| {
                    ALLOWED_FIELDS.contains(&key.as_str())
                        && (!matches!(value, Value::String(_)) || known_string_field(key))
                });
                if !tracker.policy.cost_consent && fields.contains_key("amount_basis") {
                    fields.remove("amount_basis");
                    fields.remove("usd_micros");
                }
                if let Some(Value::Array(source)) = fields.get("evidence_source") {
                    let bytes = source
                        .iter()
                        .map(|item| item.as_u64().and_then(|value| u8::try_from(value).ok()))
                        .collect::<Option<Vec<_>>>()
                        .ok_or(RedactionError::ReportEncoding)?;
                    let categories = matching_categories(&bytes, policy);
                    if categories != 0 {
                        tracker.record(categories, bytes.len())?;
                        fields.insert(
                            "evidence_source".to_owned(),
                            serde_json::json!({"state": "available"}),
                        );
                    }
                }
                pending
                    .try_reserve(fields.len())
                    .map_err(|_| RedactionError::ReportTooLarge)?;
                for (key, child) in fields.iter_mut() {
                    if fixed_code_field(key) && child.as_str().is_some_and(fixed_code_value) {
                        continue;
                    }
                    pending.push((child, Some(key.as_str())));
                }
            }
            Value::Null | Value::Bool(_) | Value::Number(_) => {}
        }
        if pending.len() > MAX_ASSESSMENT_JSON_BYTES {
            return Err(RedactionError::ReportTooLarge);
        }
    }
    Ok(())
}

fn redact_text(
    text: &mut String,
    policy: &RedactionPolicy<'_>,
    tracker: &mut RedactionTracker<'_>,
) -> Result<(), RedactionError> {
    let Some(mut found) = find_match(text.as_bytes(), 0, policy) else {
        return Ok(());
    };
    let mut redacted = String::new();
    redacted
        .try_reserve(text.len())
        .map_err(|_| RedactionError::ReportTooLarge)?;
    let mut cursor = 0;
    loop {
        let unchanged = text
            .get(cursor..found.start)
            .ok_or(RedactionError::ReportEncoding)?;
        redacted
            .try_reserve(unchanged.len())
            .map_err(|_| RedactionError::ReportTooLarge)?;
        redacted.push_str(unchanged);
        redacted
            .try_reserve(REDACTED.len())
            .map_err(|_| RedactionError::ReportTooLarge)?;
        redacted.push_str(REDACTED);
        let removed = found
            .end
            .checked_sub(found.start)
            .ok_or(RedactionError::ReportEncoding)?;
        let categories =
            matching_categories_in_span(text.as_bytes(), found.start, found.end, policy);
        tracker.record(categories, removed)?;
        cursor = found.end;
        match find_match(text.as_bytes(), cursor, policy) {
            Some(next) => found = next,
            None => break,
        }
    }
    redacted.push_str(text.get(cursor..).ok_or(RedactionError::ReportEncoding)?);
    *text = redacted;
    Ok(())
}

pub(crate) fn redact_ownership_label(
    label: &str,
    tracker: &mut RedactionTracker<'_>,
) -> Result<String, RedactionError> {
    let policy = tracker.policy;
    let mut redacted = String::new();
    redacted
        .try_reserve_exact(label.len())
        .map_err(|_| RedactionError::ReportTooLarge)?;
    redacted.push_str(label);
    redact_text(&mut redacted, policy, tracker)?;
    verify_ownership_label(&redacted, policy)?;
    Ok(redacted)
}

fn verify_ownership_label(label: &str, policy: &RedactionPolicy<'_>) -> Result<(), RedactionError> {
    if matching_categories(label.as_bytes(), policy) != 0 {
        return Err(RedactionError::ReportEncoding);
    }
    let escaped = format!("{label:?}");
    let escaped = escaped
        .strip_prefix('"')
        .and_then(|text| text.strip_suffix('"'))
        .ok_or(RedactionError::ReportEncoding)?;
    if matching_categories(escaped.as_bytes(), policy) != 0 {
        return Err(RedactionError::ReportEncoding);
    }
    Ok(())
}
fn redact_byte_array(
    items: &mut Vec<Value>,
    policy: &RedactionPolicy<'_>,
    tracker: &mut RedactionTracker<'_>,
) -> Result<(), RedactionError> {
    let bytes = items
        .iter()
        .map(|item| item.as_u64().and_then(|value| u8::try_from(value).ok()))
        .collect::<Option<Vec<_>>>()
        .ok_or(RedactionError::ReportEncoding)?;
    let Some(mut found) = find_match(&bytes, 0, policy) else {
        return Ok(());
    };
    let mut redacted = Vec::new();
    redacted
        .try_reserve(items.len())
        .map_err(|_| RedactionError::ReportTooLarge)?;
    let mut cursor = 0;
    loop {
        let unchanged = found
            .start
            .checked_sub(cursor)
            .ok_or(RedactionError::ReportEncoding)?;
        redacted
            .try_reserve(unchanged)
            .map_err(|_| RedactionError::ReportTooLarge)?;
        redacted.extend(items.iter().skip(cursor).take(unchanged).cloned());
        redacted
            .try_reserve(REDACTED_BYTES.len())
            .map_err(|_| RedactionError::ReportTooLarge)?;
        redacted.extend(REDACTED_BYTES.iter().copied().map(Value::from));
        let removed = found
            .end
            .checked_sub(found.start)
            .ok_or(RedactionError::ReportEncoding)?;
        let categories = matching_categories_in_span(&bytes, found.start, found.end, policy);
        tracker.record(categories, removed)?;
        cursor = found.end;
        match find_match(&bytes, cursor, policy) {
            Some(next) => found = next,
            None => break,
        }
    }
    redacted.extend(items.iter().skip(cursor).cloned());
    *items = redacted;
    Ok(())
}

#[derive(Clone, Copy)]
struct FoundMatch {
    start: usize,
    end: usize,
}

fn find_match(bytes: &[u8], start: usize, policy: &RedactionPolicy<'_>) -> Option<FoundMatch> {
    let mut selected = None;
    for account in policy.accounts {
        consider(bytes, start, account.as_str().as_bytes(), &mut selected);
    }
    for resource in policy.resources {
        consider(bytes, start, resource.as_str().as_bytes(), &mut selected);
    }
    for contact in policy.contacts {
        consider(bytes, start, contact.as_bytes(), &mut selected);
    }
    selected.map(|found| expand_overlapping_matches(bytes, found, policy))
}

fn expand_overlapping_matches(
    bytes: &[u8],
    mut found: FoundMatch,
    policy: &RedactionPolicy<'_>,
) -> FoundMatch {
    loop {
        let previous_end = found.end;
        for account in policy.accounts {
            extend_match_end(
                bytes,
                found.start,
                &mut found.end,
                account.as_str().as_bytes(),
            );
        }
        for resource in policy.resources {
            extend_match_end(
                bytes,
                found.start,
                &mut found.end,
                resource.as_str().as_bytes(),
            );
        }
        for contact in policy.contacts {
            extend_match_end(bytes, found.start, &mut found.end, contact.as_bytes());
        }
        if found.end == previous_end {
            return found;
        }
    }
}

fn extend_match_end(bytes: &[u8], start: usize, end: &mut usize, needle: &[u8]) {
    if needle.is_empty() || start >= *end {
        return;
    }
    let mut cursor = start;
    while cursor < *end {
        let Some(relative) = bytes
            .get(cursor..)
            .and_then(|tail| find_subslice(tail, needle))
        else {
            return;
        };
        let Some(match_start) = cursor.checked_add(relative) else {
            return;
        };
        if match_start >= *end {
            return;
        }
        let Some(match_end) = match_start.checked_add(needle.len()) else {
            return;
        };
        *end = (*end).max(match_end);
        let Some(next) = match_start.checked_add(1) else {
            return;
        };
        cursor = next;
    }
}

fn consider(bytes: &[u8], start: usize, needle: &[u8], selected: &mut Option<FoundMatch>) {
    if needle.is_empty() || start > bytes.len() {
        return;
    }
    let Some(relative) = bytes
        .get(start..)
        .and_then(|tail| find_subslice(tail, needle))
    else {
        return;
    };
    let Some(match_start) = start.checked_add(relative) else {
        return;
    };
    let Some(match_end) = match_start.checked_add(needle.len()) else {
        return;
    };
    match selected {
        Some(current) if current.start < match_start => {}
        Some(current) if current.start == match_start && current.end >= match_end => {}
        Some(current) if current.start == match_start => {
            *selected = Some(FoundMatch {
                start: match_start,
                end: match_end,
            });
        }
        _ => {
            *selected = Some(FoundMatch {
                start: match_start,
                end: match_end,
            });
        }
    }
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.len() > haystack.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn is_byte_array(items: &[Value]) -> bool {
    !items.is_empty()
        && items
            .iter()
            .all(|item| item.as_u64().is_some_and(|byte| u8::try_from(byte).is_ok()))
}
