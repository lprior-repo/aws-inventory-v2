use super::*;

#[test]
fn same_function_name_in_distinct_regions_keeps_exact_role_paths_and_accounts() -> TestResult {
    let catalog = catalog()?;
    let east = FUNCTION_ARN.replace(REGION, "us-east-1");
    let east_role = "arn:aws:iam::111111111111:role/service-role/events-worker";
    let other_role = ROLE_ARN.replace(OWNER, ORG_OWNER);
    let role = |arn: &str, name: &str, path: &str| {
        Record::encode(&map([
            ("Arn", text(arn)),
            ("RoleName", text(name)),
            ("Path", text(path)),
        ]))
    };
    let function = |arn: &str, next_role: &str| {
        Record::encode(&map([
            ("FunctionArn", text(arn)),
            ("Role", text(next_role)),
        ]))
    };
    let west_target = role(ROLE_ARN, "engine", "/team/")?;
    let east_target = role(east_role, "events-worker", "/service-role/")?;
    let other_target = role(&other_role, "engine", "/team/")?;
    let west_function = function(FUNCTION_ARN, ROLE_ARN)?;
    let east_function = function(&east, east_role)?;
    let targets = [
        row(ROLE, ROLE_ARN, &west_target),
        row(ROLE, east_role, &east_target),
        Stored {
            account: ORG_OWNER,
            ..row(ROLE, &other_role, &other_target)
        },
    ];
    let functions = [
        row(FUNCTION, FUNCTION_ARN, &west_function),
        Stored {
            region: "us-east-1",
            ..row(FUNCTION, &east, &east_function)
        },
    ];
    let edges = iam_edges(targets.into_iter().chain(functions), catalog);
    assert_eq!(edges.len(), 2);
    for (region, id, current_role) in [
        (REGION, FUNCTION_ARN, ROLE_ARN),
        ("us-east-1", east.as_str(), east_role),
    ] {
        assert!(edges.iter().any(|e| e.from.region == region
            && e.from.id == id
            && e.to.id == current_role
            && e.to.account == OWNER));
    }
    let wrong = function(FUNCTION_ARN, &other_role)?;
    assert!(
        iam_edges(
            targets
                .into_iter()
                .chain([row(FUNCTION, FUNCTION_ARN, &wrong)]),
            catalog
        )
        .is_empty()
    );
    for bad in [
        role(ROLE_ARN, "engine", "/other/")?,
        role(ROLE_ARN, "worker", "/team/")?,
    ] {
        assert!(
            iam_edges(
                [
                    row(ROLE, ROLE_ARN, &bad),
                    row(FUNCTION, FUNCTION_ARN, &west_function)
                ],
                catalog
            )
            .is_empty()
        );
    }
    Ok(())
}

#[test]
fn a_wrong_partition_or_embedded_role_path_cannot_supply_a_profile_or_delivery_role() -> TestResult
{
    let catalog = catalog()?;
    let role = Record::encode(&map([("Arn", text(ROLE_ARN))]))?;
    let profile = Record::encode(&map([
        ("Arn", text(PROFILE_ARN)),
        (
            "Roles",
            Value::List(vec![map([
                ("Arn", text(ROLE_ARN)),
                ("RoleName", text("engine")),
                ("Path", text("/different/")),
            ])]),
        ),
    ]))?;
    let log = Record::encode(&map([
        ("FlowLogId", text("fl-1")),
        ("DeliverLogsPermissionArn", text(ROLE_ARN)),
    ]))?;
    let instance = Record::encode(&map([
        ("InstanceId", text("i-1")),
        ("IamInstanceProfile", map([("Arn", text(PROFILE_ARN))])),
    ]))?;
    let edges = iam_edges(
        [
            row(ROLE, ROLE_ARN, &role),
            row(PROFILE, PROFILE_ARN, &profile),
            Stored {
                region: "us-gov-west-1",
                ..row(FLOW_LOG, "fl-1", &log)
            },
            Stored {
                region: "cn-north-1",
                ..row(INSTANCE, "i-1", &instance)
            },
        ],
        catalog,
    );
    assert!(edges.is_empty());
    Ok(())
}

