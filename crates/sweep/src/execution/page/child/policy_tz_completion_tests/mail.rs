use super::*;
use inventory_core::catalog::runtime::CallablePlan;

#[tokio::test]
async fn given_two_organizations_when_all_safe_mail_metadata_fans_out_then_native_requests_and_durable_composite_owners_remain_correlated()
-> TestResult {
    let catalog = RuntimeCatalog::from_bytes(catalog::bytes()?)?;
    let scenario = Scenario::new(&catalog, "tz-mail-completion").await?;
    scenario
        .seed(&catalog, "workmail", &["ListOrganizations"])
        .await?;
    let organizations = [
        "m-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "m-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
    ];
    let (inner_scenario, seen) = scenario
        .drain(&catalog, "workmail", |plan, request, wire, resumed| {
            mail_page(plan, request, wire, resumed, &organizations)
        })
        .await?;
    assert_eq!(seen.len(), 16);
    for (kind, prefix) in [
        ("WorkMailGroup", "group"),
        ("WorkMailUser", "user"),
        ("WorkMailResource", "resource"),
        ("WorkMailImpersonationRole", "role"),
        ("WorkMailMailDomain", "domain"),
        ("WorkMailAvailabilityConfiguration", "availability"),
        ("WorkMailPersonalAccessToken", "token-id"),
    ] {
        assert_local_kind(&inner_scenario, kind, prefix, &organizations).await?;
    }
    for (kind, id) in [
        ("WorkMailAccessControlRule", "safe-rule"),
        ("WorkMailMobileDeviceAccessRule", "device-rule"),
    ] {
        assert_rule_kind(&inner_scenario, kind, id, &organizations).await?;
    }
    assert_overrides(&inner_scenario, &organizations).await?;
    for (kind, prefixes, local_prefix) in [
        ("WorkMailAlias", &["user", "group", "resource"][..], "alias"),
        ("WorkMailEntityGroup", &["user", "group"][..], "group"),
        (
            "WorkMailMailboxPermission",
            &["user", "resource"][..],
            "grantee",
        ),
        ("WorkMailGroupMember", &["group"][..], "member"),
        ("WorkMailResourceDelegate", &["resource"][..], "delegate"),
    ] {
        assert_entity_kind(
            &inner_scenario,
            kind,
            prefixes,
            local_prefix,
            &organizations,
        )
        .await?;
    }
    Ok(())
}

async fn assert_local_kind(
    scenario: &Scenario<'_, '_>,
    kind: &str,
    prefix: &str,
    organizations: &[&str; 2],
) -> TestResult {
    let expected = organizations
        .iter()
        .copied()
        .flat_map(|org| ["1", "2"].map(move |p| correlated(&[org, &mail_local(prefix, p)])))
        .collect();
    scenario
        .assert_ids(&format!("AWS::ApiOnly::{kind}"), expected)
        .await?;
    let parents = organizations
        .iter()
        .copied()
        .flat_map(|org| {
            ["1", "2"].map(move |p| {
                (
                    correlated(&[org, &mail_local(prefix, p)]),
                    "AWS::ApiOnly::WorkMailOrganization".to_owned(),
                    org.to_owned(),
                )
            })
        })
        .collect();
    scenario
        .assert_edges(&format!("AWS::ApiOnly::{kind}"), "IN_ORGANIZATION", parents)
        .await?;
    Ok(())
}

async fn assert_rule_kind(
    scenario: &Scenario<'_, '_>,
    kind: &str,
    id: &str,
    organizations: &[&str; 2],
) -> TestResult {
    let expected = organizations
        .iter()
        .map(|org| correlated(&[org, id]))
        .collect();
    scenario
        .assert_ids(&format!("AWS::ApiOnly::{kind}"), expected)
        .await?;
    let parents = organizations
        .iter()
        .map(|org| {
            (
                correlated(&[org, id]),
                "AWS::ApiOnly::WorkMailOrganization".to_owned(),
                (*org).to_owned(),
            )
        })
        .collect();
    scenario
        .assert_edges(&format!("AWS::ApiOnly::{kind}"), "IN_ORGANIZATION", parents)
        .await?;
    Ok(())
}

async fn assert_overrides(scenario: &Scenario<'_, '_>, organizations: &[&str; 2]) -> TestResult {
    let overrides = organizations
        .iter()
        .flat_map(|org| {
            ["device-1", "device-2"].map(|device| correlated(&[org, "shared-user", device]))
        })
        .collect();
    scenario
        .assert_ids(
            "AWS::ApiOnly::WorkMailMobileDeviceAccessOverride",
            overrides,
        )
        .await?;
    let parents = organizations
        .iter()
        .flat_map(|org| {
            ["device-1", "device-2"].map(move |device| {
                (
                    correlated(&[org, "shared-user", device]),
                    "AWS::ApiOnly::WorkMailOrganization".to_owned(),
                    (*org).to_owned(),
                )
            })
        })
        .collect();
    scenario
        .assert_edges(
            "AWS::ApiOnly::WorkMailMobileDeviceAccessOverride",
            "IN_ORGANIZATION",
            parents,
        )
        .await?;
    Ok(())
}

