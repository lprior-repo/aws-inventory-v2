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

use std::error::Error;
use std::num::NonZeroU16;

use inventory_assessment::{
    CloudKeyError, GcpAssetPage, GcpCoverage, GcpHttpResponse, GcpListRequest, GcpObservedAsset,
    GcpPageBody, NativeAsset, collect_gcp_http, key_from_parts, parse_gcp_asset_page, plan_gcp,
    plan_gcp_http,
};
use inventory_core::inventory::ScopeOutcome;

const P1: &str = "123456789012";
const P2: &str = "210987654321";
const INSTANCE: &str = "compute.googleapis.com/Instance";
const NAME_ONE: &str =
    "//compute.googleapis.com/projects/123456789012/zones/us-central1-a/instances/one";
const NAME_TWO: &str =
    "//compute.googleapis.com/projects/123456789012/zones/us-central1-a/instances/two";
const NAME_GLOBAL: &str =
    "//compute.googleapis.com/projects/123456789012/global/networks/global-network";
const NAME_RECOVERED: &str =
    "//compute.googleapis.com/projects/123456789012/zones/us-central1-a/instances/recovered";

fn asset(id: &str) -> NativeAsset {
    NativeAsset {
        location: "us-central1".to_owned(),
        kind: INSTANCE.to_owned(),
        id: id.to_owned(),
        labels: None,
    }
}

fn response(project: &str, status: u16, body: &str) -> GcpHttpResponse {
    GcpHttpResponse {
        project_number: project.to_owned(),
        status,
        body: body.as_bytes().to_vec(),
    }
}

fn selected(projects: &[&str]) -> Vec<String> {
    projects
        .iter()
        .map(|project| (*project).to_owned())
        .collect()
}

#[test]
fn public_http_consumer_uses_returned_token_then_denial_clears_before_fresh_recovery()
-> Result<(), Box<dyn Error>> {
    let (denied, requests) = collect_until_denial()?;
    assert_eq!(requests.len(), 3);
    assert_eq!(
        requests
            .first()
            .map(|request| request.project_number.as_str()),
        Some(P1)
    );
    assert_eq!(
        requests.first().map(|request| request.uri.as_str()),
        Some(
            "https://cloudasset.googleapis.com/v1/projects/123456789012/assets?pageSize=500&contentType=RESOURCE"
        )
    );
    assert_eq!(
        requests
            .get(1)
            .map(|request| request.project_number.as_str()),
        Some(P1)
    );
    assert_eq!(
        requests.get(1).map(|request| request.uri.as_str()),
        Some(
            "https://cloudasset.googleapis.com/v1/projects/123456789012/assets?pageSize=500&contentType=RESOURCE&pageToken=opaque%20%2B%2F%3D"
        )
    );
    assert_eq!(
        requests
            .get(2)
            .map(|request| request.project_number.as_str()),
        Some(P1)
    );
    assert_eq!(
        requests.get(2).map(|request| request.uri.as_str()),
        Some(
            "https://cloudasset.googleapis.com/v1/projects/123456789012/assets?pageSize=500&contentType=RESOURCE&pageToken=after-second"
        )
    );
    assert_eq!(denied.scopes.get(P1), Some(&ScopeOutcome::Inaccessible));
    assert!(denied.assets.is_empty());
    assert!(denied.resources.is_empty());
    assert!(denied.errors.is_empty());

    let (recovered, resolved_requests) = collect_fresh_recovery()?;
    assert_eq!(resolved_requests.len(), 1);
    assert_eq!(
        resolved_requests
            .first()
            .map(|request| request.project_number.as_str()),
        Some(P1)
    );
    assert_eq!(
        resolved_requests
            .first()
            .map(|request| request.uri.as_str()),
        Some(
            "https://cloudasset.googleapis.com/v1/projects/123456789012/assets?pageSize=500&contentType=RESOURCE"
        )
    );
    assert_eq!(recovered.scopes.get(P1), Some(&ScopeOutcome::Complete));
    assert_eq!(recovered.assets.len(), 1);
    assert_eq!(recovered.assets.first().map(|key| key.scope()), Some(P1));
    assert_eq!(
        recovered.assets.first().map(|key| key.id()),
        Some(NAME_RECOVERED)
    );
    assert_eq!(recovered.resources.len(), 1);
    assert_eq!(
        recovered
            .resources
            .first()
            .map(|resource| resource.key.id()),
        Some(NAME_RECOVERED)
    );
    Ok(())
}

