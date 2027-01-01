use super::{
    children::assert_row,
    context::Context,
    server::{Server, TestResult, header},
    service_catalogs as catalog,
};
use inventory_core::catalog::runtime::RuntimeCatalog;

const PARENT: &str = r#"{"items":[{"apiId":"first-api","tags":{"env":"test"}}]}"#;
const API: &str = r#"{"apiId":"first-api","name":"fixture"}"#;
const PARENT_LINE: &str = "GET /v2/apis?maxResults=20 HTTP/1.1";
const CHILD_LINE: &str = "GET /v2/apis/first-api HTTP/1.1";
const GROUPS: &str = r#"{"GroupIdentifiers":[{"GroupArn":"arn:aws:resource-groups:us-east-1:111122223333:group/fixture"}]}"#;

#[tokio::test]
async fn given_rest_child_when_probed_then_sdk_places_bound_values_on_path_and_query() -> TestResult
{
    let (report, requests) = probe().await?;
    assert_eq!(request_lines(&requests), [PARENT_LINE, CHILD_LINE]);
    let child = requests.get(1).ok_or("child request missing")?;
    assert!(header(child, "Authorization")?.starts_with("AWS4-HMAC-SHA256"));
    assert_row(&report, "apigatewayv2 GetApi restJson1 items 1");
    Ok(())
}

#[tokio::test]
async fn given_tag_plan_when_probed_then_dedicated_binding_is_skipped_without_a_request()
-> TestResult {
    let bytes = catalog::resource_groups_tag_catalog()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let server = Server::new().await?;
    let context = Context::new(&server)?;
    let (report, requests) = server
        .capture_with(context.report(&catalog), |request| {
            match request.lines().next().unwrap_or_default() {
                line if line.starts_with("POST /groups-list") => Ok((200, GROUPS)),
                _ => Err("unexpected Resource Groups request".into()),
            }
        })
        .await?;
    assert_eq!(
        request_lines(&requests),
        ["POST /groups-list?maxResults=50 HTTP/1.1"],
        "only the parent enumeration may reach the wire; the tag binding sends no GetTags request"
    );
    assert_row(
        &report,
        "resource-groups GetTags restJson1 skipped child tag endpoint uses dedicated resource tag binding",
    );
    assert_row(&report, "total skipped-child 1");
    Ok(())
}

fn request_lines(requests: &[String]) -> Vec<&str> {
    requests
        .iter()
        .filter_map(|request| request.lines().next())
        .collect()
}

async fn probe() -> TestResult<(String, Vec<String>)> {
    let bytes = catalog::apigateway_catalog()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let server = Server::new().await?;
    let context = Context::new(&server)?;
    server
        .capture_with(context.report(&catalog), |request| {
            let uri = request
                .lines()
                .next()
                .and_then(|line| line.split_whitespace().nth(1));
            match uri {
                Some("/v2/apis?maxResults=20") => Ok((200, PARENT)),
                Some("/v2/apis/first-api") => Ok((200, API)),
                Some(present_uri) if present_uri.starts_with("/v2/tags/") => {
                    Ok((200, r#"{"tags":{"env":"test"}}"#))
                }
                _ => Err("unexpected API Gateway request".into()),
            }
        })
        .await
}