async fn assert_entity_kind(
    scenario: &Scenario<'_, '_>,
    kind: &str,
    prefixes: &[&str],
    local_prefix: &str,
    organizations: &[&str; 2],
) -> TestResult {
    let (expected, org_edges, owner_edges, group_edges) =
        collect_entity_page(organizations, kind, prefixes, local_prefix);
    let source_kind = format!("AWS::ApiOnly::{kind}");
    scenario.assert_ids(&source_kind, expected).await?;
    scenario
        .assert_edges(&source_kind, "IN_ORGANIZATION", org_edges)
        .await?;
    let relation = match kind {
        "WorkMailGroupMember" => "IN_GROUP",
        "WorkMailResourceDelegate" => "FOR_RESOURCE",
        _ => "FOR_ENTITY",
    };
    scenario
        .assert_edges(&source_kind, relation, owner_edges)
        .await?;
    if kind == "WorkMailEntityGroup" {
        scenario
            .assert_edges(&source_kind, "IN_GROUP", group_edges)
            .await?;
    }
    Ok(())
}

fn mail_local(prefix: &str, page: &str) -> String {
    if matches!(prefix, "domain" | "availability") {
        format!("{prefix}-{page}.example.test")
    } else {
        format!("{prefix}-{page}")
    }
}

type Edge = (String, String, String);

#[derive(Default)]
struct ExpectedPages {
    expected: Vec<String>,
    org_edges: Vec<Edge>,
    owner_edges: Vec<Edge>,
    group_edges: Vec<Edge>,
}

impl ExpectedPages {
    fn push(
        &mut self,
        org: &str,
        kind: &str,
        prefix: &str,
        entity_page: &str,
        local_prefix: &str,
        p: &str,
    ) {
        let entity = format!("{prefix}-{entity_page}");
        let local = if local_prefix == "alias" {
            format!("alias-{p}@example.test")
        } else {
            format!("{local_prefix}-{p}")
        };
        let from = correlated(&[org, &entity, &local]);
        self.expected.push(from.clone());
        self.org_edges.push((
            from.clone(),
            "AWS::ApiOnly::WorkMailOrganization".to_owned(),
            org.to_owned(),
        ));
        self.owner_edges.push((
            from.clone(),
            format!("AWS::ApiOnly::{}", owner_kind(prefix)),
            correlated(&[org, &entity]),
        ));
        if kind == "WorkMailEntityGroup" {
            self.group_edges.push((
                from,
                "AWS::ApiOnly::WorkMailGroup".to_owned(),
                correlated(&[org, &local]),
            ));
        }
    }

    fn collect_prefix(&mut self, org: &str, kind: &str, prefix: &str, local_prefix: &str) {
        for entity_page in ["1", "2"] {
            for p in ["1", "2"] {
                self.push(org, kind, prefix, entity_page, local_prefix, p);
            }
        }
    }
}

fn collect_entity_page(
    organizations: &[&str; 2],
    kind: &str,
    prefixes: &[&str],
    local_prefix: &str,
) -> (Vec<String>, Vec<Edge>, Vec<Edge>, Vec<Edge>) {
    let mut pages = ExpectedPages::default();
    for org in organizations {
        for prefix in prefixes {
            pages.collect_prefix(org, kind, prefix, local_prefix);
        }
    }
    (
        pages.expected,
        pages.org_edges,
        pages.owner_edges,
        pages.group_edges,
    )
}

fn owner_kind(prefix: &str) -> &'static str {
    match prefix {
        "user" => "WorkMailUser",
        "group" => "WorkMailGroup",
        _ => "WorkMailResource",
    }
}

fn mail_page(
    plan: &CallablePlan<'_>,
    request: &Record,
    wire: &http::Request<bytes::Bytes>,
    resumed: bool,
    organizations: &[&str; 2],
) -> TestResult<Json> {
    let operation = plan.operation_name();
    let native: Json = serde_json::from_slice(wire.body())?;
    assert_eq!(wire.method(), http::Method::POST);
    assert!(
        wire.headers()
            .get("x-amz-target")
            .ok_or("WorkMail target absent")?
            .to_str()?
            .ends_with(operation)
    );
    if operation == "ListOrganizations" {
        return Ok(
            json!({"OrganizationSummaries": organizations.iter().map(|id| json!({"OrganizationId":id,"Alias":"owned","State":"Active"})).collect::<Vec<_>>() }),
        );
    }
    let organization = text(request, "OrganizationId")?;
    assert!(organizations.contains(&organization));
    assert_eq!(
        native.get("OrganizationId").and_then(Json::as_str),
        Some(organization)
    );
    let page_number = if resumed { "2" } else { "1" };
    if !plan.pagination().tokens.is_empty() {
        assert_token(wire, "NextToken", resumed)?;
    }
    let next = !resumed && !plan.pagination().tokens.is_empty();
    let result = entity_page(operation, request, &native, page_number, next)?;
    Ok(result)
}

