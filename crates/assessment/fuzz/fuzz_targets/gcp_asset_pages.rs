#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::{
    GcpHttpResponse, build_gcp_list_request, parse_gcp_asset_page, plan_gcp_http,
};
use libfuzzer_sys::fuzz_target;
use std::num::NonZeroU16;

const PROJECT: &str = "123456789012";

fuzz_target!(|data: &[u8]| {
    let Some((bound_byte, body)) = data.split_first() else {
        return;
    };
    let Some(bound) = NonZeroU16::new(u16::from(*bound_byte) % 8 + 1) else {
        return;
    };
    let response_limit = 8 * 1024 * 1024 + 1;
    let Some(bounded_body) = body.get(..body.len().min(response_limit)) else {
        return;
    };
    let response = GcpHttpResponse {
        project_number: PROJECT.to_owned(),
        status: 200,
        body: bounded_body.to_vec(),
    };
    let selected = vec![PROJECT.to_owned()];
    let coverage = plan_gcp_http(&selected, &[response], bound);
    assert!(coverage.assets.iter().all(|key| key.scope() == PROJECT));
    assert!(coverage.assets.len() <= 500);
    assert!(
        coverage
            .resources
            .iter()
            .all(|resource| resource.key.scope() == PROJECT)
    );
    assert!(
        coverage
            .resources
            .iter()
            .all(|resource| coverage.scopes.get(resource.key.scope())
                == Some(&inventory_core::inventory::ScopeOutcome::Complete))
    );

    let parsed = parse_gcp_asset_page(PROJECT, bounded_body);
    if let inventory_assessment::GcpPageBody::Rows(rows) = parsed.assets {
        let row_count = rows.len();
        let page = inventory_assessment::GcpAssetPage {
            project_number: PROJECT.to_owned(),
            next_page_token: parsed.next_page_token,
            assets: inventory_assessment::GcpPageBody::Rows(rows),
        };
        let selected = vec![PROJECT.to_owned()];
        let pure = inventory_assessment::plan_gcp(&selected, &[page], &[], bound);
        assert!(pure.assets.len() <= 500);
        if pure.scopes.get(PROJECT) == Some(&inventory_core::inventory::ScopeOutcome::Complete) {
            assert_eq!(pure.resources.len(), row_count);
            let keys: std::collections::BTreeSet<_> = pure
                .resources
                .iter()
                .map(|resource| &resource.key)
                .collect();
            assert!(pure.assets.iter().all(|key| keys.contains(key)));
        } else {
            assert!(pure.resources.is_empty());
        }
    }

    if let Ok(token) = std::str::from_utf8(bounded_body.get(..4097).unwrap_or(bounded_body)) {
        let request = build_gcp_list_request(PROJECT, Some(token), &[]);
        if token.is_empty() || token.len() > 4096 {
            assert!(request.is_err());
        } else if let Ok(request) = request {
            assert_eq!(request.method, "GET");
            assert_eq!(request.project_number, PROJECT);
            let (_, encoded) = request.uri.split_once("&pageToken=").expect("page token");
            assert!(!encoded.is_empty() && !encoded.contains(['&', '#', '?']));
            assert!(encoded.len() <= token.len().saturating_mul(3));
        }
    }
});
