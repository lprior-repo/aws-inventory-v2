#![expect(
    clippy::panic_in_result_fn,
    reason = "assertions compare edges after fallible record encoding"
)]

use super::*;
use inventory_core::record::{Key as Field, Record, Value};

type TestResult = Result<(), Box<dyn std::error::Error>>;
const OWNER: &str = "111111111111";
const ORG_OWNER: &str = "222222222222";
const REGION: &str = "us-west-2";
const ORG_ARN: &str = "arn:aws:organizations::222222222222:account/o-abcdef1234/111111111111";
const ROLE_ARN: &str = "arn:aws:iam::111111111111:role/team/engine";
const POLICY_ARN: &str = "arn:aws:iam::111111111111:policy/team/guard";
const PROFILE_ARN: &str = "arn:aws:iam::111111111111:instance-profile/team/runner";
const FUNCTION_ARN: &str = "arn:aws:lambda:us-west-2:111111111111:function:compute";
const SUB_ARN: &str =
    "arn:aws:sns:us-west-2:111111111111:alerts:abcdef00-0123-4567-89ab-cdef01234567";

fn catalog() -> Result<Catalog<'static>, inventory_core::catalog::CatalogError> {
    Catalog::borrow(include_bytes!("../../../../../../catalog/aws-api.catalog"))
}

fn text(value: &str) -> Value {
    Value::Text(value.into())
}

fn map<const N: usize>(entries: [(&str, Value); N]) -> Value {
    Value::Map(
        entries
            .into_iter()
            .map(|(k, v)| (Field::Name(k.into()), v))
            .collect(),
    )
}

fn row<'a>(kind: &'a str, id: &'a str, record: &'a Record) -> Stored<'a> {
    Stored {
        account: if kind == ACCOUNT { ORG_OWNER } else { OWNER },
        region: match kind {
            INSTANCE | FUNCTION | SUBSCRIPTION | FLOW_LOG => REGION,
            _ => "global",
        },
        kind,
        id,
        record: record.as_bytes(),
    }
}

fn relation(edge: &GraphEdge) -> (&str, &str, &str) {
    (&edge.from.kind, &edge.relation, &edge.to.kind)
}

#[test]
fn account_membership_uses_named_member_and_deployment_links_preserve_direction() -> TestResult {
    let catalog = catalog()?;
    let org = Record::encode(&map([("Id", text(OWNER)), ("Arn", text(ORG_ARN))]))?;
    let role = Record::encode(&map([
        ("Arn", text(ROLE_ARN)),
        ("RoleId", text("stable")),
        (
            "PermissionsBoundary",
            map([("PermissionsBoundaryArn", text(POLICY_ARN))]),
        ),
    ]))?;
    let policy = Record::encode(&map([
        ("Arn", text(POLICY_ARN)),
        ("AttachmentCount", Value::Int(2)),
    ]))?;
    let profile = Record::encode(&map([
        ("Arn", text(PROFILE_ARN)),
        ("InstanceProfileId", text("profile-id")),
        (
            "Roles",
            Value::List(vec![map([
                ("Arn", text(ROLE_ARN)),
                ("RoleId", text("stable")),
            ])]),
        ),
    ]))?;
    let instance = Record::encode(&map([
        ("InstanceId", text("i-123")),
        (
            "IamInstanceProfile",
            map([("Arn", text(PROFILE_ARN)), ("Id", text("profile-id"))]),
        ),
    ]))?;
    let function = Record::encode(&Value::Map(
        [
            (
                Field::Field(
                    catalog
                        .field_id("FunctionArn")?
                        .ok_or("missing FunctionArn")?,
                ),
                text(FUNCTION_ARN),
            ),
            (
                Field::Field(catalog.field_id("Role")?.ok_or("missing Role")?),
                text(ROLE_ARN),
            ),
        ]
        .into_iter()
        .collect(),
    ))?;
    let rows = [
        row(INSTANCE, "i-123", &instance),
        row(PROFILE, PROFILE_ARN, &profile),
        row(FUNCTION, FUNCTION_ARN, &function),
        row(POLICY, POLICY_ARN, &policy),
        row(ROLE, ROLE_ARN, &role),
        row(ACCOUNT, ORG_ARN, &org),
    ];
    let edges = iam_edges(rows, catalog);
    assert_eq!(edges, iam_edges(rows.into_iter().rev(), catalog));
    assert_eq!(edges.len(), 5);
    let links: Vec<_> = edges.iter().map(relation).collect();
    for expected in [
        (ACCOUNT, "SCOPES", ROLE),
        (POLICY, "PERMISSIONS_BOUNDARY_FOR", ROLE),
        (INSTANCE, "USES_INSTANCE_PROFILE", PROFILE),
        (PROFILE, "HAS_ROLE", ROLE),
        (FUNCTION, "ASSUMES_ROLE", ROLE),
    ] {
        assert!(links.contains(&expected));
    }
    let scope = edges
        .iter()
        .find(|e| e.relation == "SCOPES")
        .ok_or("missing scope")?;
    assert_eq!(scope.from.account, ORG_OWNER);
    assert_eq!(scope.to.account, OWNER);
    assert!(scope.provenance.starts_with("scope:"));
    Ok(())
}