fn collect_until_denial() -> Result<(GcpCoverage, Vec<GcpListRequest>), Box<dyn Error>> {
    let mut requests = Vec::new();
    let coverage = collect_gcp_http(
        &selected(&[P1]),
        NonZeroU16::new(4).ok_or("page bound must be positive")?,
        |request| {
            requests.push(request.clone());
            match (request.project_number.as_str(), request.uri.as_str()) {
            (P1, "https://cloudasset.googleapis.com/v1/projects/123456789012/assets?pageSize=500&contentType=RESOURCE") => Ok((200, br#"{"assets":[{"name":"//compute.googleapis.com/projects/123456789012/zones/us-central1-a/instances/one","assetType":"compute.googleapis.com/Instance","resource":{"location":"us-central1","data":{}}}],"nextPageToken":"opaque +/="}"#.to_vec())),
            (P1, "https://cloudasset.googleapis.com/v1/projects/123456789012/assets?pageSize=500&contentType=RESOURCE&pageToken=opaque%20%2B%2F%3D") => Ok((200, br#"{"assets":[{"name":"//compute.googleapis.com/projects/123456789012/zones/us-central1-a/instances/two","assetType":"compute.googleapis.com/Instance","resource":{"location":"us-central1","data":{}}}],"nextPageToken":"after-second"}"#.to_vec())),
            (P1, "https://cloudasset.googleapis.com/v1/projects/123456789012/assets?pageSize=500&contentType=RESOURCE&pageToken=after-second") => Ok((403, br#"{"error":{"code":403}}"#.to_vec())),
            _ => Err("unexpected GCP request"),
        }
        },
    );
    Ok((coverage, requests))
}

fn collect_fresh_recovery() -> Result<(GcpCoverage, Vec<GcpListRequest>), Box<dyn Error>> {
    let mut requests = Vec::new();
    let coverage = collect_gcp_http(
        &selected(&[P1]),
        NonZeroU16::new(4).ok_or("page bound must be positive")?,
        |request| {
            requests.push(request.clone());
            match (request.project_number.as_str(), request.uri.as_str()) {
            (P1, "https://cloudasset.googleapis.com/v1/projects/123456789012/assets?pageSize=500&contentType=RESOURCE") => Ok((200, br#"{"assets":[{"name":"//compute.googleapis.com/projects/123456789012/zones/us-central1-a/instances/recovered","assetType":"compute.googleapis.com/Instance","resource":{"location":"us-central1","data":{}}}]}"#.to_vec())),
            _ => Err("unexpected fresh GCP request"),
        }
        },
    );
    Ok((coverage, requests))
}

#[test]
fn public_consumer_admits_returned_second_page_and_keeps_other_project_denied()
-> Result<(), Box<dyn Error>> {
    let (coverage, requests) = collect_second_page_and_denied_project()?;
    assert_eq!(requests.len(), 3);
    assert_eq!(
        requests
            .get(0)
            .map(|request| request.project_number.as_str()),
        Some(P1)
    );
    assert_eq!(
        requests.get(1).map(|request| request.uri.as_str()),
        Some(
            "https://cloudasset.googleapis.com/v1/projects/123456789012/assets?pageSize=500&contentType=RESOURCE&pageToken=opaque%20%2B%2F%3D"
        )
    );
    assert_eq!(
        requests
            .get(2)
            .map(|request| request.project_number.as_str()),
        Some(P2)
    );
    assert_eq!(coverage.scopes.get(P1), Some(&ScopeOutcome::Complete));
    assert_eq!(coverage.scopes.get(P2), Some(&ScopeOutcome::Inaccessible));
    assert_eq!(coverage.assets.len(), 2);
    assert_eq!(coverage.assets.get(0).map(|key| key.id()), Some(NAME_ONE));
    assert_eq!(coverage.assets.get(1).map(|key| key.id()), Some(NAME_TWO));
    assert_eq!(coverage.resources.len(), 2);
    assert_eq!(
        coverage.resources.get(1).map(|row| row.key.id()),
        Some(NAME_TWO)
    );
    assert!(!coverage.assets.iter().any(|key| key.scope() == P2));
    Ok(())
}

fn collect_second_page_and_denied_project()
-> Result<(GcpCoverage, Vec<GcpListRequest>), Box<dyn Error>> {
    let mut requests = Vec::new();
    let coverage = collect_gcp_http(
        &selected(&[P1, P2]),
        NonZeroU16::new(4).ok_or("page bound must be positive")?,
        |request| {
            requests.push(request.clone());
            match (request.project_number.as_str(), request.uri.as_str()) {
            (P1, "https://cloudasset.googleapis.com/v1/projects/123456789012/assets?pageSize=500&contentType=RESOURCE") => Ok((200, br#"{"assets":[{"name":"//compute.googleapis.com/projects/123456789012/zones/us-central1-a/instances/one","assetType":"compute.googleapis.com/Instance","resource":{"location":"us-central1","data":{}}}],"nextPageToken":"opaque +/="}"#.to_vec())),
            (P1, "https://cloudasset.googleapis.com/v1/projects/123456789012/assets?pageSize=500&contentType=RESOURCE&pageToken=opaque%20%2B%2F%3D") => Ok((200, br#"{"assets":[{"name":"//compute.googleapis.com/projects/123456789012/zones/us-central1-a/instances/two","assetType":"compute.googleapis.com/Instance","resource":{"location":"us-central1","data":{}}}]}"#.to_vec())),
            (P2, "https://cloudasset.googleapis.com/v1/projects/210987654321/assets?pageSize=500&contentType=RESOURCE") => Ok((403, br#"{"error":{"code":403}}"#.to_vec())),
            _ => Err("unexpected GCP request"),
        }
        },
    );
    Ok((coverage, requests))
}

#[test]
fn parser_uses_resource_location_and_requires_resource() -> Result<(), Box<dyn Error>> {
    let missing_resource = br#"{"assets":[{"name":"//compute.googleapis.com/projects/123456789012/zones/us-central1-a/instances/one","assetType":"compute.googleapis.com/Instance","location":"us-central1"}]}"#;
    assert_eq!(
        parse_gcp_asset_page(P1, missing_resource).assets,
        GcpPageBody::Malformed
    );
    let body = br#"{"assets":[{"name":"//compute.googleapis.com/projects/123456789012/zones/us-central1-a/instances/one","assetType":"compute.googleapis.com/Instance","location":"wrong-top-level","resource":{"location":"us-central1","data":{}}}]}"#;
    let parsed = parse_gcp_asset_page(P1, body);
    assert_eq!(parsed.assets, GcpPageBody::Rows(vec![asset(NAME_ONE)]));
    Ok(())
}

#[test]
fn public_http_consumer_preserves_exact_labels_and_absence() -> Result<(), Box<dyn Error>> {
    let constructed = GcpCoverage {
        assets: Vec::new(),
        resources: vec![GcpObservedAsset {
            key: key_from_parts(Some("gcp"), P1, "us-central1", INSTANCE, NAME_ONE)?,
            labels: Some(serde_json::json!({"key": "value"})),
        }],
        scopes: std::collections::BTreeMap::from([(P1.to_owned(), ScopeOutcome::Complete)]),
        errors: Vec::new(),
    };
    assert_eq!(
        constructed
            .resources
            .first()
            .map(|resource| resource.key.id()),
        Some(NAME_ONE)
    );
    let response = response(
        P1,
        200,
        r#"{"assets":[{"name":"//compute.googleapis.com/projects/123456789012/zones/us-central1-a/instances/one","assetType":"compute.googleapis.com/Instance","resource":{"location":"us-central1","labels":{"App":"inventory","Count":7,"Enabled":true}}},{"name":"//compute.googleapis.com/projects/123456789012/zones/us-central1-a/instances/two","assetType":"compute.googleapis.com/Instance","resource":{"location":"us-central1","labels":{}}},{"name":"//compute.googleapis.com/projects/123456789012/zones/us-central1-a/instances/three","assetType":"compute.googleapis.com/Instance","resource":{"location":"us-central1"}},{"name":"//compute.googleapis.com/projects/123456789012/zones/us-central1-a/instances/four","assetType":"compute.googleapis.com/Instance","resource":{"location":"us-central1","labels":null}}]}"#,
    );
    let coverage = plan_gcp_http(
        &selected(&[P1]),
        &[response],
        NonZeroU16::new(4).ok_or("page bound must be positive")?,
    );
    assert_eq!(coverage.assets.len(), 4);
    assert_eq!(coverage.resources.len(), 4);
    assert_eq!(coverage.scopes.get(P1), Some(&ScopeOutcome::Complete));
    let Some(first) = coverage.resources.first() else {
        return Err("first resource is missing".into());
    };
    assert_eq!(first.key.id(), NAME_ONE);
    assert_eq!(
        first.key.provider(),
        inventory_assessment::CloudProvider::Gcp
    );
    assert_eq!(first.key.scope(), P1);
    assert_eq!(
        first.labels,
        Some(serde_json::json!({"App": "inventory", "Count": 7, "Enabled": true}))
    );
    let Some(second) = coverage.resources.get(1) else {
        return Err("second resource is missing".into());
    };
    assert_eq!(second.labels, Some(serde_json::json!({})));
    let Some(third) = coverage.resources.get(2) else {
        return Err("third resource is missing".into());
    };
    assert_eq!(third.labels, None);
    let Some(fourth) = coverage.resources.get(3) else {
        return Err("fourth resource is missing".into());
    };
    assert_eq!(fourth.labels, Some(serde_json::Value::Null));
    Ok(())
}

#[test]
fn complete_scope_capture_preserves_duplicate_rows_while_inventory_deduplicates()
-> Result<(), Box<dyn Error>> {
    let duplicate = r#"{"name":"//compute.googleapis.com/projects/123456789012/zones/us-central1-a/instances/one","assetType":"compute.googleapis.com/Instance","resource":{"location":"us-central1","labels":{"capture":"second"}}}"#;
    let body = format!(
        r#"{{"assets":[{{"name":"{NAME_ONE}","assetType":"{INSTANCE}","resource":{{"location":"us-central1","labels":{{"capture":"first"}}}}}},{duplicate}]}}"#
    );
    let coverage = plan_gcp_http(
        &selected(&[P1]),
        &[response(P1, 200, &body)],
        NonZeroU16::new(4).ok_or("page bound must be positive")?,
    );
    assert_eq!(coverage.scopes.get(P1), Some(&ScopeOutcome::Complete));
    assert_eq!(coverage.assets.len(), 1);
    assert_eq!(coverage.resources.len(), 2);
    assert!(
        coverage
            .resources
            .iter()
            .all(|resource| resource.key.id() == NAME_ONE)
    );
    assert_eq!(
        coverage
            .resources
            .first()
            .and_then(|row| row.labels.as_ref())
            .and_then(|labels| labels.get("capture")),
        Some(&serde_json::json!("first"))
    );
    assert_eq!(
        coverage
            .resources
            .get(1)
            .and_then(|row| row.labels.as_ref())
            .and_then(|labels| labels.get("capture")),
        Some(&serde_json::json!("second"))
    );
    Ok(())
}

#[test]
fn duplicate_raw_identity_is_preserved_for_downstream_rejection() -> Result<(), Box<dyn Error>> {
    let duplicate = r#"{"name":"//compute.googleapis.com/projects/123456789012/zones/us-central1-a/instances/one","assetType":"compute.googleapis.com/Instance","resource":{"location":"us-central1"}}"#;
    let body = format!(
        r#"{{"assets":[{{"name":"{NAME_ONE}","assetType":"{INSTANCE}","resource":{{"location":"us-central1"}}}},{duplicate}]}}"#
    );
    let coverage = plan_gcp_http(
        &selected(&[P1]),
        &[response(P1, 200, &body)],
        NonZeroU16::new(4).ok_or("page bound must be positive")?,
    );
    let mut seen = std::collections::BTreeSet::new();
    let unique = coverage
        .resources
        .iter()
        .all(|resource| seen.insert(resource.key.clone()));
    assert!(!unique);
    assert_eq!(coverage.resources.len(), 2);
    assert_eq!(coverage.scopes.get(P1), Some(&ScopeOutcome::Complete));
    Ok(())
}

#[test]
fn interleaved_pages_are_project_scoped_and_foreign_names_do_not_escape()
-> Result<(), Box<dyn Error>> {
    let pages = [
        page(P1, Some("n1"), vec![asset(NAME_ONE)]),
        page("210987654322", None, vec![asset("foreign")]),
        page(
            P2,
            None,
            vec![NativeAsset {
                location: "global".to_owned(),
                kind: "storage.googleapis.com/Bucket".to_owned(),
                id: "//storage.googleapis.com/projects/210987654321/buckets/global".to_owned(),
                labels: None,
            }],
        ),
        page(P1, None, vec![asset(NAME_TWO)]),
    ];
    let coverage = plan_gcp(
        &selected(&[P1, P2]),
        &pages,
        &[],
        NonZeroU16::new(4).ok_or("page bound must be positive")?,
    );
    assert_eq!(coverage.assets.len(), 3);
    assert_eq!(coverage.scopes.get(P1), Some(&ScopeOutcome::Complete));
    assert_eq!(coverage.scopes.get(P2), Some(&ScopeOutcome::Complete));
    assert_eq!(
        coverage.errors,
        vec![("210987654322".to_owned(), CloudKeyError::ScopeMismatch)]
    );
    assert!(
        coverage
            .assets
            .iter()
            .any(|key| key.scope() == P2 && key.location() == "global")
    );
    assert!(!coverage.assets.iter().any(|key| key.id() == "foreign"));
    Ok(())
}

#[test]
fn invalid_selected_scope_and_empty_selection_have_exact_errors() -> Result<(), Box<dyn Error>> {
    let invalid = plan_gcp(
        &selected(&["my-project-1"]),
        &[page("my-project-1", None, vec![asset(NAME_ONE)])],
        &[],
        NonZeroU16::new(4).ok_or("page bound must be positive")?,
    );
    assert_eq!(invalid.assets.len(), 0);
    assert_eq!(
        invalid.scopes.get("my-project-1"),
        Some(&ScopeOutcome::Failed)
    );
    assert_eq!(
        invalid.errors,
        vec![("my-project-1".to_owned(), CloudKeyError::Scope)]
    );

    let empty = plan_gcp(
        &[],
        &[page(P1, None, vec![asset(NAME_ONE)])],
        &[],
        NonZeroU16::new(4).ok_or("page bound must be positive")?,
    );
    assert!(empty.assets.is_empty());
    assert!(empty.scopes.is_empty());
    assert_eq!(
        empty.errors,
        vec![(P1.to_owned(), CloudKeyError::ScopeMismatch)]
    );
    Ok(())
}

#[test]
fn denied_page_after_denial_is_reported_without_reopening_scope() -> Result<(), Box<dyn Error>> {
    let coverage = plan_gcp(
        &selected(&[P1]),
        &[
            page(P1, None, vec![]),
            page(P1, None, vec![asset(NAME_ONE)]),
        ],
        &[P1.to_owned()],
        NonZeroU16::new(4).ok_or("page bound must be positive")?,
    );
    assert_eq!(coverage.scopes.get(P1), Some(&ScopeOutcome::Inaccessible));
    assert!(coverage.assets.is_empty());
    assert!(coverage.resources.is_empty());
    assert_eq!(
        coverage.errors,
        vec![
            (P1.to_owned(), CloudKeyError::ScopeMismatch),
            (P1.to_owned(), CloudKeyError::ScopeMismatch),
        ]
    );
    Ok(())
}

#[test]
fn invalid_scope_page_atomicity_and_distinct_kinds_match_vectors() -> Result<(), Box<dyn Error>> {
    let short_scope = "12345678901";
    let invalid = plan_gcp(
        &selected(&[short_scope]),
        &[],
        &[],
        NonZeroU16::new(4).ok_or("page bound must be positive")?,
    );
    assert_eq!(invalid.scopes.get(short_scope), Some(&ScopeOutcome::Failed));
    assert_eq!(
        invalid.errors,
        vec![(short_scope.to_owned(), CloudKeyError::Scope)]
    );

    let nondigit_scope = "12345678901x";
    let next_invalid = plan_gcp(
        &selected(&[nondigit_scope]),
        &[],
        &[],
        NonZeroU16::new(4).ok_or("page bound must be positive")?,
    );
    assert_eq!(
        next_invalid.scopes.get(nondigit_scope),
        Some(&ScopeOutcome::Failed)
    );
    assert_eq!(
        next_invalid.errors,
        vec![(nondigit_scope.to_owned(), CloudKeyError::Scope)]
    );

    let second_page_invalid = [
        page(P1, Some("n1"), vec![asset(NAME_ONE)]),
        page(
            P1,
            None,
            vec![NativeAsset {
                location: "us central1".to_owned(),
                kind: INSTANCE.to_owned(),
                id: NAME_TWO.to_owned(),
                labels: None,
            }],
        ),
    ];
    let rejected = plan_gcp(
        &selected(&[P1]),
        &second_page_invalid,
        &[],
        NonZeroU16::new(4).ok_or("page bound must be positive")?,
    );
    assert_eq!(rejected.assets.len(), 1);
    assert_eq!(rejected.assets.first().map(|key| key.id()), Some(NAME_ONE));
    assert_eq!(rejected.scopes.get(P1), Some(&ScopeOutcome::Failed));
    assert_eq!(
        rejected.errors,
        vec![(P1.to_owned(), CloudKeyError::Location)]
    );

    let different_kinds = [
        asset(NAME_ONE),
        NativeAsset {
            location: "us-central1".to_owned(),
            kind: "compute.googleapis.com/Disk".to_owned(),
            id: NAME_ONE.to_owned(),
            labels: None,
        },
    ];
    let distinct = plan_gcp(
        &selected(&[P1]),
        &[page(P1, None, different_kinds.to_vec())],
        &[],
        NonZeroU16::new(4).ok_or("page bound must be positive")?,
    );
    assert_eq!(distinct.assets.len(), 2);
    Ok(())
}

#[test]
fn denied_and_incomplete_scopes_never_claim_success_or_publish_denied_assets()
-> Result<(), Box<dyn Error>> {
    let pages = [
        page(P1, Some("n1"), vec![asset(NAME_ONE)]),
        page(
            P2,
            None,
            vec![asset(
                "//compute.googleapis.com/projects/210987654321/zones/us-central1-a/instances/denied",
            )],
        ),
    ];
    let coverage = plan_gcp(
        &selected(&[P1, P2]),
        &pages,
        &[P2.to_owned()],
        NonZeroU16::new(4).ok_or("page bound must be positive")?,
    );
    assert_eq!(coverage.assets.len(), 1);
    assert_eq!(coverage.assets.first().map(|key| key.id()), Some(NAME_ONE));
    assert_eq!(coverage.scopes.get(P1), Some(&ScopeOutcome::Partial));
    assert_eq!(coverage.scopes.get(P2), Some(&ScopeOutcome::Inaccessible));
    assert!(coverage.resources.is_empty());
    assert_eq!(
        coverage.errors,
        vec![(P2.to_owned(), CloudKeyError::ScopeMismatch)]
    );
    Ok(())
}

#[test]
fn repeated_tokens_fail_after_prior_page_and_final_page_discards_trailing_tokens()
-> Result<(), Box<dyn Error>> {
    let repeated = [
        page(P1, Some("n1"), vec![asset(NAME_ONE)]),
        page(P1, Some("n1"), vec![asset(NAME_TWO)]),
    ];
    let failed = plan_gcp(
        &selected(&[P1]),
        &repeated,
        &[],
        NonZeroU16::new(4).ok_or("page bound must be positive")?,
    );
    assert_eq!(failed.assets.len(), 1);
    assert_eq!(failed.assets.first().map(|key| key.id()), Some(NAME_ONE));
    assert_eq!(failed.scopes.get(P1), Some(&ScopeOutcome::Failed));
    assert_eq!(
        failed.errors,
        vec![(P1.to_owned(), CloudKeyError::TokenCycle)]
    );

    let trailing = [
        page(P1, None, vec![asset(NAME_ONE)]),
        page(P1, Some(&"x".repeat(4097)), vec![asset(NAME_TWO)]),
    ];
    let complete = plan_gcp(&selected(&[P1]), &trailing, &[], NonZeroU16::MIN);
    assert_eq!(complete.assets.len(), 1);
    assert_eq!(complete.scopes.get(P1), Some(&ScopeOutcome::Complete));
    assert!(complete.errors.is_empty());
    Ok(())
}

#[test]
fn denied_http_response_after_valid_page_discards_prior_scope_data() -> Result<(), Box<dyn Error>> {
    let coverage = plan_gcp_http(
        &selected(&[P1]),
        &[
            response(
                P1,
                200,
                r#"{"assets":[{"name":"//compute.googleapis.com/projects/123456789012/zones/us-central1-a/instances/one","assetType":"compute.googleapis.com/Instance","location":"us-central1","resource":{"location":"us-central1","data":{}}}],"nextPageToken":"next"}"#,
            ),
            response(P1, 403, r#"{"error":{"code":403}}"#),
        ],
        NonZeroU16::new(4).ok_or("page bound must be positive")?,
    );
    assert!(coverage.assets.is_empty());
    assert_eq!(coverage.scopes.get(P1), Some(&ScopeOutcome::Inaccessible));
    assert!(coverage.resources.is_empty());
    assert!(coverage.errors.is_empty());
    Ok(())
}

#[test]
fn global_asset_capture_preserves_raw_rows_and_deduplicates_inventory_by_full_native_key()
-> Result<(), Box<dyn Error>> {
    let global = NativeAsset {
        location: "global".to_owned(),
        kind: "compute.googleapis.com/Network".to_owned(),
        id: NAME_GLOBAL.to_owned(),
        labels: None,
    };
    let coverage = plan_gcp(
        &selected(&[P1]),
        &[
            page(P1, Some("next"), vec![global.clone()]),
            page(P1, None, vec![global]),
        ],
        &[],
        NonZeroU16::new(4).ok_or("page bound must be positive")?,
    );
    assert_eq!(coverage.assets.len(), 1);
    assert_eq!(
        coverage.assets.first().map(|key| key.location()),
        Some("global")
    );
    assert_eq!(coverage.resources.len(), 2);
    assert!(
        coverage
            .resources
            .iter()
            .all(|resource| resource.key.location() == "global")
    );
    assert!(
        coverage
            .resources
            .iter()
            .all(|resource| resource.key.id() == NAME_GLOBAL)
    );
    let mut seen = std::collections::BTreeSet::new();
    let unique = coverage
        .resources
        .iter()
        .all(|resource| seen.insert(resource.key.clone()));
    assert!(!unique);
    assert_eq!(coverage.scopes.get(P1), Some(&ScopeOutcome::Complete));
    Ok(())
}

#[test]
fn page_limit_and_missing_final_page_remain_partial() -> Result<(), Box<dyn Error>> {
    let pages = [
        page(P1, Some("n1"), vec![asset(NAME_ONE)]),
        page(P1, None, vec![asset(NAME_TWO)]),
    ];
    let limited = plan_gcp(&selected(&[P1]), &pages, &[], NonZeroU16::MIN);
    assert_eq!(limited.assets.len(), 1);
    assert!(limited.resources.is_empty());
    assert_eq!(limited.scopes.get(P1), Some(&ScopeOutcome::Partial));

    let exhausted = plan_gcp(
        &selected(&[P1]),
        &pages[..1],
        &[],
        NonZeroU16::new(4).ok_or("page bound must be positive")?,
    );
    assert_eq!(exhausted.assets.len(), 1);
    assert!(exhausted.resources.is_empty());
    assert_eq!(exhausted.scopes.get(P1), Some(&ScopeOutcome::Partial));
    Ok(())
}

#[test]
fn malformed_rows_tokens_and_project_numbers_fail_closed() -> Result<(), Box<dyn Error>> {
    let malformed = [GcpAssetPage {
        project_number: P1.to_owned(),
        next_page_token: None,
        assets: GcpPageBody::Malformed,
    }];
    let bad_body = plan_gcp(
        &selected(&[P1]),
        &malformed,
        &[],
        NonZeroU16::new(4).ok_or("page bound must be positive")?,
    );
    assert_eq!(bad_body.assets.len(), 0);
    assert_eq!(bad_body.scopes.get(P1), Some(&ScopeOutcome::Failed));
    assert_eq!(
        bad_body.errors,
        vec![(P1.to_owned(), CloudKeyError::RowShape)]
    );

    let empty_token = [page(P1, Some(""), vec![asset(NAME_ONE)])];
    let empty = plan_gcp(
        &selected(&[P1]),
        &empty_token,
        &[],
        NonZeroU16::new(4).ok_or("page bound must be positive")?,
    );
    assert_eq!(
        empty.errors,
        vec![(P1.to_owned(), CloudKeyError::TokenEmpty)]
    );

    let bad_location = [page(
        P1,
        None,
        vec![NativeAsset {
            location: "US-CENTRAL1".to_owned(),
            kind: INSTANCE.to_owned(),
            id: NAME_TWO.to_owned(),
            labels: None,
        }],
    )];
    let rejected = plan_gcp(
        &selected(&[P1]),
        &bad_location,
        &[],
        NonZeroU16::new(4).ok_or("page bound must be positive")?,
    );
    assert_eq!(
        rejected.errors,
        vec![(P1.to_owned(), CloudKeyError::Location)]
    );

    let invalid = plan_gcp(
        &selected(&["my-project-1"]),
        &[],
        &[],
        NonZeroU16::new(4).ok_or("page bound must be positive")?,
    );
    assert_eq!(
        invalid.scopes.get("my-project-1"),
        Some(&ScopeOutcome::Failed)
    );
    assert_eq!(
        invalid.errors,
        vec![("my-project-1".to_owned(), CloudKeyError::Scope)]
    );
    assert!(key_from_parts(Some("gcp"), P1, "us-central1", INSTANCE, "").is_err());
    Ok(())
}

fn page(project: &str, token: Option<&str>, assets: Vec<NativeAsset>) -> GcpAssetPage {
    GcpAssetPage {
        project_number: project.to_owned(),
        next_page_token: token.map(str::to_owned),
        assets: GcpPageBody::Rows(assets),
    }
}
