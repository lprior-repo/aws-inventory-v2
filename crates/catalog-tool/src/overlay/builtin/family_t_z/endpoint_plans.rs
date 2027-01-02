use super::{bind, inventory, name, path, token};
use crate::overlay::{
    Binding, ExecutionBranch, FixedValue, Identity, NameError, OperationOverlay, OverlayClass,
    Paginator, RequestRouting, Scope, ServiceOverlay,
};
use std::collections::BTreeMap;

pub(super) fn apply(mut services: Vec<ServiceOverlay>) -> Result<Vec<ServiceOverlay>, NameError> {
    for service in &mut services {
        match service.service.as_str() {
            "timestream-write" => timestream_write(service)?,
            "timestream-query" => timestream_query(service)?,
            "wafv2" => waf(service)?,
            _ => {}
        }
    }
    Ok(services)
}

pub(super) fn timestream_route() -> Result<RequestRouting, NameError> {
    Ok(RequestRouting::Discovered {
        operation: "DescribeEndpoints".to_owned(),
        endpoints_path: path("Endpoints")?,
        address_path: path("Address")?,
        cache_minutes_path: path("CachePeriodInMinutes")?,
        trusted_dns_suffix: ".timestream.{region}.amazonaws.com".to_owned(),
    })
}

fn bootstrap(service: &mut ServiceOverlay) -> Result<(), NameError> {
    service.operations.insert(
        name("DescribeEndpoints")?,
        OperationOverlay {
            class: Some(OverlayClass::Enumerate),
            scope: Some(Scope::Region),
            endpoint_discovery: true,
            ..OperationOverlay::default()
        },
    );
    Ok(())
}

fn discovered(
    service: &mut ServiceOverlay,
    operation: &str,
    mut plan: OperationOverlay,
) -> Result<(), NameError> {
    plan.routing = timestream_route()?;
    service.operations.insert(name(operation)?, plan);
    Ok(())
}

fn timestream_write(service: &mut ServiceOverlay) -> Result<(), NameError> {
    bootstrap(service)?;
    for (operation, items, arn) in [
        ("ListDatabases", "Databases", "Arn"),
        ("ListTables", "Tables", "Arn"),
        ("ListBatchLoadTasks", "BatchLoadTasks", "TaskId"),
    ] {
        let identity = if operation == "ListBatchLoadTasks" {
            Identity::Key(vec![path(arn)?])
        } else {
            Identity::Arn(path(arn)?)
        };
        let mut plan = inventory(
            items,
            identity,
            token("NextToken", "NextToken")?,
            Scope::Region,
        )?;
        if operation == "ListTables" {
            bind(&mut plan, "DatabaseName", "ListDatabases", "DatabaseName")?;
        }
        discovered(service, operation, plan)?;
    }
    for (operation, items, parent, bindings, identity) in [
        (
            "DescribeDatabase",
            "Database",
            "ListDatabases",
            &[("DatabaseName", "DatabaseName")][..],
            Identity::Arn(path("Arn")?),
        ),
        (
            "DescribeTable",
            "Table",
            "ListTables",
            &[("DatabaseName", "DatabaseName"), ("TableName", "TableName")][..],
            Identity::Arn(path("Arn")?),
        ),
        (
            "DescribeBatchLoadTask",
            "BatchLoadTaskDescription",
            "ListBatchLoadTasks",
            &[("TaskId", "TaskId")][..],
            Identity::Key(vec![path("TaskId")?]),
        ),
    ] {
        let mut plan = inventory(items, identity, Paginator::None, Scope::Region)?;
        for (input, field) in bindings {
            bind(&mut plan, input, parent, field)?;
        }
        discovered(service, operation, plan)?;
    }
    Ok(())
}

