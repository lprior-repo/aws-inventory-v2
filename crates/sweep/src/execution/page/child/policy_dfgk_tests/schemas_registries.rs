use super::*;
use crate::execution::draining::append_plan_work;
use std::collections::BTreeMap;

type Query = BTreeMap<String, String>;

fn query_of(wire: &http::Request<bytes::Bytes>) -> Query {
    wire.uri()
        .query()
        .unwrap_or_default()
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
        .collect()
}

/// Account-owned registries only: `Scope=LOCAL` is the single reviewed input.
/// AWS-managed registries are not inventory, so no AWS or ALL page is served.
fn registry_page(scope: &str, token: Option<&str>) -> TestResult<Json> {
    let registry = |name: &str| {
        json!({
            "RegistryName": name,
            "RegistryArn": format!("arn:aws:schemas:us-east-1:123456789012:registry/{name}"),
        })
    };
    let body = match (scope, token) {
        ("LOCAL", None) => {
            json!({"Registries": [registry("local-a")], "NextToken": "local-page-2"})
        }
        ("LOCAL", Some("local-page-2")) => json!({"Registries": [registry("local-b")]}),
        _ => return Err(format!("unexpected registry page {scope} {token:?}").into()),
    };
    Ok(body)
}

#[tokio::test]
async fn given_local_scope_when_registries_paginate_then_token_resumes_and_schemas_fan_out_per_registry()
-> TestResult {
    let catalog = fixture::catalog()?;
    let scenario = Scenario::new(&catalog, "schemas-registry-scopes").await?;
    let registries = fixture::plan(&catalog, "schemas", "ListRegistries")?;
    let schemas = fixture::plan(&catalog, "schemas", "ListSchemas")?;
    let mut work = Vec::new();
    append_plan_work(
        &scenario.account,
        &scenario.home,
        &scenario.sweep,
        registries,
        &[Region::Regional(scenario.home.clone())],
        &mut work,
    )?;
    assert_eq!(work.len(), 1, "one root for the single LOCAL scope");
    scenario.store.seed_works(&work).await?;

    let mut requested: Vec<(String, Option<String>)> = Vec::new();
    let mut listed: Vec<String> = Vec::new();
    for _ in 0..32 {
        let Some(lease) = scenario.store.claim(&scenario.sweep, 1001, 10_000).await? else {
            break;
        };
        match lease.scope().operation().as_str() {
            "ListRegistries" => {
                let (request, wire) = scenario.prepared_request(registries, &lease).await?;
                assert_eq!(wire.method().as_str(), "GET");
                assert_eq!(wire.uri().path(), "/v1/registries");
                let query = query_of(&wire);
                assert_eq!(query.get("scope").map(String::as_str), Some("LOCAL"));
                let token = query.get("nextToken").cloned();
                let body = registry_page("LOCAL", token.as_deref())?;
                requested.push(("LOCAL".to_owned(), token));
                scenario
                    .apply(&catalog, registries, lease, &request, body)
                    .await?;
            }
            "ListSchemas" => {
                let (request, wire) = scenario.prepared_request(schemas, &lease).await?;
                assert_eq!(wire.method().as_str(), "GET");
                let name = wire
                    .uri()
                    .path()
                    .strip_prefix("/v1/registries/name/")
                    .and_then(|rest| rest.strip_suffix("/schemas"))
                    .ok_or("ListSchemas path left the registry name route")?
                    .to_owned();
                listed.push(name);
                scenario
                    .apply(&catalog, schemas, lease, &request, json!({"Schemas": []}))
                    .await?;
            }
            other => return Err(format!("unexpected operation {other}").into()),
        }
    }
    assert!(
        scenario
            .store
            .claim(&scenario.sweep, 1001, 10_000)
            .await?
            .is_none(),
        "registry pagination or schema fan-out left work behind"
    );

    assert_eq!(
        requested,
        vec![
            ("LOCAL".to_owned(), None),
            ("LOCAL".to_owned(), Some("local-page-2".to_owned())),
        ]
    );
    listed.sort();
    assert_eq!(listed, ["local-a", "local-b"]);
    Ok(())
}
