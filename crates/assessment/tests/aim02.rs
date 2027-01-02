#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use std::{collections::VecDeque, future::Future, num::NonZeroU16};

use inventory_assessment::{
    AZURE_RESOURCE_GRAPH_ENDPOINT, AzureAdapterError, AzureCoverage, AzureGraphRequest,
    AzureGraphResponse, AzureGraphTransport, AzureObservedResource, AzurePage, CloudKeyError,
    CloudResourceKey, CloudResourceParts, MAX_AZURE_PAGE_ROWS, MAX_AZURE_PAGES,
    MAX_AZURE_RESPONSE_BYTES, NativeRow, PageBody, azure_graph_request, parse_azure_graph_page,
    plan_azure, read_azure_graph,
};
use inventory_core::inventory::ScopeOutcome;
use serde_json::Value;

const S1: &str = "6f1c2a3e-0000-4000-8000-000000000001";
const S2: &str = "6f1c2a3e-0000-4000-8000-000000000002";
const S3: &str = "6f1c2a3e-0000-4000-8000-000000000003";
const VM: &str = "Microsoft.Compute/virtualMachines";

fn page(subscription: &str, token: Option<&str>, rows: Vec<NativeRow>) -> AzurePage {
    AzurePage {
        subscription: subscription.to_owned(),
        skip_token: token.map(str::to_owned),
        rows: PageBody::Rows(rows),
    }
}

fn row(scope: &str, name: &str) -> NativeRow {
    NativeRow {
        location: "eastus".to_owned(),
        kind: VM.to_owned(),
        id: format!("/subscriptions/{scope}/resourceGroups/rg1/providers/{VM}/{name}"),
    }
}

fn selected(scopes: &[&str]) -> Vec<String> {
    scopes.iter().map(|scope| (*scope).to_owned()).collect()
}

fn limit(value: u16) -> NonZeroU16 {
    match NonZeroU16::new(value) {
        Some(limit) => limit,
        None => NonZeroU16::MIN,
    }
}

fn key(scope: &str, name: &str) -> Result<CloudResourceKey, CloudKeyError> {
    CloudResourceKey::from_parts_in_partition(&CloudResourceParts {
        provider: Some("azure"),
        partition: inventory_fleet_core::Partition::Aws,
        scope,
        location: "eastus",
        kind: VM,
        id: &row(scope, name).id,
    })
}

fn global_key(scope: &str, name: &str) -> Result<CloudResourceKey, CloudKeyError> {
    CloudResourceKey::from_parts_in_partition(&CloudResourceParts {
        provider: Some("azure"),
        partition: inventory_fleet_core::Partition::Aws,
        scope,
        location: "global",
        kind: VM,
        id: &row(scope, name).id,
    })
}

fn response(status: u16, body: &[u8]) -> AzureGraphResponse {
    AzureGraphResponse {
        status,
        body: body.to_vec(),
    }
}

fn json_page(
    ids: &[&str],
    token: Option<&str>,
    extended: bool,
) -> Result<Vec<u8>, serde_json::Error> {
    let mut records = Vec::with_capacity(ids.len());
    for id in ids {
        let mut record = serde_json::Map::new();
        record.insert("id".to_owned(), Value::String((*id).to_owned()));
        record.insert("type".to_owned(), Value::String(VM.to_owned()));
        record.insert("location".to_owned(), Value::String("eastus".to_owned()));
        record.insert("tags".to_owned(), serde_json::json!({"app": "checkout"}));
        if extended {
            record.insert(
                "extendedLocation".to_owned(),
                serde_json::json!({"name": "edge"}),
            );
        }
        records.push(Value::Object(record));
    }
    let mut value = serde_json::Map::new();
    value.insert("data".to_owned(), Value::Array(records));
    if let Some(present_token) = token {
        value.insert(
            "$skipToken".to_owned(),
            Value::String(present_token.to_owned()),
        );
    }
    serde_json::to_vec(&Value::Object(value))
}

struct ScriptedTransport {
    responses: VecDeque<Result<Option<AzureGraphResponse>, ()>>,
    requests: Vec<AzureGraphRequest>,
}

impl ScriptedTransport {
    fn new(responses: impl IntoIterator<Item = Result<Option<AzureGraphResponse>, ()>>) -> Self {
        Self {
            responses: responses.into_iter().collect(),
            requests: Vec::new(),
        }
    }
}

impl AzureGraphTransport for ScriptedTransport {
    type Error = ();