#[test]
fn policy_boundaries_match_both_known_encodings_without_cross_account_or_partition_joins()
-> TestResult {
    let catalog = catalog()?;
    let user = "arn:aws:iam::111111111111:user/accounting/billing+reader";
    let foreign = POLICY_ARN.replace(OWNER, ORG_OWNER);
    let other_partition = POLICY_ARN.replace("arn:aws:", "arn:aws-cn:");
    let policy = |arn: &str| {
        Record::encode(&map([
            ("Arn", text(arn)),
            ("Path", text("/team/")),
            ("PolicyName", text("guard")),
        ]))
    };
    let owned = policy(POLICY_ARN)?;
    let cross_account = policy(&foreign)?;
    let cross_partition = policy(&other_partition)?;
    let targets = [
        row(POLICY, POLICY_ARN, &owned),
        Stored {
            account: ORG_OWNER,
            ..row(POLICY, &foreign, &cross_account)
        },
        row(POLICY, &other_partition, &cross_partition),
    ];
    for (kind, id) in [(ROLE, ROLE_ARN), (USER, user)] {
        for (arn, variant, count) in [
            (POLICY_ARN, "Policy", 1),
            (POLICY_ARN, "PermissionsBoundaryPolicy", 1),
            (POLICY_ARN, "PermissionsPolicy", 0),
            (foreign.as_str(), "Policy", 0),
            (other_partition.as_str(), "Policy", 0),
        ] {
            let record = Record::encode(&map([
                ("Arn", text(id)),
                (
                    "PermissionsBoundary",
                    map([
                        ("PermissionsBoundaryArn", text(arn)),
                        ("PermissionsBoundaryType", text(variant)),
                    ]),
                ),
            ]))?;
            let edges = iam_edges(targets.into_iter().chain([row(kind, id, &record)]), catalog);
            check_boundary_edges(edges, id, count);
        }
    }
    Ok(())
}

fn check_boundary_edges(edges: Vec<GraphEdge>, id: &str, count: usize) {
    assert_eq!(edges.len(), count);
    for edge in edges {
        assert_eq!(edge.relation, "PERMISSIONS_BOUNDARY_FOR");
        assert_eq!(edge.from.id, POLICY_ARN);
        assert_eq!(edge.to.id, id);
    }
}

#[test]
fn explicit_account_trust_survives_a_nested_role_path_only_when_the_arn_agrees() -> TestResult {
    let catalog = catalog()?;
    let org_arn = ORG_ARN.replace(OWNER, ORG_OWNER);
    let org = Record::encode(&map([("Id", text(ORG_OWNER)), ("Arn", text(&org_arn))]))?;
    let member = row(ACCOUNT, &org_arn, &org);
    let statement = map([
        ("effect", text("Allow")),
        ("actions", Value::List(vec![text("sts:AssumeRole")])),
        ("has_not_action", Value::Bool(false)),
        ("has_not_principal", Value::Bool(false)),
        (
            "principals",
            map([(
                "AWS",
                Value::List(vec![text("arn:aws:iam::222222222222:root")]),
            )]),
        ),
    ]);
    let id = "arn:aws:iam::111111111111:role/operations/team/engine";
    for (path, n) in [("/operations/team/", 1), ("/team/", 0)] {
        let record = Record::encode(&map([
            ("Arn", text(id)),
            ("RoleName", text("engine")),
            ("Path", text(path)),
            (
                "AssumeRolePolicyDocument",
                map([
                    ("trust_policy_values_omitted", Value::Bool(true)),
                    ("trust_statements", Value::List(vec![statement.clone()])),
                ]),
            ),
        ]))?;
        let edges = iam_edges([row(ROLE, id, &record), member], catalog);
        assert_eq!(edges.len(), n);
        for edge in edges {
            assert_eq!(relation(&edge), (ROLE, "DECLARES_TRUST", ACCOUNT));
            assert_eq!(edge.from.id, id);
            assert_eq!(edge.to.id, org_arn);
        }
    }
    Ok(())
}