#[test]
fn missing_ambiguous_or_conflicting_membership_is_not_a_link() -> TestResult {
    let catalog = catalog()?;
    let role = Record::encode(&map([("Arn", text(ROLE_ARN))]))?;
    let inner_role = row(ROLE, ROLE_ARN, &role);
    let org = Record::encode(&map([("Id", text(OWNER)), ("Arn", text(ORG_ARN))]))?;
    let first = row(ACCOUNT, ORG_ARN, &org);
    let second_arn = ORG_ARN.replace("abcdef", "fedcba");
    let other = Record::encode(&map([("Id", text(OWNER)), ("Arn", text(&second_arn))]))?;
    let conflicting = Record::encode(&map([("Id", text(ORG_OWNER)), ("Arn", text(ORG_ARN))]))?;
    assert!(
        iam_edges(
            [inner_role, first, row(ACCOUNT, &second_arn, &other)],
            catalog
        )
        .is_empty()
    );
    assert!(iam_edges([inner_role, row(ACCOUNT, ORG_ARN, &conflicting)], catalog).is_empty());
    assert!(iam_edges([inner_role, inner_role, first], catalog).is_empty());
    assert!(
        iam_edges(
            [
                inner_role,
                Stored {
                    record: &[255],
                    ..first
                }
            ],
            catalog
        )
        .is_empty()
    );
    assert!(iam_edges([inner_role], catalog).is_empty());
    Ok(())
}

#[test]
fn no_join_on_shared_names_wrong_scope_or_invalid_fields() -> TestResult {
    let catalog = catalog()?;
    let role = Record::encode(&map([
        ("Arn", text(ROLE_ARN)),
        ("RoleName", text("engine")),
    ]))?;
    let inner_role = row(ROLE, ROLE_ARN, &role);
    let function = Record::encode(&map([
        ("FunctionArn", text(FUNCTION_ARN)),
        ("Role", text(ROLE_ARN)),
    ]))?;
    let source = row(FUNCTION, FUNCTION_ARN, &function);
    for invalid in [
        Stored {
            account: ORG_OWNER,
            ..source
        },
        Stored {
            region: "us-east-2",
            ..source
        },
        Stored {
            id: "unrelated",
            ..source
        },
    ] {
        assert!(iam_edges([invalid, inner_role], catalog).is_empty());
    }
    assert!(
        iam_edges(
            [
                source,
                Stored {
                    region: REGION,
                    ..inner_role
                }
            ],
            catalog
        )
        .is_empty()
    );
    for target in ["engine", "arn:aws:iam::111111111111:role/other/engine"] {
        let other = Record::encode(&map([
            ("FunctionArn", text(FUNCTION_ARN)),
            ("Role", text(target)),
        ]))?;
        assert!(iam_edges([row(FUNCTION, FUNCTION_ARN, &other), inner_role], catalog).is_empty());
    }
    let duplicate = Record::encode(&Value::Map(
        [
            (Field::Name("FunctionArn".into()), text(FUNCTION_ARN)),
            (Field::Name("Role".into()), text(ROLE_ARN)),
            (
                Field::Field(catalog.field_id("Role")?.ok_or("missing Role")?),
                text("conflict"),
            ),
        ]
        .into_iter()
        .collect(),
    ))?;
    assert!(
        iam_edges(
            [row(FUNCTION, FUNCTION_ARN, &duplicate), inner_role],
            catalog
        )
        .is_empty()
    );
    Ok(())
}

#[test]
fn recreated_roles_or_profiles_and_ambiguous_role_lists_are_skipped() -> TestResult {
    let catalog = catalog()?;
    let role = Record::encode(&map([("Arn", text(ROLE_ARN)), ("RoleId", text("new"))]))?;
    let instance = Record::encode(&map([
        ("InstanceId", text("i-123")),
        (
            "IamInstanceProfile",
            map([("Arn", text(PROFILE_ARN)), ("Id", text("old"))]),
        ),
    ]))?;
    let embedded = map([("Arn", text(ROLE_ARN))]);
    for roles in [
        vec![map([("Arn", text(ROLE_ARN)), ("RoleId", text("old"))])],
        vec![embedded.clone(), embedded],
        vec![],
        vec![map([
            ("Arn", text(ROLE_ARN)),
            ("RoleId", Value::Bool(false)),
        ])],
    ] {
        let profile = Record::encode(&map([
            ("Arn", text(PROFILE_ARN)),
            ("InstanceProfileId", text("new")),
            ("Roles", Value::List(roles)),
        ]))?;
        assert!(
            iam_edges(
                [
                    row(INSTANCE, "i-123", &instance),
                    row(PROFILE, PROFILE_ARN, &profile),
                    row(ROLE, ROLE_ARN, &role),
                ],
                catalog
            )
            .is_empty()
        );
    }
    Ok(())
}

