use super::*;
use std::collections::BTreeSet;

const PORTALS: [&str; 2] = [
    "11111111-1111-4111-8111-111111111111",
    "22222222-2222-4222-8222-222222222222",
];
const PROJECTS: [&str; 2] = [
    "33333333-3333-4333-8333-333333333333",
    "44444444-4444-4444-8444-444444444444",
];
const DASHBOARD: &str = "55555555-5555-4555-8555-555555555555";
const POLICY: &str = "66666666-6666-4666-8666-666666666666";

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_two_portals_when_empty_child_pages_resume_then_monitor_resources_and_guarded_access_policies_survive_postgres_reopen()
-> TestResult {
    let catalog = catalog()?;
    let mut scenario = Scenario::new(&catalog, "sitewise-monitor-lineage").await?;
    scenario
        .seed(plan(&catalog, "iotsitewise", "ListPortals")?)
        .await?;
    let mut requests = BTreeSet::new();
    for _ in 0..24 {
        let Some(lease) = scenario.store.claim(&scenario.sweep, 1001, 10_000).await? else {
            break;
        };
        let operation = lease.scope().operation().as_str().to_owned();
        let plan = plan(&catalog, "iotsitewise", &operation)?;
        let request = scenario.request(plan, &lease)?;
        let later = lease.token().is_some();
        let (items, rows, parent) = match operation.as_str() {
            "ListPortals" => (
                "portalSummaries",
                PORTALS.iter().map(|id| json!({"id":id,"name":id,"startUrl":"https://monitor.example.test","status":{"state":"ACTIVE"}})).collect::<Vec<_>>(),
                String::new(),
            ),
            "ListProjects" => {
                let portal = lease
                    .scope()
                    .parent()
                    .ok_or("project lost portal")?
                    .id
                    .as_str()
                    .to_owned();
                let ordinal = PORTALS.iter().position(|id| *id == portal).ok_or("unknown bound portal")?;
                assert_eq!(lease.scope().parent().map(|parent| parent.id.as_str()), Some(portal.as_str()));
                let project = PROJECTS.get(ordinal).ok_or("project fixture absent")?;
                (
                    "projectSummaries",
                    vec![json!({"id":project,"name":"project","description":"metadata","creationDate":1.0,"lastUpdateDate":2.0})],
                    portal,
                )
            }
            "ListDashboards" => {
                let parent = lease.scope().parent().ok_or("dashboard lost project")?;
                let project = parent
                    .id
                    .as_str()
                    .rsplit(':')
                    .next()
                    .ok_or("project identity absent")?
                    .to_owned();
                assert!(PROJECTS.contains(&project.as_str()));
                assert_eq!(parent.kind.as_str(), "AWS::IoTSiteWise::Project");
                assert!(parent
                    .id
                    .as_str()
                    .ends_with(&format!("{}:{project}", project.len())));
                (
                    "dashboardSummaries",
                    vec![json!({"id":DASHBOARD,"name":"shared-dashboard","creationDate":1.0,"lastUpdateDate":2.0})],
                    project,
                )
            }
            "ListAccessPolicies" => {
                let resource_type = lease
                    .scope()
                    .branch()
                    .ok_or("policy resource branch absent")?;
                let parent = lease.scope().parent().ok_or("policy lost resource owner")?;
                let resource_id = match resource_type {
                    "PORTAL" => {
                        let id = parent.id.as_str();
                        assert!(PORTALS.contains(&id));
                        assert_eq!(parent.kind.as_str(), "AWS::IoTSiteWise::Portal");
                        id
                    }
                    "PROJECT" => {
                        let id = parent
                            .id
                            .as_str()
                            .rsplit(':')
                            .next()
                            .ok_or("policy project identity absent")?;
                        assert!(PROJECTS.contains(&id));
                        assert_eq!(parent.kind.as_str(), "AWS::IoTSiteWise::Project");
                        assert!(parent
                            .id
                            .as_str()
                            .ends_with(&format!("{}:{id}", id.len())));
                        id
                    }
                    _ => return Err("unreviewed policy resource branch".into()),
                };
                let key = resource_type.to_ascii_lowercase();
                (
                    "accessPolicySummaries",
                    vec![json!({"id":POLICY,
                        "identity":{"iamUser":{"arn":"arn:aws:iam::123456789012:user/inventory-reference"}},
                        "resource":{key:{"id":resource_id}},"permission":"VIEWER","creationDate":1.0,"lastUpdateDate":2.0})],
                    format!("{resource_type}/{resource_id}"),
                )
            }
            _ => return Err(format!("forbidden unexpected Monitor child {operation}").into()),
        };
        assert!(requests.insert((operation.clone(), parent.clone(), later)),);
        let response = if later {
            json!({items:rows})
        } else {
            json!({items:[],"nextToken":"resume-monitor"})
        };
        let keys = scenario
            .apply(&catalog, plan, lease, &request, response)
            .await?;
        let wire = scenario.last_request()?;
        assert_eq!(wire.method, http::Method::GET);
        if later {
            assert_eq!(query(&wire, "nextToken")?, "resume-monitor");
        }
        match operation.as_str() {
            "ListProjects" => assert_eq!(query(&wire, "portalId")?, parent),
            "ListDashboards" => assert_eq!(query(&wire, "projectId")?, parent),
            "ListAccessPolicies" => {
                let (resource_type, resource_id) = parent
                    .split_once('/')
                    .ok_or("policy scope fixture malformed")?;
                assert_eq!(query(&wire, "resourceType")?, resource_type);
                assert_eq!(query(&wire, "resourceId")?, resource_id);
                assert!(wire.uri.query().is_none_or(|query| {
                    ["identityType=", "identityId=", "iamArn="]
                        .iter()
                        .all(|filter| !query.contains(filter))
                }));
            }
            _ => {}
        }
        if later && operation == "ListDashboards" {
            assert_eq!(
                keys.first()
                    .ok_or("dashboard was not projected")?
                    .id
                    .as_str(),
                format!("{}:{parent}|{}:{DASHBOARD}", parent.len(), DASHBOARD.len())
            );
        }
        if later && operation == "ListAccessPolicies" {
            let (kind, id) = parent
                .split_once('/')
                .ok_or("policy scope fixture malformed")?;
            assert_eq!(
                keys.first().ok_or("policy was not projected")?.id.as_str(),
                format!(
                    "{}:{kind}|{}:{id}|{}:{POLICY}",
                    kind.len(),
                    id.len(),
                    POLICY.len()
                )
            );
        }
    }
    assert_eq!(requests.len(), 18);
    assert!(
        scenario
            .store
            .claim(&scenario.sweep, 1001, 10_000)
            .await?
            .is_none(),
    );
    let reader = scenario.reader().await?;
    let counts: Vec<(String, i64)> = sqlx::query_as(
        r#"SELECT kind,COUNT(*) FROM resource_facets GROUP BY kind ORDER BY kind COLLATE "C""#,
    )
    .fetch_all(&reader)
    .await?;
    assert_eq!(
        counts,
        vec![
            ("AWS::IoTSiteWise::AccessPolicy".to_owned(), 4),
            ("AWS::IoTSiteWise::Dashboard".to_owned(), 2),
            ("AWS::IoTSiteWise::Portal".to_owned(), 2),
            ("AWS::IoTSiteWise::Project".to_owned(), 2)
        ]
    );
    let ids: Vec<String> = sqlx::query_scalar(
        r#"SELECT id FROM resource_facets WHERE kind='AWS::IoTSiteWise::Dashboard' ORDER BY id COLLATE "C""#,
    )
    .fetch_all(&reader)
    .await?;
    assert_eq!(
        ids,
        PROJECTS
            .iter()
            .map(|project| format!(
                "{}:{project}|{}:{DASHBOARD}",
                project.len(),
                DASHBOARD.len()
            ))
            .collect::<Vec<_>>()
    );
    let policy_ids: Vec<String> = sqlx::query_scalar(
        r#"SELECT id FROM resource_facets WHERE kind='AWS::IoTSiteWise::AccessPolicy' ORDER BY id COLLATE "C""#,
    )
    .fetch_all(&reader)
    .await?;
    let expected_policies = [("PORTAL", PORTALS), ("PROJECT", PROJECTS)]
        .into_iter()
        .flat_map(|(kind, item_ids)| {
            item_ids.into_iter().map(move |id| {
                format!(
                    "{}:{kind}|{}:{id}|{}:{POLICY}",
                    kind.len(),
                    id.len(),
                    POLICY.len()
                )
            })
        })
        .collect::<Vec<_>>();
    assert_eq!(policy_ids, expected_policies);
    let edges = crate::test_store::projection_edges(&scenario.store, None, 20).await?;
    assert_eq!(edges.edges.len(), 8);
    for edge in edges.edges {
        match edge.relation.as_str() {
            "IN_PORTAL" => {
                let prefix = if edge.from.kind.as_str() == "AWS::IoTSiteWise::AccessPolicy" {
                    "6:PORTAL|"
                } else {
                    ""
                };
                assert!(edge.from.id.as_str().starts_with(&format!(
                    "{prefix}{}:{}|",
                    edge.to.id.as_str().len(),
                    edge.to.id.as_str()
                )),);
            }
            "IN_PROJECT" => {
                let project = edge
                    .to
                    .id
                    .as_str()
                    .rsplit('|')
                    .next()
                    .and_then(|part| part.split_once(':'))
                    .ok_or("project tuple malformed")?
                    .1;
                let expected = if edge.from.kind.as_str() == "AWS::IoTSiteWise::AccessPolicy" {
                    format!(
                        "7:PROJECT|{}:{project}|{}:{POLICY}",
                        project.len(),
                        POLICY.len()
                    )
                } else {
                    format!(
                        "{}:{project}|{}:{DASHBOARD}",
                        project.len(),
                        DASHBOARD.len()
                    )
                };
                assert_eq!(edge.from.id.as_str(), expected);
            }
            _ => return Err("unexpected Monitor graph relation".into()),
        }
    }
    reader.close().await;
    scenario.finish().await?;
    Ok(())
}