    fn send(
        &mut self,
        request: AzureGraphRequest,
    ) -> impl Future<Output = Result<Option<AzureGraphResponse>, Self::Error>> + Send {
        self.requests.push(request);
        let response = match self.responses.pop_front() {
            Some(response) => response,
            None => Ok(None),
        };
        async move { response }
    }
}
async fn assert_adverse_capture_is_withheld_then_recovered(
    second_response: Option<AzureGraphResponse>,
    max_pages: u16,
    expected_outcome: ScopeOutcome,
    expected_adapter_error: Option<AzureAdapterError>,
    expected_row_error: Option<CloudKeyError>,
) -> Result<(), Box<dyn std::error::Error>> {
    let first = json_page(&[&row(S1, "vm-a").id], Some("t1"), true)?;
    let mut responses = vec![Ok(Some(response(200, &first)))];
    if let Some(next) = second_response {
        responses.push(Ok(Some(next)));
    }
    let mut transport = ScriptedTransport::new(responses);
    let adverse = read_azure_graph(&mut transport, &selected(&[S1]), limit(max_pages)).await;
    assert_eq!(adverse.rows, vec![key(S1, "vm-a")?]);
    assert_eq!(adverse.scopes.get(S1), Some(&expected_outcome));
    assert_eq!(
        adverse.adapter_errors.get(S1).copied(),
        expected_adapter_error
    );
    assert_eq!(
        adverse.errors,
        expected_row_error.map_or_else(Vec::new, |error| vec![(S1.to_owned(), error)]),
    );
    assert!(!adverse.is_complete());
    assert!(adverse.captured_bodies.is_empty());
    assert!(adverse.resources.is_empty());

    let recovery_body = json_page(&[&row(S1, "vm-recovered").id], None, true)?;
    let mut recovery_transport = ScriptedTransport::new([Ok(Some(response(200, &recovery_body)))]);
    let recovered = read_azure_graph(&mut recovery_transport, &selected(&[S1]), limit(4)).await;
    assert_eq!(recovered.scopes.get(S1), Some(&ScopeOutcome::Complete));
    assert!(recovered.is_complete());
    assert_eq!(recovered.rows, vec![key(S1, "vm-recovered")?]);
    assert_eq!(recovered.resources.len(), 1);
    assert_eq!(
        recovered
            .resources
            .first()
            .and_then(|resource| resource.tags.as_ref()),
        Some(&serde_json::json!({"app": "checkout"}))
    );
    assert_eq!(
        recovered
            .resources
            .first()
            .and_then(|resource| resource.extended_location.as_ref()),
        Some(&serde_json::json!({"name": "edge"}))
    );
    assert!(recovered.captured_bodies.contains_key(S1));
    Ok(())
}

fn assert_two_page_complete(coverage: &AzureCoverage) -> Result<(), CloudKeyError> {
    assert_eq!(
        coverage.rows,
        vec![key(S1, "vm-a")?, key(S1, "vm-b")?, key(S1, "vm-c")?]
    );
    assert_eq!(coverage.scopes.get(S1), Some(&ScopeOutcome::Complete));
    assert!(coverage.errors.is_empty());
    assert!(coverage.is_complete());
    Ok(())
}

#[test]
fn public_plan_deduplicates_full_keys_and_keeps_scope_separate() -> Result<(), CloudKeyError> {
    let pages = [
        page(S1, Some("t1"), vec![row(S1, "vm-a"), row(S1, "vm-b")]),
        page(S1, None, vec![row(S1, "vm-b"), row(S1, "vm-c")]),
    ];
    assert_two_page_complete(&plan_azure(&selected(&[S1]), &pages, limit(4)))?;

    let other_scope = plan_azure(
        &selected(&[S1, S2]),
        &[
            page(S1, None, vec![row(S1, "vm-a")]),
            page(S2, None, vec![row(S2, "vm-a")]),
        ],
        limit(4),
    );
    assert_eq!(other_scope.rows.len(), 2);
    assert_ne!(other_scope.rows.first(), other_scope.rows.get(1));
    Ok(())
}

#[test]
fn global_location_is_valid_and_deduplicated_by_full_key() -> Result<(), CloudKeyError> {
    let mut global = row(S1, "vm-global");
    global.location = "global".to_owned();
    let coverage = plan_azure(
        &selected(&[S1]),
        &[
            page(S1, Some("t1"), vec![global.clone()]),
            page(S1, None, vec![global]),
        ],
        limit(4),
    );
    assert_eq!(coverage.rows, vec![global_key(S1, "vm-global")?]);
    assert_eq!(coverage.scopes.get(S1), Some(&ScopeOutcome::Complete));
    Ok(())
}

