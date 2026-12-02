use super::catalog::compile;
use catalog_tool::overlay;
use std::error::Error;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

pub(super) fn organizations_account_catalog() -> TestResult<Vec<u8>> {
    compile(
        "organizations",
        "organizations",
        "2016-11-28",
        &["DescribeAccount"],
        |_, plan| {
            plan.class = Some(overlay::OverlayClass::Enumerate);
            plan.defer_reason = None;
            plan.items = Some(overlay::ItemSelector::parse("Account")?);
            plan.identity = Some(overlay::Identity::Key(vec![overlay::MemberPath::new(
                "Id",
            )?]));
            plan.scope = Some(overlay::Scope::Account);
            plan.paginator = Some(overlay::Paginator::None);
            plan.bind.insert(
                overlay::MemberPath::new("AccountId")?,
                overlay::Binding::Account,
            );
            Ok(())
        },
    )
}

pub(super) fn resource_groups_tag_catalog() -> TestResult<Vec<u8>> {
    compile(
        "resource-groups",
        "resource-groups",
        "2017-11-27",
        &["ListGroups", "GetTags"],
        |operation, plan| match operation {
            "ListGroups" => {
                plan.class = Some(overlay::OverlayClass::Enumerate);
                plan.defer_reason = None;
                plan.items = Some(overlay::ItemSelector::parse("GroupIdentifiers")?);
                plan.identity = Some(overlay::Identity::Key(vec![overlay::MemberPath::new(
                    "GroupArn",
                )?]));
                plan.scope = Some(overlay::Scope::Region);
                Ok(())
            }
            "GetTags" => {
                *plan = overlay::TagEndpoint {
                    parents: vec![overlay::TagEndpointParent {
                        operation: overlay::OperationName::new("ListGroups")?,
                        request: overlay::TagEndpointRequest::Member {
                            input: overlay::MemberPath::new("Arn")?,
                            parent: overlay::MemberPath::new("GroupArn")?,
                        },
                    }],
                    selector: overlay::TagEndpointSelector::Map {
                        path: overlay::MemberPath::new("Tags")?,
                    },
                }
                .operation(overlay::Scope::Region, overlay::Paginator::None)?;
                Ok(())
            }
            _ => Err("unexpected resource-groups test operation".into()),
        },
    )
}

pub(super) fn cognito_outcomes_catalog() -> TestResult<Vec<u8>> {
    let operations = [
        "ListIdentityProviders",
        "ListResourceServers",
        "ListUserPoolClients",
        "ListUserPools",
    ];
    compile(
        "cognito-identity-provider",
        "cognito-identity-provider",
        "2016-04-18",
        &operations,
        |operation, plan| {
            let (items, identity) = match operation {
                "ListIdentityProviders" => ("Providers", "ProviderName"),
                "ListResourceServers" => ("ResourceServers", "Identifier"),
                "ListUserPoolClients" => ("UserPoolClients", "ClientId"),
                "ListUserPools" => ("UserPools", "Id"),
                _ => return Err("unexpected Cognito test operation".into()),
            };
            plan.class = Some(overlay::OverlayClass::Enumerate);
            plan.defer_reason = None;
            plan.items = Some(overlay::ItemSelector::parse(items)?);
            plan.identity = Some(overlay::Identity::Key(vec![overlay::MemberPath::new(
                identity,
            )?]));
            plan.scope = Some(overlay::Scope::Region);
            plan.bind.clear();
            plan.fixed.clear();
            if operation != "ListUserPools" {
                plan.fixed.insert(
                    overlay::MemberPath::new("UserPoolId")?,
                    overlay::FixedValue::String("us-east-1_EXAMPLE".to_owned()),
                );
            }
            Ok(())
        },
    )
}

pub(super) fn apigateway_catalog() -> TestResult<Vec<u8>> {
    let operations = ["GetApi", "GetApis"];
    compile(
        "apigatewayv2",
        "apigatewayv2",
        "2018-11-29",
        &operations,
        |operation, plan| match operation {
            "GetApis" => {
                plan.class = Some(overlay::OverlayClass::Enumerate);
                plan.defer_reason = None;
                plan.items = Some(overlay::ItemSelector::parse("Items")?);
                plan.identity = Some(overlay::Identity::Key(vec![overlay::MemberPath::new(
                    "ApiId",
                )?]));
                plan.scope = Some(overlay::Scope::Region);
                plan.fixed.insert(
                    overlay::MemberPath::new("MaxResults")?,
                    overlay::FixedValue::String("20".to_owned()),
                );
                Ok(())
            }
            "GetApi" => configure_api_expansion(plan),
            _ => Err("unexpected API Gateway test operation".into()),
        },
    )
}

fn configure_api_expansion(plan: &mut overlay::OperationOverlay) -> TestResult<()> {
    plan.class = Some(overlay::OverlayClass::Expand);
    plan.defer_reason = None;
    plan.items = Some(overlay::ItemSelector::parse("$")?);
    plan.identity = Some(overlay::Identity::Key(vec![overlay::MemberPath::new(
        "ApiId",
    )?]));
    plan.scope = Some(overlay::Scope::Region);
    plan.bind.insert(
        overlay::MemberPath::new("ApiId")?,
        overlay::Binding::From {
            operation: overlay::OperationName::new("GetApis")?,
            path: overlay::MemberPath::new("ApiId")?,
        },
    );
    Ok(())
}