#[test]
fn given_same_project_id_when_parent_request_changes_then_identity_is_parent_qualified_and_missing_context_is_rejected()
-> TestResult {
    use crate::{input, record};
    use inventory_core::{inventory::DiscoveryContext, record::Value};
    let catalog = catalog()?;
    let plan = plan(&catalog, "iotsitewise", "ListProjects")?;
    let portal_path = plan
        .bindings()
        .first()
        .ok_or("portal binding absent")?
        .path
        .clone();
    let request = input::merge_input(
        &inventory_core::record::Record::encode(&Value::Map(Default::default()))?,
        &[input::InputField {
            path: portal_path,
            value: Value::Text(PORTALS.first().ok_or("portal absent")?.to_string()),
        }],
    )?;
    let response = crate::record::policy_dfgk_tests::fixture::decode_with_request(
        &catalog,
        plan,
        &request,
        &serde_json::to_vec(
            &json!({"projectSummaries":[{"id":PROJECTS.first().ok_or("project absent")?,"name":"same"}]}),
        )?,
    )?;
    let rows = record::item_records(&response, plan.items())?;
    let row = rows.first().ok_or("project row absent")?;
    let path = plan
        .bindings()
        .first()
        .ok_or("portal binding absent")?
        .path
        .clone();
    let keys = PORTALS
        .iter()
        .map(|portal| {
            let next_request = input::merge_input(
                &inventory_core::record::Record::encode(&Value::Map(Default::default()))?,
                &[input::InputField {
                    path: path.clone(),
                    value: Value::Text((*portal).to_owned()),
                }],
            )?;
            Ok(record::resource_id_with_context(
                row,
                plan.identity(),
                None,
                &DiscoveryContext::empty(),
                &next_request,
            )?
            .as_str()
            .to_owned())
        })
        .collect::<TestResult<Vec<_>>>()?;
    assert_ne!(keys.first(), keys.get(1));
    assert_eq!(keys.len(), 2);
    assert!(matches!(
        record::resource_id(row, plan.identity(), None),
        Err(crate::SweepError::Operation(
            "identity requires actual request context"
        ))
    ),);
    Ok(())
}