#[test]
fn planner_keeps_missing_empty_and_unselected_distinct() {
    let empty_complete = plan_azure(&selected(&[S1]), &[page(S1, None, Vec::new())], limit(4));
    assert_eq!(empty_complete.scopes.get(S1), Some(&ScopeOutcome::Complete));
    assert!(empty_complete.rows.is_empty());
    assert!(empty_complete.is_complete());

    let missing = plan_azure(
        &selected(&[S1, S2]),
        &[page(S1, None, vec![row(S1, "vm-a")])],
        limit(4),
    );
    let unobserved = plan_azure(&selected(&[S1]), &[], limit(4));
    assert_eq!(unobserved.scopes.get(S1), Some(&ScopeOutcome::Unobserved));
    assert!(!unobserved.is_complete());
    assert_eq!(missing.scopes.get(S2), Some(&ScopeOutcome::Unobserved));
    assert!(!missing.is_complete());

    let mismatch = plan_azure(
        &selected(&[S1]),
        &[page(S3, None, vec![row(S3, "vm-a")])],
        limit(4),
    );
    assert_eq!(mismatch.scopes.get(S1), Some(&ScopeOutcome::Unobserved));
    assert_eq!(
        mismatch.errors,
        vec![(S3.to_owned(), CloudKeyError::ScopeMismatch)]
    );
    assert!(mismatch.rows.is_empty());

    let no_selection = plan_azure(&[], &[page(S1, None, vec![row(S1, "vm-a")])], limit(4));
    assert!(no_selection.scopes.is_empty());
    assert_eq!(
        no_selection.errors,
        vec![(S1.to_owned(), CloudKeyError::ScopeMismatch)]
    );
}

#[test]
fn tokens_pages_and_terminal_state_follow_limits() -> Result<(), CloudKeyError> {
    let cycle = plan_azure(
        &selected(&[S1]),
        &[
            page(S1, Some("opaque / token"), vec![row(S1, "vm-a")]),
            page(S1, Some("opaque / token"), vec![row(S1, "vm-b")]),
        ],
        limit(4),
    );
    assert_eq!(cycle.scopes.get(S1), Some(&ScopeOutcome::Failed));
    assert_eq!(
        cycle.errors,
        vec![(S1.to_owned(), CloudKeyError::TokenCycle)]
    );
    assert_eq!(cycle.rows, vec![key(S1, "vm-a")?]);

    let long = "x".repeat(4097);
    let rejected = plan_azure(
        &selected(&[S1]),
        &[page(S1, Some(&long), vec![row(S1, "vm-a")])],
        limit(4),
    );
    assert_eq!(
        rejected.errors,
        vec![(S1.to_owned(), CloudKeyError::TokenTooLong)]
    );
    assert!(rejected.rows.is_empty());

    let empty = plan_azure(
        &selected(&[S1]),
        &[page(S1, Some(""), vec![row(S1, "vm-a")])],
        limit(4),
    );
    assert_eq!(
        empty.errors,
        vec![(S1.to_owned(), CloudKeyError::TokenEmpty)]
    );
    assert!(empty.rows.is_empty());

    let exhausted = plan_azure(
        &selected(&[S1]),
        &[page(S1, Some("t1"), vec![row(S1, "vm-a")])],
        limit(4),
    );
    assert_eq!(exhausted.scopes.get(S1), Some(&ScopeOutcome::Partial));
    assert_eq!(exhausted.rows, vec![key(S1, "vm-a")?]);
    assert!(exhausted.errors.is_empty());

    let limited = plan_azure(
        &selected(&[S1]),
        &[page(S1, Some("t1"), vec![row(S1, "vm-a"), row(S1, "vm-b")])],
        limit(1),
    );
    assert_eq!(limited.scopes.get(S1), Some(&ScopeOutcome::Partial));
    assert_eq!(limited.rows.len(), 2);

    let terminal = plan_azure(
        &selected(&[S1]),
        &[
            page(S1, None, vec![row(S1, "vm-a")]),
            page(S1, Some(&long), vec![row(S1, "vm-b")]),
        ],
        limit(1),
    );
    assert_eq!(terminal.scopes.get(S1), Some(&ScopeOutcome::Complete));
    assert_eq!(terminal.rows, vec![key(S1, "vm-a")?]);
    assert!(terminal.errors.is_empty());
    Ok(())
}

#[test]
fn rejected_pages_are_atomic_and_invalid_selection_does_not_mismatch() -> Result<(), CloudKeyError>
{
    let invalid_row = NativeRow {
        location: "East US".to_owned(),
        ..row(S1, "vm-x")
    };
    let rejected = plan_azure(
        &selected(&[S1]),
        &[
            page(S1, Some("t1"), vec![row(S1, "vm-a")]),
            page(S1, None, vec![row(S1, "vm-b"), invalid_row]),
        ],
        limit(4),
    );
    assert_eq!(rejected.scopes.get(S1), Some(&ScopeOutcome::Failed));
    assert_eq!(
        rejected.errors,
        vec![(S1.to_owned(), CloudKeyError::Location)]
    );
    assert_eq!(rejected.rows, vec![key(S1, "vm-a")?]);
    let terminal_then_bad = plan_azure(
        &selected(&[S1]),
        &[
            page(S1, None, vec![row(S1, "vm-a")]),
            AzurePage {
                subscription: S1.to_owned(),
                skip_token: Some("".to_owned()),
                rows: PageBody::Malformed,
            },
        ],
        limit(4),
    );
    assert_eq!(
        terminal_then_bad.scopes.get(S1),
        Some(&ScopeOutcome::Complete)
    );
    assert!(terminal_then_bad.errors.is_empty());
    assert_eq!(terminal_then_bad.rows, vec![key(S1, "vm-a")?]);

    let malformed = plan_azure(
        &selected(&[S1]),
        &[AzurePage {
            subscription: S1.to_owned(),
            skip_token: None,
            rows: PageBody::Malformed,
        }],
        limit(4),
    );
    assert_eq!(
        malformed.errors,
        vec![(S1.to_owned(), CloudKeyError::RowShape)]
    );
    assert!(malformed.rows.is_empty());

    let invalid_scope = "6f1c2a3e-0000-4000-8000-00000000001";
    let invalid = plan_azure(
        &selected(&[invalid_scope]),
        &[page(invalid_scope, None, vec![row(invalid_scope, "vm-a")])],
        limit(4),
    );
    assert_eq!(
        invalid.scopes.get(invalid_scope),
        Some(&ScopeOutcome::Failed)
    );
    assert_eq!(
        invalid.errors,
        vec![(invalid_scope.to_owned(), CloudKeyError::Scope)]
    );
    Ok(())
}

