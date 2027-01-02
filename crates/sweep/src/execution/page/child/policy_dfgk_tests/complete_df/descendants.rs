use super::*;

mod administration;
mod lineage;

fn environment(name: &str) -> String {
    format!("env-{}", name.repeat(10))
}
fn environment_arn(id: &str) -> String {
    format!("arn:aws:evs:us-east-1:123456789012:environment/{id}")
}
fn connector_secret(second: bool) -> String {
    format!(
        "arn:aws:secretsmanager:us-east-1:123456789012:secret:evs-{}-AbCdEf",
        leaf(second)
    )
}

fn seed_environment(nodes: &mut Nodes, edges: &mut Edges, name: &str) {
    let environment = environment(name);
    let arn = environment_arn(&environment);
    node(nodes, "AWS::EVS::Environment", &arn);
    for second in [false, true] {
        seed_environment_page(nodes, edges, &environment, &arn, second);
    }
}

fn seed_environment_page(
    nodes: &mut Nodes,
    edges: &mut Edges,
    environment: &str,
    arn: &str,
    second: bool,
) {
    for (kind, local) in [
        ("AWS::ApiOnly::EVSHost", format!("host-{}", leaf(second))),
        (
            "AWS::ApiOnly::EVSConnector",
            format!("connector-{}", leaf(second)),
        ),
        (
            "AWS::ApiOnly::EVSVlan",
            if second { "4094" } else { "1" }.to_owned(),
        ),
    ] {
        let id = key(&[environment, &local]);
        node(nodes, kind, &id);
        edge(
            edges,
            &(kind, id.as_str()),
            &("AWS::EVS::Environment", arn),
            "IN_ENVIRONMENT",
        );
    }
    let connector = key(&[environment, &format!("connector-{}", leaf(second))]);
    edge(
        edges,
        &("AWS::ApiOnly::EVSConnector", connector.as_str()),
        &(
            "AWS::SecretsManager::Secret",
            connector_secret(second).as_str(),
        ),
        "USES_SECRET",
    );
}

#[tokio::test]
async fn given_two_evs_environments_when_numeric_vlan_host_and_connector_pages_run_then_colliding_local_ids_remain_distinct()
-> TestResult {
    let mut nodes = Nodes::new();
    let mut edges = Edges::new();
    for second in [false, true] {
        node(
            &mut nodes,
            "AWS::SecretsManager::Secret",
            &connector_secret(second),
        );
    }
    for name in ["a", "b"] {
        seed_environment(&mut nodes, &mut edges, name);
    }
    run(
        &SeedOperations {
            service: "evs",
            roots: &["ListEnvironments"],
            dependencies: &[("secrets-manager", "ListSecrets")],
        },
        14,
        evs_response,
        nodes,
        edges,
    )
    .await
}

fn evs_response(
    operation: &str,
    request: &Record,
    second: bool,
) -> TestResult<(Json, Option<String>)> {
    if operation == "ListSecrets" {
        assert!(!second);
        let secrets:Vec<_>=[false,true].into_iter().map(|page|json!({"ARN":connector_secret(page),"Name":format!("evs-{}",leaf(page)),"Tags":[]})).collect();
        return Ok((json!({"SecretList":secrets}), None));
    }
    if operation == "ListEnvironments" {
        assert!(!second);
        let environments:Vec<_>=["a","b"].into_iter().map(|name| {
            let id=environment(name);
            json!({"environmentId":id,"environmentArn":environment_arn(&id),"environmentName":name,"environmentState":"CREATED"})
        }).collect();
        return Ok((json!({"environmentSummaries":environments}), None));
    }
    let environment = string(request, "environmentId")?;
    assert!(
        [self::environment("a"), self::environment("b")]
            .iter()
            .any(|expected| expected == environment)
    );
    let body = match operation {
        "ListEnvironmentHosts" => {
            json!({"environmentHosts":[{"hostName":format!("host-{}",leaf(second)),"ec2InstanceId":"i-0123456789abcdef0","hostState":"CREATED","ipAddress":"10.0.0.10"}]})
        }
        "ListEnvironmentConnectors" => {
            json!({"connectors":[{"environmentId":environment,"connectorId":format!("connector-{}",leaf(second)),"applianceFqdn":"connector.example.invalid","secretArn":connector_secret(second),"state":"CREATED"}]})
        }
        "ListEnvironmentVlans" => {
            json!({"environmentVlans":[{"vlanId":if second {4094} else {1},"cidr":"10.0.0.0/24","vlanState":"CREATED","subnetId":"subnet-0123456789abcdef0"}]})
        }
        _ => return Err(format!("unexpected EVS operation {operation}").into()),
    };
    Ok((paginated(body, second, "nextToken")?, None))
}

