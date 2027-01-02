use super::*;
#[tokio::test]
async fn given_identical_workmail_native_child_ids_when_one_actual_producer_retires_then_one_multiowned_child_and_the_other_exact_owner_survive()
-> TestResult {
    let catalog = RuntimeCatalog::from_bytes(catalog::bytes()?)?;
    let mut scenario = Scenario::new(&catalog, "tz-mail-shared-native-identities").await?;
    let organizations = [
        "m-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "m-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
    ];
    let mut user_history = Vec::new();
    for round in 0..3 {
        scenario =
            run_mail_round(scenario, &catalog, &organizations, round, &mut user_history).await?;
    }
    Ok(())
}

async fn run_mail_round<'a, 'catalog>(
    mut scenario: Scenario<'a, 'catalog>,
    catalog: &'a RuntimeCatalog<'catalog>,
    organizations: &[&str; 2],
    round: usize,
    user_history: &mut Vec<SourceHistory>,
) -> TestResult<Scenario<'a, 'catalog>> {
    scenario.sweep = SweepId::new(format!("tz-mail-shared-native-identities-{round}"))?;
    scenario
        .seed_planned(catalog, "workmail", &["ListOrganizations"])
        .await?;
    let mut branches = Vec::new();
    while let Some(lease) = scenario.store.claim(&scenario.sweep, 1000, 10000).await? {
        let plan = catalog
            .lookup("workmail", lease.scope().operation().as_str())
            .ok_or("shared collision producer absent")?;
        let (request, wire) = scenario.request(plan, &lease).await?;
        let native: Json = serde_json::from_slice(wire.body())?;
        let body = if round > 0 && plan.operation_name() == "ListUsers" {
            assert!(organizations.contains(&text(&request, "OrganizationId")?));
            json!({"Users":[]})
        } else {
            response(plan, &lease, &native, &mut branches, true)?
        };
        scenario.apply(catalog, plan, lease, &request, body).await?;
        scenario = scenario.reopen(catalog).await?;
    }
    let retired = round == 2;
    let mut expected_branches = Vec::new();
    for _ in organizations {
        expected_branches.extend([
            "WorkMailAlias:group",
            "WorkMailAlias:resource",
            "WorkMailEntityGroup:group",
            "WorkMailMailboxPermission:resource",
        ]);
        if round == 0 {
            expected_branches.extend([
                "WorkMailAlias:user",
                "WorkMailEntityGroup:user",
                "WorkMailMailboxPermission:user",
            ]);
        }
    }
    expected_branches.sort();
    branches.sort();
    assert_eq!(branches, expected_branches);
    scenario
        .assert_ids(
            "AWS::ApiOnly::WorkMailUser",
            if retired {
                Vec::new()
            } else {
                organizations
                    .iter()
                    .map(|org| correlated(&[org, "collision"]))
                    .collect()
            },
        )
        .await?;
    for (kind, parents, prefix) in [
        ("WorkMailAlias", &["user", "group", "resource"][..], "alias"),
        (
            "WorkMailEntityGroup",
            &["user", "group"][..],
            "entity-group",
        ),
        (
            "WorkMailMailboxPermission",
            &["user", "resource"][..],
            "grantee",
        ),
    ] {
        let inner_kind = format!("AWS::ApiOnly::{kind}");
        let local = local_id(prefix, "shared");
        scenario
            .assert_ids(
                &inner_kind,
                organizations
                    .iter()
                    .map(|org| correlated(&[org, "collision", &local]))
                    .collect(),
            )
            .await?;
        let edges = organizations
            .iter()
            .flat_map(|org| {
                parents.iter().filter_map(|parent| {
                    if retired && *parent == "user" {
                        return None;
                    }
                    let target = match *parent {
                        "user" => "WorkMailUser",
                        "group" => "WorkMailGroup",
                        _ => "WorkMailResource",
                    };
                    Some((
                        correlated(&[org, "collision", &local]),
                        format!("AWS::ApiOnly::{target}"),
                        correlated(&[org, "collision"]),
                    ))
                })
            })
            .collect();
        scenario
            .assert_edges(&inner_kind, "FOR_ENTITY", edges)
            .await?;
    }
    assert_shared_facets(&scenario, organizations, retired, user_history).await?;
    Ok(scenario)
}

type FacetRow = (String, String, String, String, String, String, Vec<u8>);
type ExpectedFacetRow = (String, String, String, String, String, String);

type SourceHistory = (
    String,
    String,
    String,
    String,
    Vec<u8>,
    Vec<u8>,
    String,
    i64,
);

fn assert_permission_values(
    kind: &str,
    parent_kind: &str,
    bytes: Vec<u8>,
    permission_field: inventory_core::record::FieldId,
) -> TestResult {
    if kind != "AWS::ApiOnly::WorkMailMailboxPermission" {
        return Ok(());
    }
    let facet = Record::from_bytes(bytes)?;
    let permissions = record::path_value(facet.root(), &[permission_field])?
        .ok_or("permission facet omitted native metadata")?
        .to_value()?;
    let expected = if parent_kind == "AWS::ApiOnly::WorkMailUser" {
        "READ"
    } else {
        "FULL_ACCESS"
    };
    assert_eq!(
        permissions,
        Value::List(vec![Value::Text(expected.to_owned())])
    );
    Ok(())
}