#[test]
fn subscription_principal_and_flow_log_use_distinct_evidence() -> TestResult {
    let catalog = catalog()?;
    let role = Record::encode(&map([("Arn", text(ROLE_ARN))]))?;
    let sub = Record::encode(&map([(
        "Attributes",
        map([
            ("SubscriptionArn", text(SUB_ARN)),
            ("Owner", text(OWNER)),
            ("SubscriptionPrincipal", text(ROLE_ARN)),
        ]),
    )]))?;
    let log = Record::encode(&map([
        ("FlowLogId", text("fl-1")),
        ("DeliverLogsPermissionArn", text(ROLE_ARN)),
    ]))?;
    let edges = iam_edges(
        [
            row(SUBSCRIPTION, SUB_ARN, &sub),
            row(ROLE, ROLE_ARN, &role),
            row(FLOW_LOG, "fl-1", &log),
        ],
        catalog,
    );
    assert_eq!(
        edges.iter().map(relation).collect::<Vec<_>>(),
        [
            (FLOW_LOG, "USES_ROLE", ROLE),
            (SUBSCRIPTION, "SUBSCRIPTION_PRINCIPAL", ROLE)
        ]
    );
    Ok(())
}

#[test]
fn assignment_requires_consistent_request_context_and_links_the_member_not_the_collector()
-> TestResult {
    let catalog = catalog()?;
    let instance = "arn:aws:sso:::instance/ssoins-1234567890123456";
    let permission = "arn:aws:sso:::permissionSet/ssoins-1234567890123456/ps-1234567890123456";
    let principal = "principal-id";
    let id = [instance, permission, OWNER, principal, "GROUP"]
        .map(|v| format!("{}:{v}", v.len()))
        .join("|");
    let inner_id = id.as_str();
    let assigned = Record::encode(&map([
        ("PermissionSetArn", text(permission)),
        ("AccountId", text(OWNER)),
        ("PrincipalId", text(principal)),
        ("PrincipalType", text("GROUP")),
    ]))?;
    let set = Record::encode(&map([("$", text(permission))]))?;
    let org = Record::encode(&map([("Id", text(OWNER)), ("Arn", text(ORG_ARN))]))?;
    let source = Stored {
        account: ORG_OWNER,
        region: REGION,
        ..row(ASSIGNMENT, inner_id, &assigned)
    };
    let target = Stored {
        account: ORG_OWNER,
        region: REGION,
        ..row(PERMISSION_SET, permission, &set)
    };
    let member = row(ACCOUNT, ORG_ARN, &org);
    let edges = iam_edges([source, target, member], catalog);
    assert_eq!(
        edges.iter().map(relation).collect::<Vec<_>>(),
        [
            (ASSIGNMENT, "ASSIGNS_PERMISSION_SET", PERMISSION_SET),
            (ASSIGNMENT, "ASSIGNED_TO_ACCOUNT", ACCOUNT)
        ]
    );
    let wrong_region = Stored {
        region: "us-east-2",
        ..target
    };
    assert!(iam_edges([source, wrong_region], catalog).is_empty());
    let wrong_collector = Stored {
        account: OWNER,
        ..source
    };
    assert!(iam_edges([wrong_collector, target, member], catalog).is_empty());
    let wrong_instance = inner_id.replacen("ssoins-1", "ssoins-2", 1);
    let wrong_member = inner_id.replace(OWNER, ORG_OWNER);
    for invalid in [
        wrong_member,
        wrong_instance,
        inner_id.replace("GROUP", "USER"),
        format!("{inner_id}|3:foo"),
    ] {
        assert!(
            iam_edges(
                [
                    Stored {
                        id: &invalid,
                        ..source
                    },
                    target,
                    member
                ],
                catalog
            )
            .is_empty()
        );
    }
    Ok(())
}

