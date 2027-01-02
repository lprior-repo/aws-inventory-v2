use std::{
    collections::{BTreeMap, BTreeSet},
    future::Future,
    num::NonZeroU16,
};

use inventory_core::inventory::ScopeOutcome;
use inventory_fleet_core::Partition;
use serde::Serialize;
use serde_json::Value;

use super::{CloudKeyError, CloudResourceKey, CloudResourceParts};

#[path = "m02/decision.rs"]
mod decision;

pub const AZURE_RESOURCE_GRAPH_ENDPOINT: &str = "https://management.azure.com/providers/Microsoft.ResourceGraph/resources?api-version=2022-10-01";
pub const MAX_AZURE_PAGE_ROWS: u16 = 1_000;
pub const MAX_AZURE_PAGES: u16 = 100;
pub const MAX_AZURE_RESPONSE_BYTES: usize = 1_048_576;
const AZURE_VM_KIND: &str = "Microsoft.Compute/virtualMachines";
const MAX_TOKEN_BYTES: usize = 4096;

fn bounded_page_budget(requested: u16) -> u16 {
    requested.min(MAX_AZURE_PAGES)
}
type NativeFields = &'static [&'static str];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeRow {
    pub location: String,
    pub kind: String,
    pub id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PageBody<T> {
    Rows(Vec<T>),
    Malformed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AzurePage {
    pub subscription: String,
    pub skip_token: Option<String>,
    pub rows: PageBody<NativeRow>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AzureCoverage {
    pub rows: Vec<CloudResourceKey>,
    pub scopes: BTreeMap<String, ScopeOutcome>,
    pub errors: Vec<(String, CloudKeyError)>,
    pub captured_bodies: BTreeMap<String, Vec<u8>>,
    pub resources: Vec<AzureObservedResource>,
    pub adapter_errors: BTreeMap<String, AzureAdapterError>,
}

impl AzureCoverage {
    #[must_use]
    pub fn is_complete(&self) -> bool {
        let complete_scopes = self
            .scopes
            .values()
            .filter(|outcome| **outcome == ScopeOutcome::Complete)
            .count();
        decision::coverage_complete(
            self.scopes.len(),
            complete_scopes,
            !self.errors.is_empty(),
            !self.adapter_errors.is_empty(),
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AzureAdapterError {
    MissingResponse,
    Transport,
    HttpDenied,
    HttpStatus,
    ResponseTooLarge,
    RequestEncoding,
    CaptureEncoding,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AzureGraphRequest {
    pub endpoint: &'static str,
    pub body: Vec<u8>,
    pub max_response_bytes: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AzureGraphResponse {
    pub status: u16,
    pub body: Vec<u8>,
}

pub trait AzureGraphTransport {
    type Error;

    fn send(
        &mut self,
        request: AzureGraphRequest,
    ) -> impl Future<Output = Result<Option<AzureGraphResponse>, Self::Error>> + Send;
}

#[derive(Serialize)]
struct CapturedRecord<'a> {
    provider: &'static str,
    scope: &'a str,
    location: &'a str,
    kind: &'a str,
    id: &'a str,
    tags: &'a Value,
    native_fields: NativeFields,
}

struct ParsedResponse {
    page: AzurePage,
    captured: Vec<CapturedResource>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Progress {
    Open,
    Complete,
    Partial,
    Failed,
}

struct SelectedScope {
    key: String,
    valid: bool,
    progress: Progress,
    accepted_pages: u16,
    seen_tokens: BTreeSet<String>,
}

struct CapturedResource {
    row: NativeRow,
    tags: Option<Value>,
    extended_location: Option<Value>,
    native_fields: NativeFields,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AzureObservedResource {
    pub key: CloudResourceKey,
    pub tags: Option<Value>,
    pub extended_location: Option<Value>,
}

struct AdapterRun {
    pages: Vec<AzurePage>,
    captured_rows: BTreeMap<String, Vec<CapturedResource>>,
    failures: BTreeMap<String, AzureAdapterError>,
}

#[must_use]
pub fn plan_azure(
    selected: &[String],
    pages: &[AzurePage],
    max_pages: NonZeroU16,
) -> AzureCoverage {
    let inner_max_pages = bounded_page_budget(max_pages.get());
    let mut selection = selected_scopes(selected);
    let mut scopes = selection
        .values()
        .map(|item_selected| {
            (
                item_selected.key.clone(),
                if item_selected.valid {
                    ScopeOutcome::Unobserved
                } else {
                    ScopeOutcome::Failed
                },
            )
        })
        .collect::<BTreeMap<_, _>>();
    let mut errors = selection_errors(selected, &selection);
    let mut rows = Vec::new();
    let mut keys = BTreeSet::new();
    {
        let mut processing = PageProcessing {
            max_pages: inner_max_pages,
            scopes: &mut scopes,
            errors: &mut errors,
            keys: &mut keys,
            output: &mut rows,
        };
        for (page_index, page) in pages.iter().enumerate() {
            if selected.is_empty() {
                processing.errors.push((
                    page_scope_key(&page.subscription, page_index),
                    CloudKeyError::ScopeMismatch,
                ));
                continue;
            }
            process_page(page, page_index, &mut selection, &mut processing);
        }
    }
    mark_outstanding_partial(&selection, &mut scopes);
    AzureCoverage {
        rows,
        scopes,
        errors,
        captured_bodies: BTreeMap::new(),
        resources: Vec::new(),
        adapter_errors: BTreeMap::new(),
    }
}

fn selected_scopes(selected: &[String]) -> BTreeMap<String, SelectedScope> {
    let mut scopes = BTreeMap::new();
    for (index, raw_scope) in selected.iter().enumerate() {
        if scopes.contains_key(raw_scope) {
            continue;
        }
        let valid = valid_subscription(raw_scope);
        let key = selected_scope_key(raw_scope, index);
        scopes.insert(
            raw_scope.clone(),
            SelectedScope {
                key,
                valid,
                progress: if valid {
                    Progress::Open
                } else {
                    Progress::Failed
                },
                accepted_pages: 0,
                seen_tokens: BTreeSet::new(),
            },
        );
    }
    scopes
}

fn selection_errors(
    input: &[String],
    selection: &BTreeMap<String, SelectedScope>,
) -> Vec<(String, CloudKeyError)> {
    let mut reported = BTreeSet::new();
    input
        .iter()
        .filter_map(|raw_scope| {
            let scope = selection.get(raw_scope)?;
            (!scope.valid && reported.insert(raw_scope.as_str()))
                .then(|| (scope.key.clone(), CloudKeyError::Scope))
        })
        .collect()
}

struct PageProcessing<'a> {
    max_pages: u16,
    scopes: &'a mut BTreeMap<String, ScopeOutcome>,
    errors: &'a mut Vec<(String, CloudKeyError)>,
    keys: &'a mut BTreeSet<CloudResourceKey>,
    output: &'a mut Vec<CloudResourceKey>,
}

fn process_page(
    page: &AzurePage,
    page_index: usize,
    selection: &mut BTreeMap<String, SelectedScope>,
    processing: &mut PageProcessing<'_>,
) {
    let Some(selected) = selection.get_mut(&page.subscription) else {
        processing.errors.push((
            page_scope_key(&page.subscription, page_index),
            CloudKeyError::ScopeMismatch,
        ));
        return;
    };
    process_selected_page(page, selected, processing);
}

fn process_selected_page(
    page: &AzurePage,
    selected: &mut SelectedScope,
    processing: &mut PageProcessing<'_>,
) {
    let initial = page_admission(page, selected, processing.max_pages, true);
    match initial {
        decision::PageAdmission::Ignore => return,
        decision::PageAdmission::RejectEmptyToken => {
            fail_scope(selected, processing, CloudKeyError::TokenEmpty);
            return;
        }
        decision::PageAdmission::RejectLongToken => {
            fail_scope(selected, processing, CloudKeyError::TokenTooLong);
            return;
        }
        decision::PageAdmission::RejectTokenCycle => {
            fail_scope(selected, processing, CloudKeyError::TokenCycle);
            return;
        }
        decision::PageAdmission::RejectBudget => {
            selected.progress = Progress::Partial;
            processing
                .scopes
                .insert(selected.key.clone(), ScopeOutcome::Partial);
            return;
        }
        decision::PageAdmission::Accept => {}
        decision::PageAdmission::RejectRows => return,
    }
    let page_keys = page_keys(page);
    admit_and_commit_page(page, selected, page_keys, processing);
}

fn admit_and_commit_page(
    page: &AzurePage,
    selected: &mut SelectedScope,
    page_keys: Result<Vec<CloudResourceKey>, CloudKeyError>,
    processing: &mut PageProcessing<'_>,
) {
    let rows_valid = page_keys.is_ok();
    let admission = page_admission(page, selected, processing.max_pages, rows_valid);
    let inner_page_keys = match (admission, page_keys) {
        (decision::PageAdmission::Accept, Ok(resolved_page_keys)) => resolved_page_keys,
        (decision::PageAdmission::RejectRows, Err(error)) => {
            fail_scope(selected, processing, error);
            return;
        }
        _ => return,
    };
    commit_page(page, selected, inner_page_keys, processing);
}

fn page_admission(
    page: &AzurePage,
    selected: &SelectedScope,
    max_pages: u16,
    rows_valid: bool,
) -> decision::PageAdmission {
    let scope_open = selected.progress == Progress::Open;
    let token_failure = if scope_open {
        page.skip_token
            .as_deref()
            .map_or(decision::TokenFailure::NoFailure, |token| {
                decision::token_failure(token, selected.seen_tokens.contains(token))
            })
    } else {
        decision::TokenFailure::NoFailure
    };
    decision::admit_page(
        true,
        selected.valid,
        scope_open,
        token_failure,
        rows_valid,
        selected.accepted_pages < max_pages,
    )
}

fn commit_page(
    page: &AzurePage,
    selected: &mut SelectedScope,
    page_keys: Vec<CloudResourceKey>,
    processing: &mut PageProcessing<'_>,
) {
    if let Some(token) = page.skip_token.as_deref() {
        selected.seen_tokens.insert(token.to_owned());
    }
    let Some(accepted_pages) = selected.accepted_pages.checked_add(1) else {
        fail_scope(selected, processing, CloudKeyError::RowShape);
        return;
    };
    let progress = decision::progress_after_page(
        selected.accepted_pages,
        page.skip_token.is_none(),
        processing.max_pages,
    );
    let Some(present_progress) = progress else {
        fail_scope(selected, processing, CloudKeyError::RowShape);
        return;
    };
    for key in page_keys {
        if processing.keys.insert(key.clone()) {
            processing.output.push(key);
        }
    }
    selected.accepted_pages = accepted_pages;
    match present_progress {
        decision::PageProgress::Complete => {
            selected.progress = Progress::Complete;
            processing
                .scopes
                .insert(selected.key.clone(), ScopeOutcome::Complete);
        }
        decision::PageProgress::Partial => {
            selected.progress = Progress::Partial;
            processing
                .scopes
                .insert(selected.key.clone(), ScopeOutcome::Partial);
        }
        decision::PageProgress::Open => {}
    }
}

fn fail_scope(
    selected: &mut SelectedScope,
    processing: &mut PageProcessing<'_>,
    error: CloudKeyError,
) {
    selected.progress = Progress::Failed;
    processing
        .scopes
        .insert(selected.key.clone(), ScopeOutcome::Failed);
    processing.errors.push((selected.key.clone(), error));
}

fn page_keys(page: &AzurePage) -> Result<Vec<CloudResourceKey>, CloudKeyError> {
    let PageBody::Rows(rows) = &page.rows else {
        return Err(CloudKeyError::RowShape);
    };
    rows.iter()
        .map(|row| {
            let key = CloudResourceKey::from_parts_in_partition(&CloudResourceParts {
                provider: Some("azure"),
                partition: Partition::Aws,
                scope: &page.subscription,
                location: &row.location,
                kind: &row.kind,
                id: &row.id,
            })?;
            match decision::admit_row(
                native_scope_matches_subscription(&page.subscription, &row.id) == Some(false),
            ) {
                decision::RowAdmission::Accept => Ok(key),
                decision::RowAdmission::ScopeMismatch => Err(CloudKeyError::ScopeMismatch),
            }
        })
        .collect()
}

fn native_scope_matches_subscription(subscription: &str, id: &str) -> Option<bool> {
    let mut segments = id.split('/');
    match (segments.next(), segments.next(), segments.next()) {
        (Some(""), Some(resource_type), Some(native_scope))
            if resource_type.eq_ignore_ascii_case("subscriptions") =>
        {
            Some(native_scope.eq_ignore_ascii_case(subscription))
        }
        _ => None,
    }
}

fn mark_outstanding_partial(
    selection: &BTreeMap<String, SelectedScope>,
    scopes: &mut BTreeMap<String, ScopeOutcome>,
) {
    for selected in selection.values() {
        if selected.progress == Progress::Open && selected.accepted_pages > 0 {
            scopes.insert(selected.key.clone(), ScopeOutcome::Partial);
        }
    }
}

fn valid_subscription(scope: &str) -> bool {
    CloudResourceKey::from_parts_in_partition(&CloudResourceParts {
        provider: Some("azure"),
        partition: Partition::Aws,
        scope,
        location: "global",
        kind: AZURE_VM_KIND,
        id: "scope-validation",
    })
    .is_ok()
}

fn selected_scope_key(scope: &str, index: usize) -> String {
    if printable_scope_key(scope) {
        scope.to_owned()
    } else {
        format!("invalid-selection#{index}")
    }
}

fn page_scope_key(scope: &str, index: usize) -> String {
    if valid_subscription(scope) {
        scope.to_owned()
    } else {
        format!("unselected#{index}")
    }
}

fn printable_scope_key(scope: &str) -> bool {
    scope.len() <= 64
        && scope.bytes().all(|byte| (0x20..=0x7e).contains(&byte))
        && !scope.starts_with("invalid-selection#")
        && !scope.starts_with("unselected#")
}

#[must_use]
pub fn parse_azure_graph_page(subscription: &str, body: &[u8]) -> AzurePage {
    parse_response(subscription, body).page
}

fn parse_response(subscription: &str, body: &[u8]) -> ParsedResponse {
    if body.len() > MAX_AZURE_RESPONSE_BYTES {
        return malformed_response(subscription);
    }
    let Ok(value) = serde_json::from_slice::<Value>(body) else {
        return malformed_response(subscription);
    };
    let Some(object) = value.as_object() else {
        return malformed_response(subscription);
    };
    let token = match object.get("$skipToken") {
        None | Some(Value::Null) => None,
        Some(Value::String(token)) => Some(token.clone()),
        Some(_) => return malformed_response(subscription),
    };
    let Some(data) = object.get("data").and_then(Value::as_array) else {
        return malformed_body(subscription, token);
    };
    if data.len() > usize::from(MAX_AZURE_PAGE_ROWS) {
        return malformed_body(subscription, token);
    }
    parse_rows(subscription, token, data)
}

fn malformed_response(subscription: &str) -> ParsedResponse {
    malformed_body(subscription, None)
}

fn malformed_body(subscription: &str, token: Option<String>) -> ParsedResponse {
    ParsedResponse {
        page: AzurePage {
            subscription: subscription.to_owned(),
            skip_token: token,
            rows: PageBody::Malformed,
        },
        captured: Vec::new(),
    }
}

fn parse_rows(subscription: &str, token: Option<String>, data: &[Value]) -> ParsedResponse {
    let mut rows = Vec::with_capacity(data.len());
    let mut captured = Vec::with_capacity(data.len());
    for value in data {
        let Some(row) = value.as_object() else {
            return malformed_body(subscription, token);
        };
        let (Some(id), Some(kind), Some(location)) = (
            row.get("id").and_then(Value::as_str),
            row.get("type").and_then(Value::as_str),
            row.get("location").and_then(Value::as_str),
        ) else {
            return malformed_body(subscription, token);
        };
        let tags = row.get("tags").cloned();
        let is_vm = kind.eq_ignore_ascii_case(AZURE_VM_KIND);
        let native_fields = if is_vm && row.contains_key("extendedLocation") {
            &["extendedLocation"][..]
        } else {
            &[]
        };
        let extended_location = if is_vm {
            row.get("extendedLocation").cloned()
        } else {
            None
        };
        let native_row = NativeRow {
            location: location.to_owned(),
            kind: kind.to_owned(),
            id: id.to_owned(),
        };
        captured.push(CapturedResource {
            row: native_row.clone(),
            tags,
            extended_location,
            native_fields,
        });
        rows.push(native_row);
    }
    ParsedResponse {
        page: AzurePage {
            subscription: subscription.to_owned(),
            skip_token: token,
            rows: PageBody::Rows(rows),
        },
        captured,
    }
}

pub fn azure_graph_request(
    subscription: &str,
    skip_token: Option<&str>,
) -> Result<AzureGraphRequest, AzureAdapterError> {
    if !valid_subscription(subscription) {
        return Err(AzureAdapterError::RequestEncoding);
    }
    if skip_token.is_some_and(|token| token.is_empty() || token.len() > MAX_TOKEN_BYTES) {
        return Err(AzureAdapterError::RequestEncoding);
    }
    let query = format!(
        "Resources | where subscriptionId == '{subscription}' | project id, type, location, tags, extendedLocation"
    );
    let options = request_options(skip_token);
    let body = serde_json::to_vec(&serde_json::json!({
        "subscriptions": [subscription],
        "query": query,
        "options": options,
    }))
    .map_err(|_| AzureAdapterError::RequestEncoding)?;
    Ok(AzureGraphRequest {
        endpoint: AZURE_RESOURCE_GRAPH_ENDPOINT,
        body,
        max_response_bytes: MAX_AZURE_RESPONSE_BYTES,
    })
}

fn request_options(skip_token: Option<&str>) -> Value {
    let mut options = serde_json::Map::new();
    options.insert("$top".to_owned(), Value::from(MAX_AZURE_PAGE_ROWS));
    if let Some(token) = skip_token {
        options.insert("$skipToken".to_owned(), Value::String(token.to_owned()));
    }
    Value::Object(options)
}

pub async fn read_azure_graph<T: AzureGraphTransport + Send>(
    transport: &mut T,
    selected: &[String],
    max_pages: NonZeroU16,
) -> AzureCoverage {
    let mut run = AdapterRun {
        pages: Vec::new(),
        captured_rows: BTreeMap::new(),
        failures: BTreeMap::new(),
    };
    let mut visited = BTreeSet::new();
    for (index, subscription) in selected.iter().enumerate() {
        if valid_subscription(subscription) && visited.insert(subscription.as_str()) {
            read_subscription(transport, subscription, index, max_pages, &mut run).await;
        }
    }
    let mut coverage = plan_azure(selected, &run.pages, max_pages);
    apply_adapter_failures(&run.failures, &mut coverage);
    finalize_captured_resources(run.captured_rows, &mut coverage);
    coverage
}

async fn read_subscription<T: AzureGraphTransport + Send>(
    transport: &mut T,
    subscription: &str,
    index: usize,
    max_pages: NonZeroU16,
    run: &mut AdapterRun,
) {
    let mut request_token = None;
    let mut seen_tokens = BTreeSet::new();
    for _ in 0..bounded_page_budget(max_pages.get()) {
        let Some(response) = send_response(
            transport,
            subscription,
            index,
            request_token.as_deref(),
            run,
        )
        .await
        else {
            break;
        };
        if !accept_response_status(&response, subscription, index, run) {
            break;
        }
        let Some(next_token) =
            process_response_page(subscription, &response.body, &mut seen_tokens, run)
        else {
            break;
        };
        request_token = Some(next_token);
    }
}

async fn send_response<T: AzureGraphTransport + Send>(
    transport: &mut T,
    subscription: &str,
    index: usize,
    request_token: Option<&str>,
    run: &mut AdapterRun,
) -> Option<AzureGraphResponse> {
    let request = match azure_graph_request(subscription, request_token) {
        Ok(request) => request,
        Err(error) => {
            record_adapter_failure(run, subscription, index, error);
            return None;
        }
    };
    match transport.send(request).await {
        Ok(Some(response)) => Some(response),
        Ok(None) => {
            record_adapter_failure(run, subscription, index, AzureAdapterError::MissingResponse);
            None
        }
        Err(_) => {
            record_adapter_failure(run, subscription, index, AzureAdapterError::Transport);
            None
        }
    }
}

fn process_response_page(
    subscription: &str,
    body: &[u8],
    seen_tokens: &mut BTreeSet<String>,
    run: &mut AdapterRun,
) -> Option<String> {
    let parsed = parse_response(subscription, body);
    let (admitted, next_token) = admit_parsed_response(&parsed.page, seen_tokens);
    if admitted {
        retain_capture_rows(subscription, parsed.captured, run);
    }
    if let Some(token) = next_token.as_ref() {
        seen_tokens.insert(token.clone());
    }
    run.pages.push(parsed.page);
    next_token
}

fn admit_parsed_response(
    page: &AzurePage,
    seen_tokens: &BTreeSet<String>,
) -> (bool, Option<String>) {
    let valid_page = matches!(page.rows, PageBody::Rows(_));
    let token_failure = page
        .skip_token
        .as_deref()
        .map_or(decision::TokenFailure::NoFailure, |token| {
            decision::token_failure(token, seen_tokens.contains(token))
        });
    let within_budget = seen_tokens.len() < usize::from(MAX_AZURE_PAGES);
    let admission =
        decision::admit_page(true, true, true, token_failure, valid_page, within_budget);
    match admission {
        decision::PageAdmission::Accept => (true, page.skip_token.clone()),
        decision::PageAdmission::Ignore
        | decision::PageAdmission::RejectEmptyToken
        | decision::PageAdmission::RejectLongToken
        | decision::PageAdmission::RejectTokenCycle
        | decision::PageAdmission::RejectRows
        | decision::PageAdmission::RejectBudget => (false, None),
    }
}

fn accept_response_status(
    response: &AzureGraphResponse,
    subscription: &str,
    index: usize,
    run: &mut AdapterRun,
) -> bool {
    let error = match decision::admit_response(
        response.status,
        response.body.len() <= MAX_AZURE_RESPONSE_BYTES,
    ) {
        decision::ResponseAdmission::Accept => None,
        decision::ResponseAdmission::Denied => Some(AzureAdapterError::HttpDenied),
        decision::ResponseAdmission::Status => Some(AzureAdapterError::HttpStatus),
        decision::ResponseAdmission::TooLarge => Some(AzureAdapterError::ResponseTooLarge),
    };
    if let Some(present_error) = error {
        record_adapter_failure(run, subscription, index, present_error);
        false
    } else {
        true
    }
}

fn retain_capture_rows(subscription: &str, captured: Vec<CapturedResource>, run: &mut AdapterRun) {
    run.captured_rows
        .entry(subscription.to_owned())
        .or_default()
        .extend(captured);
}

fn record_adapter_failure(
    run: &mut AdapterRun,
    subscription: &str,
    index: usize,
    error: AzureAdapterError,
) {
    run.failures
        .insert(selected_scope_key(subscription, index), error);
}

fn apply_adapter_failures(
    failures: &BTreeMap<String, AzureAdapterError>,
    coverage: &mut AzureCoverage,
) {
    for (scope, error) in failures {
        let outcome = match error {
            AzureAdapterError::HttpDenied => ScopeOutcome::Inaccessible,
            AzureAdapterError::Transport
            | AzureAdapterError::MissingResponse
            | AzureAdapterError::HttpStatus
            | AzureAdapterError::ResponseTooLarge
            | AzureAdapterError::RequestEncoding
            | AzureAdapterError::CaptureEncoding => ScopeOutcome::Failed,
        };
        coverage.scopes.insert(scope.clone(), outcome);
        coverage.adapter_errors.insert(scope.clone(), *error);
    }
}

fn finalize_captured_resources(
    captured_rows: BTreeMap<String, Vec<CapturedResource>>,
    coverage: &mut AzureCoverage,
) {
    let mut accepted = coverage
        .rows
        .iter()
        .cloned()
        .enumerate()
        .map(|(index, key)| (key, index))
        .collect::<BTreeMap<_, _>>();
    let mut resources = Vec::with_capacity(coverage.rows.len());
    resources.resize_with(coverage.rows.len(), || None);
    for (scope, records) in captured_rows {
        let scope_complete = coverage.scopes.get(&scope) == Some(&ScopeOutcome::Complete);
        if !scope_complete {
            continue;
        }
        let encoded = encode_capture_body(&scope, &records);
        if !decision::capture_publication_allowed(scope_complete, encoded.is_ok()) {
            coverage
                .adapter_errors
                .insert(scope, AzureAdapterError::CaptureEncoding);
            continue;
        }
        if let Ok(body) = encoded {
            coverage.captured_bodies.insert(scope.clone(), body);
            project_scope_resources(&scope, records, &mut accepted, &mut resources);
        }
    }
    coverage.resources = resources.into_iter().flatten().collect();
}

fn project_scope_resources(
    scope: &str,
    records: Vec<CapturedResource>,
    accepted: &mut BTreeMap<CloudResourceKey, usize>,
    resources: &mut [Option<AzureObservedResource>],
) {
    for captured in records {
        let Ok(key) = CloudResourceKey::from_parts_in_partition(&CloudResourceParts {
            provider: Some("azure"),
            partition: Partition::Aws,
            scope,
            location: &captured.row.location,
            kind: &captured.row.kind,
            id: &captured.row.id,
        }) else {
            continue;
        };
        let Some(index) = accepted.remove(&key) else {
            continue;
        };
        let Some(slot) = resources.get_mut(index) else {
            continue;
        };
        if slot.is_some() {
            continue;
        }
        *slot = Some(AzureObservedResource {
            key,
            tags: captured.tags,
            extended_location: captured.extended_location,
        });
    }
}

fn encode_capture_body(scope: &str, records: &[CapturedResource]) -> Result<Vec<u8>, ()> {
    let empty_tags = Value::Object(serde_json::Map::new());
    let mut body = Vec::new();
    body.push(b'[');
    for (index, captured) in records.iter().enumerate() {
        if index > 0 {
            body.push(b',');
        }
        let record = CapturedRecord {
            provider: "azure",
            scope,
            location: &captured.row.location,
            kind: &captured.row.kind,
            id: &captured.row.id,
            tags: captured.tags.as_ref().unwrap_or(&empty_tags),
            native_fields: captured.native_fields,
        };
        serde_json::to_writer(&mut body, &record).map_err(|_| ())?;
    }
    body.push(b']');
    Ok(body)
}