async fn reject_invalid_vlan_case(
    catalog: &RuntimeCatalog<'_>,
    invalid: &Json,
    expected: Option<&str>,
) -> TestResult {
    let scenario = Scenario::new(catalog, "invalid-native-evs-vlan").await?;
    scenario
        .seed(fixture::plan(catalog, "evs", "ListEnvironments")?)
        .await?;
    let mut rejected = false;
    for _ in 0..13 {
        rejected = drive_invalid_vlan_page(&scenario, catalog, invalid, expected).await?;
        if rejected {
            break;
        }
    }
    assert!(rejected, "native VLAN request was never reached");
    let reader = scenario.reader().await?;
    let count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM resources WHERE kind='AWS::ApiOnly::EVSVlan'")
            .fetch_one(&reader)
            .await?;
    assert_eq!(count, 0);
    reader.close().await;
    Ok(())
}

async fn drive_invalid_vlan_page(
    scenario: &Scenario<'_, '_>,
    catalog: &RuntimeCatalog<'_>,
    invalid: &Json,
    expected: Option<&str>,
) -> TestResult<bool> {
    let lease = scenario
        .store
        .claim(&scenario.sweep, 1001, 10_000)
        .await?
        .ok_or("bound VLAN work lost")?;
    let operation = lease.scope().operation().as_str().to_owned();
    let plan = fixture::plan(catalog, "evs", &operation)?;
    let (request, _) = scenario.prepared_request(plan, &lease).await?;
    if operation != "ListEnvironmentVlans" {
        let (body, _) = evs_response(&operation, &request, lease.token().is_some())?;
        scenario.apply(catalog, plan, lease, &request, body).await?;
        return Ok(false);
    }
    assert!(lease.scope().parent().is_some());
    let body = json!({"environmentVlans":[invalid]});
    reject_invalid_vlan(
        scenario,
        plan,
        lease,
        VlanPage {
            request: &request,
            body,
        },
        expected,
    )
    .await?;
    Ok(true)
}

#[tokio::test]
async fn given_a_real_bound_vlan_page_when_identity_is_missing_noninteger_or_outside_smithy_integer_then_no_vlan_is_committed()
-> TestResult {
    for (invalid, expected) in [
        (json!({}), Some("modeled identity path is absent")),
        (
            json!({"vlanId":null}),
            Some("modeled identity operand must be integer"),
        ),
        (json!({"vlanId":"1"}), None),
        (json!({"vlanId":1.5}), None),
        (
            json!({"vlanId":2147483648_i64}),
            Some("modeled identity integer is out of range"),
        ),
        (
            json!({"vlanId":-2147483649_i64}),
            Some("modeled identity integer is out of range"),
        ),
    ] {
        let catalog = catalog::catalog()?;
        reject_invalid_vlan_case(&catalog, &invalid, expected).await?;
    }
    Ok(())
}
struct VlanPage<'a> {
    request: &'a Record,
    body: Json,
}

async fn reject_invalid_vlan(
    scenario: &Scenario<'_, '_>,
    plan: &CallablePlan<'_>,
    lease: WorkLease,
    page: VlanPage<'_>,
    expected: Option<&str>,
) -> TestResult {
    let VlanPage { request, body } = page;
    if let Some(present_expected) = expected {
        let error = match scenario
            .apply(scenario.catalog, plan, lease, request, body)
            .await
        {
            Ok(()) => {
                return Err("invalid native VLAN identity committed successfully".into());
            }
            Err(error) => error,
        };
        let Some(SweepError::Operation(actual)) = error.downcast_ref::<SweepError>() else {
            return Err(format!("wrong native identity error: {error}").into());
        };
        assert_eq!(*actual, present_expected);
        return Ok(());
    }
    let error = scenario
        .sdk_response_error(plan, &lease, request, body.clone())
        .await?;
    assert_eq!(error.kind, inventory_sdk_runtime::SdkErrorKind::Permanent);
    assert_eq!(error.message, "HTTP 200 OK");
    let apply_error = match scenario
        .apply(scenario.catalog, plan, lease, request, body)
        .await
    {
        Ok(()) => return Err("invalid native VLAN identity was committed".into()),
        Err(failed_error) => failed_error,
    };
    assert!(apply_error.is::<SweepError>());
    Ok(())
}