fn timestream_query(service: &mut ServiceOverlay) -> Result<(), NameError> {
    bootstrap(service)?;
    discovered(
        service,
        "ListScheduledQueries",
        inventory(
            "ScheduledQueries",
            Identity::Arn(path("Arn")?),
            token("NextToken", "NextToken")?,
            Scope::Region,
        )?,
    )
}

pub(super) fn branches(bind_scope: bool) -> Result<Vec<ExecutionBranch>, NameError> {
    [
        ("REGIONAL", Scope::Region, None),
        ("CLOUDFRONT", Scope::Account, Some("us-east-1")),
    ]
    .into_iter()
    .map(|(value, scope, region)| {
        Ok(ExecutionBranch {
            discriminator: value.to_owned(),
            fixed: if bind_scope {
                BTreeMap::from([(path("Scope")?, FixedValue::String(value.to_owned()))])
            } else {
                BTreeMap::new()
            },
            scope,
            request_region: region.map(str::to_owned),
            bind: BTreeMap::new(),
            emission: None,
            row_policy: None,
        })
    })
    .collect()
}

fn waf(service: &mut ServiceOverlay) -> Result<(), NameError> {
    for (list, items, get, selected) in [
        ("ListWebACLs", "WebACLs", "GetWebACL", "WebACL"),
        ("ListIPSets", "IPSets", "GetIPSet", "IPSet"),
        (
            "ListRegexPatternSets",
            "RegexPatternSets",
            "GetRegexPatternSet",
            "RegexPatternSet",
        ),
        ("ListRuleGroups", "RuleGroups", "GetRuleGroup", "RuleGroup"),
        (
            "ListManagedRuleSets",
            "ManagedRuleSets",
            "GetManagedRuleSet",
            "ManagedRuleSet",
        ),
    ] {
        waf_operation_pair(
            service,
            WafOperationPair {
                list: (list, items),
                detail: (get, selected),
                arn: "ARN",
                fields: &[("Name", "Name"), ("Id", "Id")],
                bind_detail_scope: true,
            },
        )?;
    }
    waf_operation_pair(
        service,
        WafOperationPair {
            list: ("ListLoggingConfigurations", "LoggingConfigurations"),
            detail: ("GetLoggingConfiguration", "LoggingConfiguration"),
            arn: "ResourceArn",
            fields: &[("ResourceArn", "ResourceArn")],
            bind_detail_scope: false,
        },
    )
}

struct WafOperationPair<'a> {
    list: (&'a str, &'a str),
    detail: (&'a str, &'a str),
    arn: &'a str,
    fields: &'a [(&'a str, &'a str)],
    bind_detail_scope: bool,
}

fn waf_operation_pair(
    service: &mut ServiceOverlay,
    pair: WafOperationPair<'_>,
) -> Result<(), NameError> {
    let (list, list_items) = pair.list;
    let (get, detail_item) = pair.detail;
    let mut enumerator = inventory(
        list_items,
        Identity::Arn(path(pair.arn)?),
        token("NextMarker", "NextMarker")?,
        Scope::Region,
    )?;
    enumerator.branches = branches(true)?;
    service.operations.insert(name(list)?, enumerator);

    let mut detail = inventory(
        detail_item,
        Identity::Arn(path(pair.arn)?),
        Paginator::None,
        Scope::Region,
    )?;
    detail.class = Some(OverlayClass::Expand);
    detail.branches = detail_branches(list, pair.fields, pair.bind_detail_scope)?;
    service.operations.insert(name(get)?, detail);
    Ok(())
}

fn detail_branches(
    parent: &str,
    fields: &[(&str, &str)],
    bind_scope: bool,
) -> Result<Vec<ExecutionBranch>, NameError> {
    let mut variants = branches(bind_scope)?;
    for branch in &mut variants {
        for (input, selected) in fields {
            branch.bind.insert(
                path(input)?,
                Binding::FromBranch {
                    operation: name(parent)?,
                    branch: branch.discriminator.clone(),
                    path: path(selected)?,
                },
            );
        }
    }
    Ok(variants)
}
