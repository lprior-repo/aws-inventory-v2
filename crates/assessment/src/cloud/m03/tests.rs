use super::*;
use std::num::NonZeroU16;

const PROJECT: &str = "123456789012";
const INSTANCE: &str = "compute.googleapis.com/Instance";
const ASSET_ONE: &str =
    "//compute.googleapis.com/projects/123456789012/zones/us-central1-a/instances/one";

fn row(id: &str) -> NativeAsset {
    NativeAsset {
        location: "us-central1".to_owned(),
        kind: INSTANCE.to_owned(),
        id: id.to_owned(),
        labels: None,
    }
}

fn page(token: Option<&str>, rows: Vec<NativeAsset>) -> GcpAssetPage {
    GcpAssetPage {
        project_number: PROJECT.to_owned(),
        next_page_token: token.map(str::to_owned),
        assets: PageBody::Rows(rows),
    }
}

#[test]
fn parser_preserves_full_name_and_rejects_foreign_shape() {
    let body = br#"{"assets":[{"name":"//compute.googleapis.com/projects/123456789012/zones/us-central1-a/instances/one","assetType":"compute.googleapis.com/Instance","resource":{"location":"us-central1","data":{}}}],"nextPageToken":"opaque"}"#;
    let parsed = parse_gcp_asset_page(PROJECT, body);
    assert_eq!(parsed.next_page_token.as_deref(), Some("opaque"));
    assert_eq!(parsed.assets, PageBody::Rows(vec![row(ASSET_ONE)]));
    assert_eq!(
        parse_gcp_asset_page("foreign", body).assets,
        PageBody::Malformed
    );
    assert_eq!(
        parse_gcp_asset_page(PROJECT, b"{bad").assets,
        PageBody::Malformed
    );
}

#[test]
fn page_decision_keeps_first_page_and_denied_project_unknown() {
    let selected = vec![PROJECT.to_owned(), "210987654321".to_owned()];
    let coverage = plan_gcp(
        &selected,
        &[page(Some("n1"), vec![row(ASSET_ONE)])],
        &["210987654321".to_owned()],
        NonZeroU16::new(4).unwrap_or(NonZeroU16::MIN),
    );
    assert_eq!(coverage.assets.len(), 1);
    assert_eq!(coverage.scopes.get(PROJECT), Some(&ScopeOutcome::Partial));
    assert_eq!(
        coverage.scopes.get("210987654321"),
        Some(&ScopeOutcome::Inaccessible)
    );
}

#[test]
fn request_token_is_opaque_bounded_and_encoded() {
    let request = build_gcp_list_request(PROJECT, Some("a+b/="), &[]);
    assert_eq!(
        request
            .as_ref()
            .map(|item_request| item_request.uri.as_str()),
        Ok(
            "https://cloudasset.googleapis.com/v1/projects/123456789012/assets?pageSize=500&contentType=RESOURCE&pageToken=a%2Bb%2F%3D"
        )
    );
    assert_eq!(
        build_gcp_list_request(PROJECT, Some(""), &[]),
        Err(CloudKeyError::TokenEmpty)
    );
    assert_eq!(
        build_gcp_list_request(PROJECT, Some(&"x".repeat(4097)), &[]),
        Err(CloudKeyError::TokenTooLong)
    );
    assert_eq!(
        build_gcp_list_request(PROJECT, Some("opaque"), &["opaque".to_owned()]),
        Err(CloudKeyError::TokenCycle)
    );
    let continuation = build_gcp_list_request(PROJECT, Some("b/+"), &[]);
    assert_eq!(
        continuation
            .as_ref()
            .map(|item_request| item_request.uri.ends_with("pageToken=b%2F%2B")),
        Ok(true)
    );
}