#[test]
fn mismatched_native_subscription_rejects_the_atomic_page_before_publication()
-> Result<(), CloudKeyError> {
    let mismatched_row = NativeRow {
        id: format!("/subscriptions/{S2}/resourceGroups/rg1/providers/{VM}/vm-foreign"),
        ..row(S1, "vm-a")
    };
    let coverage = plan_azure(
        &selected(&[S1]),
        &[page(S1, None, vec![row(S1, "vm-valid"), mismatched_row])],
        limit(4),
    );
    assert!(coverage.rows.is_empty());
    assert_eq!(coverage.scopes.get(S1), Some(&ScopeOutcome::Failed));
    assert_eq!(
        coverage.errors,
        vec![(S1.to_owned(), CloudKeyError::ScopeMismatch)]
    );
    assert!(!coverage.is_complete());
    Ok(())
}

#[tokio::test]
async fn consuming_caller_rejects_native_subscription_mismatch_without_capture()
-> Result<(), Box<dyn std::error::Error>> {
    let foreign_id = format!("/subscriptions/{S2}/resourceGroups/rg1/providers/{VM}/vm-foreign");
    let body = json_page(&[&foreign_id], None, false)?;
    let mut transport = ScriptedTransport::new([Ok(Some(response(200, &body)))]);
    let coverage = read_azure_graph(&mut transport, &selected(&[S1]), limit(4)).await;
    assert!(coverage.rows.is_empty());
    assert_eq!(coverage.scopes.get(S1), Some(&ScopeOutcome::Failed));
    assert_eq!(
        coverage.errors,
        vec![(S1.to_owned(), CloudKeyError::ScopeMismatch)]
    );
    assert!(coverage.captured_bodies.is_empty());
    Ok(())
}

#[test]
fn malformed_page_token_is_preserved_for_token_first_rejection() -> Result<(), CloudKeyError> {
    let long_token = "x".repeat(4097);
    let page = AzurePage {
        subscription: S1.to_owned(),
        skip_token: Some(long_token),
        rows: PageBody::Malformed,
    };
    let coverage = plan_azure(&selected(&[S1]), &[page], limit(4));
    assert_eq!(
        coverage.errors,
        vec![(S1.to_owned(), CloudKeyError::TokenTooLong)]
    );
    assert_eq!(coverage.scopes.get(S1), Some(&ScopeOutcome::Failed));
    assert!(coverage.rows.is_empty());
    Ok(())
}

#[test]
fn parser_enforces_exact_row_count_boundary() -> Result<(), Box<dyn std::error::Error>> {
    let record = serde_json::json!({
        "id": row(S1, "vm-a").id,
        "type": VM,
        "location": "eastus",
    });
    let exact = serde_json::json!({"data": vec![record.clone(); usize::from(MAX_AZURE_PAGE_ROWS)]});
    let exact_bytes = serde_json::to_vec(&exact)?;
    assert!(
        matches!(parse_azure_graph_page(S1, &exact_bytes).rows, PageBody::Rows(rows) if rows.len() == usize::from(MAX_AZURE_PAGE_ROWS))
    );

    let over = serde_json::json!({"data": vec![record; usize::from(MAX_AZURE_PAGE_ROWS) + 1]});
    let over_bytes = serde_json::to_vec(&over)?;
    assert_eq!(
        parse_azure_graph_page(S1, &over_bytes).rows,
        PageBody::Malformed
    );
    Ok(())
}