#[test]
fn alias_names_only_the_parent_and_a_published_version_has_its_own_observed_role() -> TestResult {
    let catalog = catalog()?;
    let function = Record::encode(&map([("FunctionArn", text(FUNCTION_ARN))]))?;
    let alias_arn = format!("{FUNCTION_ARN}:prod");
    let alias = Record::encode(&map([
        ("AliasArn", text(&alias_arn)),
        ("Name", text("prod")),
        ("FunctionVersion", text("7")),
    ]))?;
    let version = |version: &str| {
        Record::encode(&map([
            ("FunctionArn", text(&format!("{FUNCTION_ARN}:{version}"))),
            ("Version", text(version)),
            ("Role", text(ROLE_ARN)),
        ]))
    };
    let published_id = format!("{FUNCTION_ARN}:7");
    let latest_id = format!("{FUNCTION_ARN}:$LATEST");
    let published = version("7")?;
    let latest = version("$LATEST")?;
    let role = Record::encode(&map([("Arn", text(ROLE_ARN))]))?;
    let scoped = |r| Stored {
        region: REGION,
        ..r
    };
    let inner_alias = scoped(row(ALIAS, &alias_arn, &alias));
    let inner_function = row(FUNCTION, FUNCTION_ARN, &function);
    let edges = iam_edges(
        [
            inner_alias,
            inner_function,
            row(ROLE, ROLE_ARN, &role),
            scoped(row(VERSION, &published_id, &published)),
            scoped(row(VERSION, &latest_id, &latest)),
        ],
        catalog,
    );
    assert_eq!(
        edges.iter().map(relation).collect::<Vec<_>>(),
        [
            (ALIAS, "ALIAS_OF", FUNCTION),
            (VERSION, "ASSUMES_ROLE", ROLE)
        ]
    );
    assert!(
        iam_edges(
            [
                inner_alias,
                Stored {
                    region: "us-east-1",
                    ..inner_function
                }
            ],
            catalog
        )
        .is_empty()
    );
    assert!(
        iam_edges(
            [
                inner_alias,
                Stored {
                    account: ORG_OWNER,
                    ..inner_function
                }
            ],
            catalog
        )
        .is_empty()
    );
    assert!(iam_edges([inner_alias], catalog).is_empty());
    Ok(())
}

#[test]
fn account_trust_requires_an_explicit_projected_account_principal_and_observed_member() -> TestResult
{
    let catalog = catalog()?;
    let org_arn = ORG_ARN.replace(OWNER, ORG_OWNER);
    let org = Record::encode(&map([("Id", text(ORG_OWNER)), ("Arn", text(&org_arn))]))?;
    let member = row(ACCOUNT, &org_arn, &org);
    let principal = text("arn:aws:iam::222222222222:root");
    let statement = |effect, action, negative, values| {
        map([
            ("effect", text(effect)),
            ("actions", Value::List(vec![text(action)])),
            ("has_not_action", Value::Bool(false)),
            ("has_not_principal", Value::Bool(negative)),
            ("principals", map([("AWS", Value::List(values))])),
        ])
    };
    let role = |statements| {
        Record::encode(&map([
            ("Arn", text(ROLE_ARN)),
            (
                "AssumeRolePolicyDocument",
                map([
                    ("trust_policy_values_omitted", Value::Bool(true)),
                    ("trust_statements", Value::List(statements)),
                ]),
            ),
        ]))
    };
    let allowed = statement("Allow", "sts:AssumeRole", false, vec![principal.clone()]);
    let record = role(vec![allowed.clone(), allowed.clone()])?;
    let source = row(ROLE, ROLE_ARN, &record);
    let edges = iam_edges([source, member], catalog);
    assert_eq!(edges.len(), 1);
    let edge = edges.first().ok_or("missing trust")?;
    assert_eq!(relation(edge), (ROLE, "DECLARES_TRUST", ACCOUNT));
    assert_eq!(edge.to.id, org_arn);
    assert!(edge.provenance.ends_with("trust_statements.principals.AWS"));
    assert!(iam_edges([source], catalog).is_empty());
    for rejected in [
        vec![statement(
            "Deny",
            "sts:AssumeRole",
            false,
            vec![principal.clone()],
        )],
        vec![statement(
            "Allow",
            "sts:TagSession",
            false,
            vec![principal.clone()],
        )],
        vec![statement(
            "Allow",
            "sts:AssumeRole",
            true,
            vec![principal.clone()],
        )],
        vec![statement(
            "Allow",
            "sts:AssumeRole",
            false,
            vec![
                text("*"),
                text("arn:aws-cn:iam::222222222222:root"),
                text("arn:aws:iam::222222222222:role/runner"),
                text("arn:aws:iam::333333333333:root"),
            ],
        )],
        vec![statement(
            "Allow",
            "sts:AssumeRole",
            false,
            vec![principal; 257],
        )],
        vec![allowed; 129],
    ] {
        let resolved_record = role(rejected)?;
        assert!(iam_edges([row(ROLE, ROLE_ARN, &resolved_record), member], catalog).is_empty());
    }
    Ok(())
}

#[path = "scope_tests.rs"]
mod scope_tests;

#[path = "service_tests.rs"]
mod service_tests;