fn entity_page(
    operation: &str,
    request: &Record,
    native: &Json,
    page_number: &str,
    next: bool,
) -> TestResult<Json> {
    match operation {
        "ListGroups" | "ListUsers" | "ListResources" => {
            let (items, prefix) = entity_kind(operation);
            Ok(page(
                items,
                json!({"Id":format!("{prefix}-{page_number}"),"Name":"safe-metadata","Email":"metadata@example.test","State":"ENABLED"}),
                next,
                "NextToken",
            ))
        }
        "ListImpersonationRoles" => Ok(page(
            "Roles",
            json!({"ImpersonationRoleId":format!("role-{page_number}"),"Name":"role","Type":"FULL_ACCESS"}),
            next,
            "NextToken",
        )),
        "ListMailDomains" => Ok(page(
            "MailDomains",
            json!({"DomainName":format!("domain-{page_number}.example.test"),"DefaultDomain":true}),
            next,
            "NextToken",
        )),
        "ListAvailabilityConfigurations" => Ok(page(
            "AvailabilityConfigurations",
            json!({"DomainName":format!("availability-{page_number}.example.test"),"ProviderType":"EWS","EwsProvider":{"EwsEndpoint":"https://calendar.example.test","EwsUsername":"service-user"}}),
            next,
            "NextToken",
        )),
        "ListMobileDeviceAccessOverrides" => Ok(page(
            "Overrides",
            json!({"UserId":"shared-user","DeviceId":format!("device-{page_number}"),"Effect":"ALLOW"}),
            next,
            "NextToken",
        )),
        "ListPersonalAccessTokens" => Ok(page(
            "PersonalAccessTokenSummaries",
            json!({"PersonalAccessTokenId":format!("token-id-{page_number}"),"Name":"summary-only","Scopes":["ews:full_access"]}),
            next,
            "NextToken",
        )),
        "ListAccessControlRules" => Ok(page(
            "Rules",
            json!({"Name":"safe-rule","Effect":"ALLOW","IpRanges":["192.0.2.0/24"]}),
            false,
            "NextToken",
        )),
        "ListMobileDeviceAccessRules" => Ok(page(
            "Rules",
            json!({"MobileDeviceAccessRuleId":"device-rule","Name":"safe-rule","Effect":"ALLOW"}),
            false,
            "NextToken",
        )),
        "ListGroupMembers" => group_members(request, native, page_number, next),
        "ListResourceDelegates" => resource_delegates(request, native, page_number, next),
        "ListAliases" | "ListGroupsForEntity" | "ListMailboxPermissions" => {
            entity_children(operation, request, native, page_number, next)
        }
        _ => Err(format!("unexpected WorkMail operation {operation}").into()),
    }
}

fn entity_kind(operation: &str) -> (&'static str, &'static str) {
    match operation {
        "ListGroups" => ("Groups", "group"),
        "ListUsers" => ("Users", "user"),
        _ => ("Resources", "resource"),
    }
}

fn group_members(
    request: &Record,
    native: &Json,
    page_number: &str,
    next: bool,
) -> TestResult<Json> {
    let group = text(request, "GroupId")?;
    assert!(matches!(group, "group-1" | "group-2"));
    assert_eq!(native.get("GroupId").and_then(Json::as_str), Some(group));
    Ok(page(
        "Members",
        json!({"Id":format!("member-{page_number}"),"Name":"member","Type":"USER","State":"ENABLED"}),
        next,
        "NextToken",
    ))
}

fn resource_delegates(
    request: &Record,
    native: &Json,
    page_number: &str,
    next: bool,
) -> TestResult<Json> {
    let resource = text(request, "ResourceId")?;
    assert!(matches!(resource, "resource-1" | "resource-2"));
    assert_eq!(
        native.get("ResourceId").and_then(Json::as_str),
        Some(resource)
    );
    Ok(page(
        "Delegates",
        json!({"Id":format!("delegate-{page_number}"),"Name":"delegate","Type":"USER"}),
        next,
        "NextToken",
    ))
}

fn entity_children(
    operation: &str,
    request: &Record,
    native: &Json,
    page_number: &str,
    next: bool,
) -> TestResult<Json> {
    let entity = text(request, "EntityId")?;
    assert_eq!(native.get("EntityId").and_then(Json::as_str), Some(entity));
    let allowed = match operation {
        "ListAliases" => ["user-", "group-", "resource-"].as_slice(),
        "ListGroupsForEntity" => ["user-", "group-"].as_slice(),
        _ => ["user-", "resource-"].as_slice(),
    };
    assert!(
        allowed.iter().any(|prefix| entity.starts_with(prefix)),
        "{operation} received unsupported entity {entity}"
    );
    let result = match operation {
        "ListAliases" => page(
            "Aliases",
            json!(format!("alias-{page_number}@example.test")),
            next,
            "NextToken",
        ),
        "ListGroupsForEntity" => page(
            "Groups",
            json!({"GroupId":format!("group-{page_number}"),"Name":"parent"}),
            next,
            "NextToken",
        ),
        _ => page(
            "Permissions",
            json!({"GranteeId":format!("grantee-{page_number}"),"GranteeType":"USER","PermissionValues":["FULL_ACCESS"]}),
            next,
            "NextToken",
        ),
    };
    Ok(result)
}