#[test]
fn parser_requires_rows_as_full_strings_and_preserves_full_native_ids()
-> Result<(), Box<dyn std::error::Error>> {
    let native_id = format!("/subscriptions/{S1}/resourceGroups/rg1/providers/{VM}/vm-a");
    let body = serde_json::json!({
        "data": [{"id": native_id, "type": VM, "location": "eastus", "tags": {"app": "x"}, "extendedLocation": {"name": "edge"}, "ignored": true}],
        "$skipToken": "opaque / token",
    });
    let bytes = serde_json::to_vec(&body)?;
    let parsed = parse_azure_graph_page(S1, &bytes);
    assert_eq!(parsed.skip_token.as_deref(), Some("opaque / token"));
    assert_eq!(parsed.rows, PageBody::Rows(vec![row(S1, "vm-a")]));

    for malformed in [
        br#"{}"#.as_slice(),
        br#"{"data":[{"id":"x","type":"Microsoft.Compute/virtualMachines"}]}"#.as_slice(),
        br#"{"data":[{"id":"x","type":"Microsoft.Compute/virtualMachines","location":1}]}"#
            .as_slice(),
        br#"{"data":[],"$skipToken":1}"#.as_slice(),
    ] {
        assert_eq!(
            parse_azure_graph_page(S1, malformed).rows,
            PageBody::Malformed
        );
    }
    let malformed_with_token =
        parse_azure_graph_page(S1, br#"{"data":[{"id":"x"}],"$skipToken":"repeat"}"#);
    assert_eq!(malformed_with_token.rows, PageBody::Malformed);
    assert_eq!(malformed_with_token.skip_token.as_deref(), Some("repeat"));
    Ok(())
}

#[tokio::test]
async fn caller_preserves_native_facet_values_and_absence() -> Result<(), Box<dyn std::error::Error>>
{
    let body = serde_json::json!({
        "data": [
            {
                "id": row(S1, "tags-absent").id,
                "type": VM,
                "location": "eastus",
                "extendedLocation": null,
            },
            {
                "id": row(S1, "tags-empty").id,
                "type": VM,
                "location": "eastus",
                "tags": {},
            },
            {
                "id": row(S1, "tags-mixed").id,
                "type": VM,
                "location": "eastus",
                "tags": {"CaseKey": "value", "number": 7},
            },
            {
                "id": row(S1, "tags-null").id,
                "type": VM,
                "location": "eastus",
                "tags": null,
            },
        ],
    });
    let bytes = serde_json::to_vec(&body)?;
    let mut transport = ScriptedTransport::new([Ok(Some(response(200, &bytes)))]);
    let coverage = read_azure_graph(&mut transport, &selected(&[S1]), limit(4)).await;
    assert_eq!(coverage.scopes.get(S1), Some(&ScopeOutcome::Complete));
    assert_eq!(
        coverage.resources,
        vec![
            AzureObservedResource {
                key: key(S1, "tags-absent")?,
                tags: None,
                extended_location: Some(Value::Null),
            },
            AzureObservedResource {
                key: key(S1, "tags-empty")?,
                tags: Some(serde_json::json!({})),
                extended_location: None,
            },
            AzureObservedResource {
                key: key(S1, "tags-mixed")?,
                tags: Some(serde_json::json!({"CaseKey": "value", "number": 7})),
                extended_location: None,
            },
            AzureObservedResource {
                key: key(S1, "tags-null")?,
                tags: Some(Value::Null),
                extended_location: None,
            },
        ],
    );
    Ok(())
}

#[tokio::test]
async fn consuming_caller_valid_then_adverse_then_recovery_is_isolated()
-> Result<(), Box<dyn std::error::Error>> {
    let first = json_page(
        &[&row(S1, "vm-a").id, &row(S1, "vm-b").id],
        Some("opaque / token"),
        true,
    )?;
    let second = json_page(&[&row(S1, "vm-b").id, &row(S1, "vm-c").id], None, false)?;
    let mut successful = ScriptedTransport::new([
        Ok(Some(response(200, &first))),
        Ok(Some(response(200, &second))),
    ]);
    let result = read_azure_graph(&mut successful, &selected(&[S1]), limit(4)).await;
    assert_eq!(result.scopes.get(S1), Some(&ScopeOutcome::Complete));
    assert_eq!(
        result.rows,
        vec![key(S1, "vm-a")?, key(S1, "vm-b")?, key(S1, "vm-c")?]
    );
    assert_eq!(
        result.resources,
        vec![
            AzureObservedResource {
                key: key(S1, "vm-a")?,
                tags: Some(serde_json::json!({"app": "checkout"})),
                extended_location: Some(serde_json::json!({"name": "edge"})),
            },
            AzureObservedResource {
                key: key(S1, "vm-b")?,
                tags: Some(serde_json::json!({"app": "checkout"})),
                extended_location: Some(serde_json::json!({"name": "edge"})),
            },
            AzureObservedResource {
                key: key(S1, "vm-c")?,
                tags: Some(serde_json::json!({"app": "checkout"})),
                extended_location: None,
            },
        ],
    );
    let mismatched_body = json_page(&[&row(S2, "foreign-vm").id], None, false)?;
    let mut mismatched_transport =
        ScriptedTransport::new([Ok(Some(response(200, &mismatched_body)))]);
    let mismatched = read_azure_graph(&mut mismatched_transport, &selected(&[S1]), limit(4)).await;
    assert_eq!(mismatched.scopes.get(S1), Some(&ScopeOutcome::Failed));
    assert_eq!(
        mismatched.errors,
        vec![(S1.to_owned(), CloudKeyError::ScopeMismatch)]
    );
    assert!(mismatched.rows.is_empty());
    assert!(mismatched.resources.is_empty());
    assert!(!mismatched.is_complete());
    let captured: Value =
        serde_json::from_slice(result.captured_bodies.get(S1).ok_or("missing capture")?)?;
    let records = captured.as_array().ok_or("capture must be an array")?;
    assert_eq!(records.len(), 4);
    assert_eq!(
        records
            .get(0)
            .and_then(|record| record.get("id"))
            .and_then(Value::as_str),
        Some(row(S1, "vm-a").id.as_str())
    );
    assert_eq!(
        records
            .get(1)
            .and_then(|record| record.get("id"))
            .and_then(Value::as_str),
        Some(row(S1, "vm-b").id.as_str())
    );
    assert_eq!(
        records
            .get(1)
            .and_then(|record| record.get("native_fields"))
            .and_then(Value::as_array),
        Some(&vec![Value::String("extendedLocation".to_owned())])
    );
    assert_eq!(
        records
            .get(2)
            .and_then(|record| record.get("id"))
            .and_then(Value::as_str),
        Some(row(S1, "vm-b").id.as_str())
    );
    assert_eq!(
        records
            .get(2)
            .and_then(|record| record.get("native_fields"))
            .and_then(Value::as_array),
        Some(&Vec::new())
    );
    assert_eq!(
        records
            .get(2)
            .and_then(|record| record.get("tags"))
            .and_then(|tags| tags.get("app"))
            .and_then(Value::as_str),
        Some("checkout")
    );
    assert_eq!(
        records
            .get(3)
            .and_then(|record| record.get("id"))
            .and_then(Value::as_str),
        Some(row(S1, "vm-c").id.as_str())
    );
    assert_eq!(successful.requests.len(), 2);
    let first_request = successful.requests.first().ok_or("no initial request")?;
    assert_eq!(first_request.endpoint, AZURE_RESOURCE_GRAPH_ENDPOINT);
    assert_eq!(first_request.max_response_bytes, MAX_AZURE_RESPONSE_BYTES);
    let body: Value = serde_json::from_slice(&first_request.body)?;
    assert_eq!(
        body.get("subscriptions")
            .and_then(Value::as_array)
            .and_then(|items| items.first())
            .and_then(Value::as_str),
        Some(S1)
    );
    assert_eq!(
        body.get("options").and_then(|options| options.get("$top")),
        Some(&Value::from(MAX_AZURE_PAGE_ROWS))
    );
    assert!(
        body.get("query")
            .and_then(Value::as_str)
            .is_some_and(|query| query.starts_with("Resources | where subscriptionId == "))
    );

    let mut adverse = ScriptedTransport::new([Ok(None)]);
    let missing = read_azure_graph(&mut adverse, &selected(&[S1]), limit(4)).await;
    assert_eq!(missing.scopes.get(S1), Some(&ScopeOutcome::Failed));
    assert_eq!(
        missing.adapter_errors.get(S1),
        Some(&AzureAdapterError::MissingResponse)
    );
    assert!(missing.rows.is_empty());
    assert!(!missing.is_complete());

    let mut recovery = ScriptedTransport::new([Ok(Some(response(200, br#"{"data":[]}"#)))]);
    let empty = read_azure_graph(&mut recovery, &selected(&[S1]), limit(4)).await;
    assert_eq!(empty.scopes.get(S1), Some(&ScopeOutcome::Complete));
    assert!(empty.rows.is_empty());
    assert_eq!(
        empty.captured_bodies.get(S1).map(Vec::as_slice),
        Some(b"[]".as_slice())
    );
    assert!(empty.resources.is_empty());
    Ok(())
}

#[tokio::test]
async fn caller_forwards_opaque_response_token_and_stops_on_cycle()
-> Result<(), Box<dyn std::error::Error>> {
    let token = "opaque / response token";
    let first = json_page(&[&row(S1, "vm-token-a").id], Some(token), false)?;
    let second = json_page(&[&row(S1, "vm-token-b").id], None, false)?;
    let mut transport = ScriptedTransport::new([
        Ok(Some(response(200, &first))),
        Ok(Some(response(200, &second))),
    ]);
    let complete = read_azure_graph(&mut transport, &selected(&[S1]), limit(4)).await;
    assert_eq!(complete.scopes.get(S1), Some(&ScopeOutcome::Complete));
    assert_eq!(transport.requests.len(), 2);
    let initial = transport
        .requests
        .first()
        .ok_or("missing initial request")?;
    let next = transport
        .requests
        .get(1)
        .ok_or("missing continuation request")?;
    let initial_request: Value = serde_json::from_slice(&initial.body)?;
    let next_request: Value = serde_json::from_slice(&next.body)?;
    assert_eq!(
        initial_request
            .get("subscriptions")
            .and_then(Value::as_array)
            .and_then(|items| items.first())
            .and_then(Value::as_str),
        Some(S1)
    );
    assert_eq!(
        next_request
            .get("subscriptions")
            .and_then(Value::as_array)
            .and_then(|items| items.first())
            .and_then(Value::as_str),
        Some(S1)
    );
    assert_eq!(
        next_request
            .get("options")
            .and_then(|options| options.get("$skipToken"))
            .and_then(Value::as_str),
        Some(token)
    );
    for request in &transport.requests {
        let body: Value = serde_json::from_slice(&request.body)?;
        let expected = format!(
            "Resources | where subscriptionId == '{S1}' | project id, type, location, tags, extendedLocation"
        );
        assert_eq!(
            body.get("query").and_then(Value::as_str),
            Some(expected.as_str())
        );
    }

    let repeated = json_page(&[&row(S1, "vm-cycle").id], Some(token), true)?;
    let mut cyclic_transport = ScriptedTransport::new([
        Ok(Some(response(200, &first))),
        Ok(Some(response(200, &repeated))),
        Ok(Some(response(200, &second))),
    ]);
    let cyclic = read_azure_graph(&mut cyclic_transport, &selected(&[S1]), limit(4)).await;
    assert_eq!(cyclic.scopes.get(S1), Some(&ScopeOutcome::Failed));
    assert_eq!(
        cyclic.errors,
        vec![(S1.to_owned(), CloudKeyError::TokenCycle)]
    );
    assert_eq!(cyclic.rows, vec![key(S1, "vm-token-a")?]);
    assert!(cyclic.captured_bodies.is_empty());
    assert!(cyclic.resources.is_empty());
    assert_eq!(cyclic_transport.requests.len(), 2);
    Ok(())
}

#[tokio::test]
async fn caller_withholds_capture_on_adverse_outcomes_and_recovers_on_fresh_success()
-> Result<(), Box<dyn std::error::Error>> {
    let valid_body = json_page(&[&row(S1, "vm-valid").id], None, true)?;
    let mut valid_transport = ScriptedTransport::new([Ok(Some(response(200, &valid_body)))]);
    let valid = read_azure_graph(&mut valid_transport, &selected(&[S1]), limit(4)).await;
    assert_eq!(valid.scopes.get(S1), Some(&ScopeOutcome::Complete));
    assert_eq!(valid.resources.len(), 1);
    assert!(valid.captured_bodies.contains_key(S1));

    assert_adverse_capture_is_withheld_then_recovered(None, 1, ScopeOutcome::Partial, None, None)
        .await?;
    assert_adverse_capture_is_withheld_then_recovered(
        Some(response(503, b"{}")),
        4,
        ScopeOutcome::Failed,
        Some(AzureAdapterError::HttpStatus),
        None,
    )
    .await?;
    assert_adverse_capture_is_withheld_then_recovered(
        Some(response(403, b"{}")),
        4,
        ScopeOutcome::Inaccessible,
        Some(AzureAdapterError::HttpDenied),
        None,
    )
    .await?;
    assert_adverse_capture_is_withheld_then_recovered(
        Some(response(200, b"{")),
        4,
        ScopeOutcome::Failed,
        None,
        Some(CloudKeyError::RowShape),
    )
    .await?;
    Ok(())
}

#[tokio::test]
async fn capture_body_over_limit_is_preserved_without_truncation()
-> Result<(), Box<dyn std::error::Error>> {
    let mut body = serde_json::json!({
        "data": [{
            "id": row(S1, "vm-a").id,
            "type": VM,
            "location": "eastus",
            "tags": {"blob": ""},
        }],
    });
    let base = serde_json::to_vec(&body)?;
    let filler_len = MAX_AZURE_RESPONSE_BYTES.saturating_sub(base.len());
    body["data"][0]["tags"]["blob"] = Value::String("x".repeat(filler_len));
    let input = serde_json::to_vec(&body)?;
    assert_eq!(input.len(), MAX_AZURE_RESPONSE_BYTES);
    let mut transport = ScriptedTransport::new([Ok(Some(response(200, &input)))]);
    let coverage = read_azure_graph(&mut transport, &selected(&[S1]), limit(4)).await;
    assert_eq!(coverage.scopes.get(S1), Some(&ScopeOutcome::Complete));
    let capture = coverage.captured_bodies.get(S1).ok_or("missing capture")?;
    assert!(capture.len() > MAX_AZURE_RESPONSE_BYTES);
    let captured: Value = serde_json::from_slice(capture)?;
    assert_eq!(captured.as_array().map(Vec::len), Some(1));
    Ok(())
}

#[tokio::test]
async fn caller_maps_denied_and_oversized_responses_without_success() {
    let mut denied_transport = ScriptedTransport::new([Ok(Some(response(403, b"{}")))]);
    let denied = read_azure_graph(&mut denied_transport, &selected(&[S1]), limit(4)).await;
    assert_eq!(denied.scopes.get(S1), Some(&ScopeOutcome::Inaccessible));
    assert!(denied.rows.is_empty());
    assert!(!denied.is_complete());

    let too_big = vec![b' '; MAX_AZURE_RESPONSE_BYTES + 1];
    let mut oversized_transport = ScriptedTransport::new([Ok(Some(response(200, &too_big)))]);
    let oversized = read_azure_graph(&mut oversized_transport, &selected(&[S1]), limit(4)).await;
    assert_eq!(oversized.scopes.get(S1), Some(&ScopeOutcome::Failed));
    assert_eq!(
        oversized.adapter_errors.get(S1),
        Some(&AzureAdapterError::ResponseTooLarge)
    );
    assert!(oversized.rows.is_empty());
}

#[tokio::test]
async fn caller_stops_after_page_limit_and_keeps_accepted_rows_partial()
-> Result<(), Box<dyn std::error::Error>> {
    let first = json_page(&[&row(S1, "vm-a").id], Some("t1"), false)?;
    let second = json_page(&[&row(S1, "vm-b").id], Some("t2"), false)?;
    let mut transport = ScriptedTransport::new([
        Ok(Some(response(200, &first))),
        Ok(Some(response(200, &second))),
    ]);
    let coverage = read_azure_graph(&mut transport, &selected(&[S1]), limit(2)).await;
    assert_eq!(coverage.rows, vec![key(S1, "vm-a")?, key(S1, "vm-b")?]);
    assert_eq!(coverage.scopes.get(S1), Some(&ScopeOutcome::Partial));
    assert!(coverage.errors.is_empty());
    assert_eq!(transport.requests.len(), 2);
    Ok(())
}

#[test]
fn request_is_read_only_bounded_and_keeps_token_opaque() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(MAX_AZURE_PAGES, 100);
    let request = azure_graph_request(S1, Some("a/b? opaque"))
        .map_err(|_| std::io::Error::other("valid request was rejected"))?;
    assert_eq!(request.endpoint, AZURE_RESOURCE_GRAPH_ENDPOINT);
    assert_eq!(request.max_response_bytes, MAX_AZURE_RESPONSE_BYTES);
    let body: Value = serde_json::from_slice(&request.body)?;
    assert_eq!(
        body.get("subscriptions")
            .and_then(Value::as_array)
            .and_then(|items| items.first())
            .and_then(Value::as_str),
        Some(S1)
    );
    assert_eq!(
        body.get("options")
            .and_then(|options| options.get("$skipToken"))
            .and_then(Value::as_str),
        Some("a/b? opaque")
    );
    assert!(
        body.get("query")
            .and_then(Value::as_str)
            .is_some_and(|query| query.starts_with("Resources | where subscriptionId == "))
    );
    assert!(azure_graph_request("not-guid", None).is_err());
    assert!(azure_graph_request(S1, Some("")).is_err());
    assert!(azure_graph_request(S1, Some(&"x".repeat(4097))).is_err());
    Ok(())
}

#[tokio::test]
async fn caller_keeps_extended_location_for_lowercase_resource_graph_vm_type()
-> Result<(), Box<dyn std::error::Error>> {
    let lowercase_vm = "microsoft.compute/virtualmachines";
    let id = format!("/subscriptions/{S1}/resourcegroups/rg1/providers/{lowercase_vm}/vm-edge");
    let body = serde_json::json!({
        "data": [
            {
                "id": id,
                "type": lowercase_vm,
                "location": "eastus",
                "tags": {},
                "extendedLocation": {"name": "edge"},
            },
        ],
    });
    let bytes = serde_json::to_vec(&body)?;
    let mut transport = ScriptedTransport::new([Ok(Some(response(200, &bytes)))]);
    let coverage = read_azure_graph(&mut transport, &selected(&[S1]), limit(4)).await;
    let expected = vec![AzureObservedResource {
        key: CloudResourceKey::from_parts_in_partition(&CloudResourceParts {
            provider: Some("azure"),
            partition: inventory_fleet_core::Partition::Aws,
            scope: S1,
            location: "eastus",
            kind: lowercase_vm,
            id: &id,
        })?,
        tags: Some(serde_json::json!({})),
        extended_location: Some(serde_json::json!({"name": "edge"})),
    }];
    if coverage.scopes.get(S1) != Some(&ScopeOutcome::Complete) || coverage.resources != expected {
        return Err(format!(
            "lowercase VM lost its native extended location: {:?}",
            coverage.resources
        )
        .into());
    }
    Ok(())
}