async fn assert_shared_facets(
    scenario: &Scenario<'_, '_>,
    organizations: &[&str],
    retired: bool,
    user_history: &mut Vec<SourceHistory>,
) -> TestResult {
    let reader = scenario.reader().await?;
    let rows: Vec<FacetRow> = sqlx::query_as(
        "SELECT f.account,f.region,f.kind,f.id,p.parent_kind,p.parent_id,f.record FROM resource_facets f JOIN resource_parents p ON p.child_account=f.account AND p.child_region=f.region AND p.child_kind=f.kind AND p.child_id=f.id AND p.scope_key=f.source_key WHERE f.kind IN ('AWS::ApiOnly::WorkMailAlias','AWS::ApiOnly::WorkMailEntityGroup','AWS::ApiOnly::WorkMailMailboxPermission') ORDER BY f.account,f.region,f.kind,f.id,p.parent_kind,p.parent_id"
    ).fetch_all(&reader).await?;
    let mut actual = Vec::new();
    let permission_field = FIELDS
        .as_ref()
        .map_err(|error| error.clone())?
        .id("PermissionValues")
        .ok_or("pinned PermissionValues absent")?;
    for (account, region, kind, id, parent_kind, parent_id, bytes) in rows {
        assert_permission_values(&kind, &parent_kind, bytes, permission_field)?;
        actual.push((account, region, kind, id, parent_kind, parent_id));
    }
    let mut expected = expected_facet_rows(organizations, retired);
    expected.sort();
    assert_eq!(actual, expected);
    if retired {
        let table: String = sqlx::query_scalar(
            "SELECT table_name FROM inventory.kinds WHERE kind='AWS::ApiOnly::WorkMailMailboxPermission'",
        )
        .fetch_one(&reader)
        .await?;
        let query = format!(
            "SELECT account,region,id,record FROM inventory.\"{table}\" ORDER BY account,region,id"
        );
        let canonical: Vec<(String, String, String, Vec<u8>)> =
            sqlx::query_as(sqlx::AssertSqlSafe(query.as_str()))
                .fetch_all(&reader)
                .await?;
        let mut keys = Vec::new();
        for (account, region, id, bytes) in canonical {
            let record = Record::from_bytes(bytes)?;
            let permissions = record::path_value(record.root(), &[permission_field])?
                .ok_or("surviving canonical row lost permissions")?
                .to_value()?;
            assert_eq!(
                permissions,
                Value::List(vec![Value::Text("FULL_ACCESS".to_owned())])
            );
            keys.push((account, region, id));
        }
        let mut expected_keys: Vec<_> = organizations
            .iter()
            .map(|org| {
                (
                    "123456789012".to_owned(),
                    "us-east-1".to_owned(),
                    correlated(&[org, "collision", &local_id("grantee", "shared")]),
                )
            })
            .collect();
        expected_keys.sort();
        assert_eq!(keys, expected_keys);
    }
    let history = |owner: Option<&'static str>| {
        sqlx::query_as::<_, SourceHistory>(
            "SELECT f.account,f.region,f.kind,f.id,f.source_key,f.record,
                    s.observed_sweep,s.missing_complete
             FROM resource_facets f
             LEFT JOIN resource_scopes s ON
                (s.account,s.region,s.kind,s.id,s.scope_key) =
                (f.account,f.region,f.kind,f.id,f.source_key)
             LEFT JOIN resource_parents p ON
                (p.child_account,p.child_region,p.child_kind,p.child_id,p.scope_key) =
                (f.account,f.region,f.kind,f.id,f.source_key)
             WHERE f.kind IN ('AWS::ApiOnly::WorkMailAlias',
                              'AWS::ApiOnly::WorkMailEntityGroup',
                              'AWS::ApiOnly::WorkMailMailboxPermission')
               AND p.parent_kind IS NOT DISTINCT FROM $1::text
             ORDER BY f.account,f.region,f.kind,f.id,f.source_key",
        )
        .bind(owner)
        .fetch_all(&reader)
    };
    let linked = history(Some("AWS::ApiOnly::WorkMailUser")).await?;
    let detached = history(None).await?;
    if retired {
        assert!(linked.is_empty());
        assert_eq!(detached, *user_history);
    } else {
        assert!(detached.is_empty());
        assert_eq!(linked.len(), 6);
        if user_history.is_empty() {
            *user_history = linked;
        } else {
            assert_eq!(linked, *user_history);
        }
    }
    reader.close().await;
    Ok(())
}

fn expected_facet_rows(organizations: &[&str], retired: bool) -> Vec<ExpectedFacetRow> {
    let kinds = [
        (
            "WorkMailAlias",
            &["WorkMailUser", "WorkMailGroup", "WorkMailResource"][..],
            "alias",
        ),
        (
            "WorkMailEntityGroup",
            &["WorkMailUser", "WorkMailGroup"][..],
            "entity-group",
        ),
        (
            "WorkMailMailboxPermission",
            &["WorkMailUser", "WorkMailResource"][..],
            "grantee",
        ),
    ];
    organizations
        .iter()
        .flat_map(|org| {
            kinds.into_iter().flat_map(move |(kind, parents, prefix)| {
                parents.iter().filter_map(move |parent| {
                    if retired && *parent == "WorkMailUser" {
                        return None;
                    }
                    Some((
                        "123456789012".to_owned(),
                        "us-east-1".to_owned(),
                        format!("AWS::ApiOnly::{kind}"),
                        correlated(&[org, "collision", &local_id(prefix, "shared")]),
                        format!("AWS::ApiOnly::{parent}"),
                        correlated(&[org, "collision"]),
                    ))
                })
            })
        })
        .collect()
}
