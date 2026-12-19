use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU16;

use inventory_core::inventory::ScopeOutcome;
use serde::Deserialize;

use super::{CloudKeyError, CloudResourceKey, key_from_parts};

const GCP_ASSET_LIST_ENDPOINT: &str = "https://cloudasset.googleapis.com/v1/projects/";
const GCP_ASSET_LIST_SUFFIX: &str = "/assets";
const GCP_ASSET_PAGE_SIZE: &str = "500";
const GCP_ASSET_CONTENT_TYPE: &str = "RESOURCE";
const MAX_ASSETS_PER_PAGE: usize = 500;
const MAX_ASSET_RESPONSE_BYTES: usize = 8 * 1024 * 1024;

#[path = "m03/decision.rs"]
pub(crate) mod decision;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeAsset {
    pub location: String,
    pub kind: String,
    pub id: String,
    pub labels: Option<serde_json::Value>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GcpObservedAsset {
    pub key: CloudResourceKey,
    pub labels: Option<serde_json::Value>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PageBody<T> {
    Rows(Vec<T>),
    Malformed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GcpAssetPage {
    pub project_number: String,
    pub next_page_token: Option<String>,
    pub assets: PageBody<NativeAsset>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GcpCoverage {
    pub assets: Vec<CloudResourceKey>,
    pub resources: Vec<GcpObservedAsset>,
    pub scopes: BTreeMap<String, ScopeOutcome>,
    pub errors: Vec<(String, CloudKeyError)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GcpHttpResponse {
    pub project_number: String,
    pub status: u16,
    pub body: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GcpListRequest {
    pub method: &'static str,
    pub uri: String,
    pub project_number: String,
}

#[derive(Clone, Debug)]
struct SelectedScope {
    key: String,
    raw: String,
    valid: bool,
    denied: bool,
    outcome: ScopeOutcome,
    accepted_pages: usize,
    outstanding_token: bool,
    stopped: bool,
    seen_tokens: BTreeSet<String>,
}

struct PagePlanner {
    selected_keys: BTreeMap<String, usize>,
    invalid_selected: BTreeSet<String>,
    max_pages: usize,
    scopes: Vec<SelectedScope>,
    assets: Vec<CloudResourceKey>,
    resources: Vec<GcpObservedAsset>,
    unique: BTreeSet<CloudResourceKey>,
    errors: Vec<(String, CloudKeyError)>,
}

/// Build the only permitted Cloud Asset API request. The caller owns HTTP and identity.
pub fn build_gcp_list_request(
    project_number: &str,
    page_token: Option<&str>,
    seen_tokens: &[String],
) -> Result<GcpListRequest, CloudKeyError> {
    if !decision::project_number_valid(project_number) {
        return Err(CloudKeyError::Scope);
    }
    if let Some(token) = page_token
        && let Some(error) =
            decision::token_error(Some(token), seen_tokens.iter().any(|item| item == token))
    {
        return Err(error);
    }
    let token_capacity = match page_token {
        Some(token) => token
            .len()
            .checked_mul(3)
            .ok_or(CloudKeyError::TokenTooLong)?,
        None => 0,
    };
    let capacity = GCP_ASSET_LIST_ENDPOINT
        .len()
        .checked_add(project_number.len())
        .and_then(|size| size.checked_add(GCP_ASSET_LIST_SUFFIX.len()))
        .and_then(|size| size.checked_add(48))
        .and_then(|size| size.checked_add(token_capacity))
        .ok_or(CloudKeyError::TokenTooLong)?;
    let mut uri = String::with_capacity(capacity);
    uri.push_str(GCP_ASSET_LIST_ENDPOINT);
    uri.push_str(project_number);
    uri.push_str(GCP_ASSET_LIST_SUFFIX);
    uri.push_str("?pageSize=");
    uri.push_str(GCP_ASSET_PAGE_SIZE);
    uri.push_str("&contentType=");
    uri.push_str(GCP_ASSET_CONTENT_TYPE);
    if let Some(token) = page_token {
        uri.push_str("&pageToken=");
        encode_query_component(token, &mut uri);
    }
    Ok(GcpListRequest {
        method: "GET",
        uri,
        project_number: project_number.to_owned(),
    })
}

fn encode_query_component(value: &str, output: &mut String) {
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            output.push(char::from(byte));
        } else {
            output.push('%');
            output.push(hex_digit(byte >> 4));
            output.push(hex_digit(byte & 0x0f));
        }
    }
}

fn hex_digit(nibble: u8) -> char {
    match nibble {
        0 => '0',
        1 => '1',
        2 => '2',
        3 => '3',
        4 => '4',
        5 => '5',
        6 => '6',
        7 => '7',
        8 => '8',
        9 => '9',
        10 => 'A',
        11 => 'B',
        12 => 'C',
        13 => 'D',
        14 => 'E',
        15 => 'F',
        _ => '0',
    }
}

/// Classify transport responses and decode successful pages without interpreting tokens.
pub fn plan_gcp_http(
    selected: &[String],
    responses: &[GcpHttpResponse],
    max_pages: NonZeroU16,
) -> GcpCoverage {
    let mut planner = PagePlanner::new(selected, &[], max_pages);
    for (page_index, response) in responses.iter().enumerate() {
        if !decision::project_number_valid(&response.project_number) {
            planner.process(
                &GcpAssetPage {
                    project_number: response.project_number.clone(),
                    next_page_token: None,
                    assets: PageBody::Malformed,
                },
                page_index,
            );
            continue;
        }
        if let Some(outcome) = decision::response_failure(response.status) {
            planner.response_failure(&response.project_number, page_index, outcome);
            continue;
        }
        let page = parse_gcp_asset_page(&response.project_number, &response.body);
        planner.process(&page, page_index);
    }
    planner.finish()
}

pub fn collect_gcp_http<E>(
    selected: &[String],
    max_pages: NonZeroU16,
    mut get: impl FnMut(&GcpListRequest) -> Result<(u16, Vec<u8>), E>,
) -> GcpCoverage {
    let mut planner = PagePlanner::new(selected, &[], max_pages);
    let mut requested = BTreeSet::new();
    for project in selected {
        if !planner.selected_keys.contains_key(project) || !requested.insert(project.as_str()) {
            continue;
        }
        collect_project_http(project, max_pages, &mut get, &mut planner);
    }
    planner.finish()
}

fn collect_project_http<E>(
    project: &str,
    max_pages: NonZeroU16,
    get: &mut impl FnMut(&GcpListRequest) -> Result<(u16, Vec<u8>), E>,
    planner: &mut PagePlanner,
) {
    let mut token = None;
    let mut seen_tokens = Vec::new();
    for page_index in 0..usize::from(max_pages.get()) {
        let request = match build_gcp_list_request(project, token.as_deref(), &seen_tokens) {
            Ok(request) => request,
            Err(error) => {
                planner.reject_request_error(project, error);
                break;
            }
        };
        let (status, body) = match get(&request) {
            Ok(response) => response,
            Err(_) => {
                planner.transport_failure(project, page_index);
                break;
            }
        };
        if let Some(request_token) = token.take() {
            seen_tokens.push(request_token);
        }
        if let Some(outcome) = decision::response_failure(status) {
            planner.response_failure(project, page_index, outcome);
            break;
        }
        let page = parse_gcp_asset_page(project, &body);
        planner.process(&page, page_index);
        token = page.next_page_token;
        if planner.should_skip(project) {
            break;
        }
    }
}

/// Decode one successful Cloud Asset list response without losing its continuation token.
pub fn parse_gcp_asset_page(project_number: &str, body: &[u8]) -> GcpAssetPage {
    if !decision::project_number_valid(project_number) || body.len() > MAX_ASSET_RESPONSE_BYTES {
        return GcpAssetPage {
            project_number: project_number.to_owned(),
            next_page_token: None,
            assets: PageBody::Malformed,
        };
    }
    decode_asset_page(project_number, body)
}

fn decode_asset_page(project_number: &str, body: &[u8]) -> GcpAssetPage {
    match serde_json::from_slice::<AssetListWire>(body) {
        Ok(response) if response.assets.len() <= MAX_ASSETS_PER_PAGE => GcpAssetPage {
            project_number: project_number.to_owned(),
            next_page_token: response.next_page_token,
            assets: PageBody::Rows(response.assets.into_iter().map(asset_from_wire).collect()),
        },
        Ok(_) | Err(_) => GcpAssetPage {
            project_number: project_number.to_owned(),
            next_page_token: None,
            assets: PageBody::Malformed,
        },
    }
}

fn asset_from_wire(asset: AssetWire) -> NativeAsset {
    NativeAsset {
        location: asset.resource.location,
        kind: asset.asset_type,
        id: asset.name,
        labels: asset.resource.labels,
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AssetListWire {
    #[serde(default)]
    next_page_token: Option<String>,
    #[serde(default)]
    assets: Vec<AssetWire>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AssetWire {
    name: String,
    asset_type: String,
    resource: AssetResourceWire,
}

#[derive(Deserialize)]
struct AssetResourceWire {
    location: String,
    #[serde(default, deserialize_with = "deserialize_present_value")]
    labels: Option<serde_json::Value>,
}

fn deserialize_present_value<'de, D>(deserializer: D) -> Result<Option<serde_json::Value>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    serde_json::Value::deserialize(deserializer).map(Some)
}

/// Evaluate selected project pages atomically, preserving exact provider names and scope outcomes.
pub fn plan_gcp(
    selected: &[String],
    pages: &[GcpAssetPage],
    denied: &[String],
    max_pages: NonZeroU16,
) -> GcpCoverage {
    let mut planner = PagePlanner::new(selected, denied, max_pages);
    for (page_index, page) in pages.iter().enumerate() {
        planner.process(page, page_index);
    }
    planner.finish()
}

struct InitializedScopes {
    scopes: Vec<SelectedScope>,
    selected_keys: BTreeMap<String, usize>,
    invalid_selected: BTreeSet<String>,
    errors: Vec<(String, CloudKeyError)>,
}

fn initialize_scopes(selected: &[String]) -> InitializedScopes {
    let mut scopes = Vec::new();
    let mut selected_keys = BTreeMap::new();
    let mut invalid_selected = BTreeSet::new();
    let mut errors = Vec::new();
    let mut seen_selected = BTreeSet::new();
    for (index, raw) in selected.iter().enumerate() {
        if !seen_selected.insert(raw.clone()) {
            continue;
        }
        let key = selection_key(raw, index);
        let valid = decision::project_number_valid(raw);
        let outcome = if valid {
            ScopeOutcome::Unobserved
        } else {
            ScopeOutcome::Failed
        };
        if !valid {
            invalid_selected.insert(raw.clone());
            errors.push((key.clone(), CloudKeyError::Scope));
        } else {
            selected_keys.insert(raw.clone(), scopes.len());
        }
        scopes.push(SelectedScope {
            key,
            raw: raw.clone(),
            valid,
            outcome,
            accepted_pages: 0,
            outstanding_token: false,
            denied: false,
            stopped: !valid,
            seen_tokens: BTreeSet::new(),
        });
    }
    InitializedScopes {
        scopes,
        selected_keys,
        invalid_selected,
        errors,
    }
}

fn selection_key(raw: &str, index: usize) -> String {
    if printable_scope_key(raw) {
        raw.to_owned()
    } else {
        format!("invalid-selection#{index}")
    }
}

fn unselected_page_key(raw: &str, index: usize) -> String {
    if decision::project_number_valid(raw) && printable_scope_key(raw) {
        raw.to_owned()
    } else {
        format!("unselected#{index}")
    }
}

fn printable_scope_key(raw: &str) -> bool {
    raw.len() <= 64
        && !raw.starts_with("invalid-selection#")
        && !raw.starts_with("unselected#")
        && raw.bytes().all(|byte| (0x20..=0x7e).contains(&byte))
}

impl PagePlanner {
    fn new(selected: &[String], denied: &[String], max_pages: NonZeroU16) -> Self {
        let InitializedScopes {
            mut scopes,
            selected_keys,
            invalid_selected,
            errors,
        } = initialize_scopes(selected);
        for state in &mut scopes {
            state.denied = state.valid && denied.iter().any(|project| project == &state.raw);
            state.outcome = decision::initial_scope_outcome(state.valid, state.denied);
            state.stopped = !state.valid || state.denied;
        }
        Self {
            selected_keys,
            invalid_selected,
            max_pages: usize::from(max_pages.get()),
            scopes,
            assets: Vec::new(),
            resources: Vec::new(),
            unique: BTreeSet::new(),
            errors,
        }
    }

    fn reject_request_error(&mut self, project: &str, error: CloudKeyError) {
        let Some(index) = self.selected_keys.get(project).copied() else {
            return;
        };
        let Self { scopes, errors, .. } = self;
        if let Some(state) = scopes.get_mut(index) {
            reject_page(state, errors, error);
        }
    }

    fn response_failure(&mut self, project: &str, page_index: usize, outcome: ScopeOutcome) {
        match outcome {
            ScopeOutcome::Inaccessible => self.deny_response(project, page_index),
            ScopeOutcome::Failed => self.transport_failure(project, page_index),
            ScopeOutcome::Complete
            | ScopeOutcome::Partial
            | ScopeOutcome::Unsupported
            | ScopeOutcome::Unobserved => {}
        }
    }

    fn record_unselected(&mut self, project: &str, page_index: usize) {
        if self.invalid_selected.contains(project) {
            return;
        }
        let key = unselected_page_key(project, page_index);
        self.record_mismatch(key);
    }

    fn record_mismatch(&mut self, key: String) {
        self.errors.push((key, CloudKeyError::ScopeMismatch));
    }

    fn record_denied_page(&mut self, project: &str) {
        let Some(index) = self.selected_keys.get(project).copied() else {
            return;
        };
        let Some(state) = self.scopes.get(index) else {
            return;
        };
        self.record_mismatch(state.key.clone());
    }

    fn should_skip(&self, project: &str) -> bool {
        self.selected_keys
            .get(project)
            .and_then(|index| self.scopes.get(*index))
            .is_some_and(|state| state.stopped)
    }

    fn deny_response(&mut self, project: &str, page_index: usize) {
        let Some(index) = self.selected_keys.get(project).copied() else {
            self.record_unselected(project, page_index);
            return;
        };
        let Some(state) = self.scopes.get(index) else {
            return;
        };
        if !state.valid
            || matches!(
                state.outcome,
                ScopeOutcome::Inaccessible | ScopeOutcome::Complete
            )
        {
            return;
        }
        self.stop_scope(project, page_index, ScopeOutcome::Inaccessible);
    }

    fn transport_failure(&mut self, project: &str, page_index: usize) {
        let Some(index) = self.selected_keys.get(project).copied() else {
            self.record_unselected(project, page_index);
            return;
        };
        if self.scopes.get(index).is_some_and(|state| state.stopped) {
            return;
        }
        self.stop_scope(project, page_index, ScopeOutcome::Failed);
    }

    fn stop_scope(&mut self, project: &str, _page_index: usize, outcome: ScopeOutcome) {
        let Some(index) = self.selected_keys.get(project).copied() else {
            return;
        };
        let Some(state) = self.scopes.get_mut(index) else {
            return;
        };
        state.outcome = outcome;
        state.denied = outcome == ScopeOutcome::Inaccessible;
        state.outstanding_token = false;
        state.stopped = true;
        if outcome == ScopeOutcome::Inaccessible {
            let key = state.key.as_str();
            self.assets.retain(|asset| asset.scope() != key);
            self.resources
                .retain(|resource| resource.key.scope() != key);
            self.unique.retain(|asset| asset.scope() != key);
        }
    }

    fn finish(mut self) -> GcpCoverage {
        for state in &mut self.scopes {
            if state.valid && state.outstanding_token && state.outcome == ScopeOutcome::Unobserved {
                state.outcome = ScopeOutcome::Partial;
            }
        }
        let scopes: BTreeMap<_, _> = self
            .scopes
            .into_iter()
            .map(|state| (state.key, state.outcome))
            .collect();
        let resources = self
            .resources
            .into_iter()
            .filter(|resource| scopes.get(resource.key.scope()) == Some(&ScopeOutcome::Complete))
            .collect();
        GcpCoverage {
            assets: self.assets,
            resources,
            scopes,
            errors: self.errors,
        }
    }

    fn process(&mut self, page: &GcpAssetPage, page_index: usize) {
        let Some(scope_index) = self.selected_keys.get(&page.project_number).copied() else {
            self.record_unselected(&page.project_number, page_index);
            return;
        };
        if self.should_skip(&page.project_number) {
            let denied = self
                .selected_keys
                .get(&page.project_number)
                .and_then(|index| self.scopes.get(*index))
                .is_some_and(|state| state.outcome == ScopeOutcome::Inaccessible);
            if denied {
                self.record_denied_page(&page.project_number);
            }
            return;
        }
        self.process_selected(page, scope_index);
    }

    fn process_selected(&mut self, page: &GcpAssetPage, scope_index: usize) {
        let Some(state) = self.scopes.get_mut(scope_index) else {
            return;
        };
        if !decision::admit_page(state.valid, state.denied, state.stopped) {
            return;
        }
        if state.accepted_pages >= self.max_pages {
            state.outcome = ScopeOutcome::Partial;
            state.outstanding_token = true;
            state.stopped = true;
            return;
        }
        let repeated = page
            .next_page_token
            .as_ref()
            .is_some_and(|token| state.seen_tokens.contains(token));
        if let Some(error) = decision::token_error(page.next_page_token.as_deref(), repeated) {
            reject_page(state, &mut self.errors, error);
            return;
        }
        if let Some(token) = &page.next_page_token {
            state.seen_tokens.insert(token.clone());
        }
        let PageBody::Rows(rows) = &page.assets else {
            reject_page(state, &mut self.errors, CloudKeyError::RowShape);
            return;
        };
        let page_keys = match checked_page_keys(&page.project_number, rows) {
            Ok(keys) => keys,
            Err(error) => {
                reject_page(state, &mut self.errors, error);
                return;
            }
        };
        let Some(next_pages) = state.accepted_pages.checked_add(1) else {
            reject_page(state, &mut self.errors, CloudKeyError::RowShape);
            return;
        };
        state.accepted_pages = next_pages;
        for (row, key) in rows.iter().zip(page_keys) {
            if self.unique.insert(key.clone()) {
                self.assets.push(key.clone());
            }
            self.resources.push(GcpObservedAsset {
                key,
                labels: row.labels.clone(),
            });
        }
        state.outstanding_token = page.next_page_token.is_some();
        state.stopped = page.next_page_token.is_none() || state.accepted_pages >= self.max_pages;
        state.outcome = match decision::page_outcome(
            page.next_page_token.is_none(),
            state.accepted_pages,
            self.max_pages,
        ) {
            Some(outcome @ (ScopeOutcome::Complete | ScopeOutcome::Partial)) => outcome,
            _ => state.outcome,
        };
    }
}

fn checked_page_keys(
    project_number: &str,
    rows: &[NativeAsset],
) -> Result<Vec<CloudResourceKey>, CloudKeyError> {
    if rows.len() > MAX_ASSETS_PER_PAGE {
        return Err(CloudKeyError::RowShape);
    }
    rows.iter()
        .map(|row| {
            key_from_parts(
                Some("gcp"),
                project_number,
                &row.location,
                &row.kind,
                &row.id,
            )
        })
        .collect()
}

fn reject_page(
    state: &mut SelectedScope,
    errors: &mut Vec<(String, CloudKeyError)>,
    error: CloudKeyError,
) {
    state.outcome = ScopeOutcome::Failed;
    state.outstanding_token = false;
    state.stopped = true;
    errors.push((state.key.clone(), error));
}

#[cfg(test)]
#[path = "m03/tests.rs"]
mod tests;
