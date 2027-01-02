#![cfg_attr(
    test,
    allow(
        warnings,
        clippy::all,
        clippy::panic_in_result_fn,
        clippy::indexing_slicing,
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::arithmetic_side_effects,
        clippy::as_conversions,
        clippy::string_slice,
        clippy::panic,
        clippy::todo,
        clippy::unimplemented,
        clippy::dbg_macro,
        reason = "tests are checked for behavior separately from production lint policy"
    )
)]
#![forbid(unsafe_code)]
#![deny(unused_must_use)]

pub mod ecs;
mod evidence;
mod identity;
pub use identity::{IamIdentity, iam_identity, organization_partition, regional_partition};
mod network;
mod rules;

pub use evidence::{
    Evidence, EvidenceFamily, EvidenceProvenance, EvidenceSource, VpcEvidenceState, needs_evidence,
};
mod exclusion;
pub use exclusion::exclusion_reason;

use inventory_core::{
    catalog::{Catalog, CatalogError},
    inventory::AccountId,
    record::{KeyRef, MapRef, RecordError, ValueRef},
};
use rules::{Engine, Rule, rule};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Deployment {
    Deployed,
    Excluded,
    Unclassified,
}

#[derive(Debug, thiserror::Error)]
pub enum ClassifyError {
    #[error(transparent)]
    Record(#[from] RecordError),
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    #[error("record field {field} is missing, empty, or not text")]
    InvalidField { field: &'static str },
}

#[derive(Clone, Copy, Debug)]
pub struct Stored<'a> {
    pub account: &'a str,

    pub region: &'a str,

    pub kind: &'a str,

    pub id: &'a str,

    pub record: &'a [u8],
}

#[must_use]
pub fn classify_kind(kind: &str) -> Option<Deployment> {
    match rule(kind) {
        None => Some(Deployment::Unclassified),
        Some(Rule::Always(Deployment::Excluded)) => Some(Deployment::Excluded),
        Some(_) => None,
    }
}

pub fn classify(
    stored: Stored<'_>,
    catalog: Catalog<'_>,
    evidence: &Evidence,
) -> Result<Deployment, ClassifyError> {
    match rule(stored.kind) {
        None => Ok(Deployment::Unclassified),
        Some(Rule::Always(Deployment::Excluded)) => Ok(Deployment::Excluded),
        Some(rule) => {
            let root = MapRef::from_bytes(stored.record)?;
            if matches!(
                stored.kind,
                "AWS::IAM::Role"
                    | "AWS::IAM::User"
                    | "AWS::IAM::ManagedPolicy"
                    | "AWS::IAM::InstanceProfile"
            ) && !identity::consistent(&stored, root, &catalog)?
            {
                return Ok(Deployment::Unclassified);
            }
            decide(root, &rule, &catalog, &stored, evidence)
        }
    }
}

fn decide(
    root: MapRef<'_>,
    rule: &Rule,
    catalog: &Catalog<'_>,
    stored: &Stored<'_>,
    evidence: &Evidence,
) -> Result<Deployment, ClassifyError> {
    let account = stored.account;
    let scope = evidence.scope(stored);
    Ok(match *rule {
        Rule::Always(deployment) => deployment,
        Rule::Vpc => network::vpc(root, catalog, stored, scope)?,
        Rule::NetworkInterface => network_interface(root, catalog, account)?,
        Rule::Flag {
            field,
            when_true,
            when_false,
        } => match flag(root, field, catalog)? {
            Some(true) => when_true,
            Some(false) => when_false,
            None => Deployment::Unclassified,
        },
        Rule::InternetGateway => network::internet_gateway(root, catalog, scope)?,
        Rule::RouteTable => network::route_table(root, catalog, scope)?,
        Rule::SecurityGroupPermission => {
            network::security_group_rule(root, catalog, account, scope)?
        }
        Rule::Text {
            path,
            test,
            matched,
            unmatched,
        } => match text(root, path, catalog)? {
            Some(value) if test.matches(value, account) => matched,
            Some(_) => unmatched,
            None => Deployment::Unclassified,
        },
        Rule::Lifecycle {
            path,
            present,
            terminal,
            owner_path,
        } => {
            if let Some(owner_fields) = owner_path
                && let Some(decision) = lifecycle_owner(text(root, owner_fields, catalog)?, account)
            {
                return Ok(decision);
            }
            lifecycle_state(text(root, path, catalog)?, present, terminal)
        }
        Rule::DhcpOptions => dhcp_options(root, catalog, stored.region)?,
        Rule::Present {
            field: name,
            present,
            absent,
        } => match field(root, name, catalog)? {
            None | Some(ValueRef::Null) => absent,
            Some(_) => present,
        },
        Rule::OrganizationAccount => organization_account(root, catalog, stored)?,
        Rule::LambdaAlias => evidence::lambda_function_alias(root, stored, catalog, scope)?,
        Rule::LambdaVersion => evidence::lambda_version(root, stored, catalog, scope)?,
        Rule::LambdaChild => match evidence.lambda_parent(*stored) {
            Some(deployment) => deployment,
            None => Deployment::Unclassified,
        },
        Rule::EngineGroup { engine, name } => engine_group(root, catalog, engine, name)?,
        Rule::Role => role(root, catalog)?,
        Rule::RolePolicy => evidence::role_policy(root, stored.id, catalog, scope)?,
        Rule::KmsKey => evidence::kms_key(root, catalog, scope)?,
    })
}

fn lifecycle_owner(candidate: Option<&str>, account: &str) -> Option<Deployment> {
    let Some(owner) = candidate else {
        return Some(Deployment::Unclassified);
    };
    if AccountId::parse(owner).is_err() || AccountId::parse(account).is_err() {
        return Some(Deployment::Unclassified);
    }
    (owner != account).then_some(Deployment::Excluded)
}

fn lifecycle_state(state: Option<&str>, present: &[&str], terminal: &[&str]) -> Deployment {
    match state {
        Some(value)
            if present
                .iter()
                .any(|candidate| candidate.eq_ignore_ascii_case(value)) =>
        {
            Deployment::Deployed
        }
        Some(value)
            if terminal
                .iter()
                .any(|candidate| candidate.eq_ignore_ascii_case(value)) =>
        {
            Deployment::Excluded
        }
        _ => Deployment::Unclassified,
    }
}

pub(crate) fn lambda_alias_function_arn<'a>(
    root: MapRef<'a>,
    stored: &Stored<'_>,
    catalog: &Catalog<'_>,
) -> Result<Option<&'a str>, ClassifyError> {
    match (
        text(root, &["AliasArn"], catalog)?,
        text(root, &["Name"], catalog)?,
    ) {
        (Some(arn), Some(name)) => match lambda_alias_parent(arn, name, stored.account, stored.region)
        {
            Some(parent) if arn == stored.id => Ok(Some(parent)),
            _ => Ok(None),
        },
        _ => Ok(None),
    }
}

pub(crate) fn lambda_function_name<'a>(
    arn: &'a str,
    account: &str,
    region: &str,
) -> Option<&'a str> {
    lambda_function_parts(arn, account, region)
        .and_then(|(function, qualifier)| qualifier.is_none().then_some(function))
}

fn lambda_function_parts<'a>(
    arn: &'a str,
    account: &str,
    region: &str,
) -> Option<(&'a str, Option<&'a str>)> {
    let mut parts = arn.split(':');
    if parts.next()? != "arn"
        || parts.next()? != regional_partition(region)?
        || parts.next()? != "lambda"
        || parts.next()? != region
        || parts.next()? != account
        || !AccountId::is_valid(account)
        || parts.next()? != "function"
    {
        return None;
    }
    let function = parts.next()?;
    let valid = !function.is_empty()
        && function.len() <= 64
        && function
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'));
    let qualifier = parts.next();
    (parts.next().is_none() && valid).then_some((function, qualifier))
}

fn lambda_version_arn<'a>(
    root: MapRef<'a>,
    stored: &Stored<'_>,
    catalog: Catalog<'_>,
    name: &str,
    version: &str,
) -> Result<bool, ClassifyError> {
    let Some(arn) = text(root, &["FunctionArn"], catalog)? else {
        return Ok(true);
    };
    let Some((function, qualifier)) = lambda_function_parts(arn, stored.account, stored.region)
    else {
        return Ok(false);
    };
    Ok(function == name && qualifier == Some(version) && stored.id == arn)
}

fn lambda_alias(
    root: MapRef<'_>,
    catalog: &Catalog<'_>,
    stored: &Stored<'_>,
    evidence: &Evidence,
) -> Result<Deployment, ClassifyError> {
    let (Some(arn), Some(name)) = (
        text(root, &["AliasArn"], catalog)?,
        text(root, &["Name"], catalog)?,
    ) else {
        return Ok(Deployment::Unclassified);
    };
    if arn != stored.id || lambda_alias_parent(arn, name, stored.account, stored.region).is_none() {
        return Ok(Deployment::Unclassified);
    }
    Ok(evidence
        .lambda_parent(*stored)
        .unwrap_or(Deployment::Unclassified))
}

fn role(root: MapRef<'_>, catalog: &Catalog<'_>) -> Result<Deployment, ClassifyError> {
    let name = role_name(root, catalog)?;
    Ok(
        match text(root, &["Path"], catalog)?.filter(|path| !path.is_empty()) {
            Some(path) if evidence::aws_role(name, path) => Deployment::Excluded,

fn role(root: MapRef<'_>, catalog: &Catalog<'_>) -> Result<Deployment, ClassifyError> {
    let name = role_name(root, catalog)?;
    Ok(
        match text(root, &["Path"], catalog)?.filter(|path| !path.is_empty()) {
            Some(path) if evidence::aws_role(name, path) => Deployment::Excluded,
            Some(_) => Deployment::Deployed,
            None => Deployment::Unclassified,
        },
    )
}

#[must_use]
pub fn record_exclusion_reason(
    stored: &Stored<'_>,
    catalog: Catalog<'_>,
) -> Result<Option<&'static str>, ClassifyError> {
    if stored.kind != "AWS::IAM::Role" {
        return Ok(exclusion_reason(stored.kind));
    }
    let root = MapRef::from_bytes(stored.record)?;
    let name = text(root, &["RoleName"], catalog)?.unwrap_or(stored.id);
    let path = text(root, &["Path"], catalog)?;
    Ok(role_exclusion_reason(name, path).or_else(|| exclusion_reason(stored.kind)))
}

#[must_use]
pub fn role_exclusion_reason(name: &str, path: Option<&str>) -> Option<&'static str> {
    let path = path?;
    if path.starts_with("/aws-service-role/") {
        Some("aws-service-role path: a role created and managed by an AWS service")
    } else if path.starts_with("/aws-reserved/") {
        Some("aws-reserved path: a role reserved and managed by AWS (for example IAM Identity Center)")
    } else if evidence::QUICK_SETUP_ROLES.contains(&name) {
        Some("QuickSetup role: created and managed by AWS QuickSetup")
    } else {
        None
    }
}

#[must_use]
pub fn lambda_alias_parent<'a>(
    arn: &'a str,
    name: &str,
    account: &str,
    region: &str,
) -> Option<&'a str> {
    let (function_arn, alias) = arn.rsplit_once(':')?;
    let function = lambda_function_name(function_arn, account, region)?;
    let valid_name = |value: &str| {
        !value.is_empty()
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    };
    (name == alias
        && name.len() <= 128
        && valid_name(function)
        && valid_name(name)
        && !name.bytes().all(|byte| byte.is_ascii_digit()))
    .then_some(function_arn)
}

pub fn lambda_function_arn<'a>(arn: &'a str, account: &str, region: &str) -> Option<&'a str> {
    let mut parts = arn.split(':');
    let valid_name = |value: &str| {
        !value.is_empty()
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    };
    if parts.next()? != "arn"
        || parts.next()? != regional_partition(region)?
        || parts.next()? != "lambda"
        || parts.next()? != region
        || parts.next()? != account
        || !AccountId::is_valid(account)
        || parts.next()? != "function"
    {
        return None;
    }
    let function = parts.next()?;
    (parts.next().is_none() && function.len() <= 64 && valid_name(function)).then_some(arn)
}

#[must_use]
pub fn lambda_function_of<'a>(id: &'a str, account: &str, region: &str) -> Option<&'a str> {
    let (function_arn, qualifier) = id.rsplit_once(':')?;
    if qualifier.is_empty() {
        return None;
    }
    lambda_function_arn(function_arn, account, region)
}

fn role_name<'a>(root: MapRef<'a>, catalog: &Catalog<'_>) -> Result<&'a str, ClassifyError> {
    text(root, &["RoleName"], catalog)?
        .filter(|name| !name.is_empty())
        .ok_or(ClassifyError::InvalidField { field: "RoleName" })
}


fn role_name<'a>(root: MapRef<'a>, catalog: &Catalog<'_>) -> Result<&'a str, ClassifyError> {
    text(root, &["RoleName"], catalog)?
        .filter(|name| !name.is_empty())
        .ok_or(ClassifyError::InvalidField { field: "RoleName" })
}

fn organization_account(
    root: MapRef<'_>,
    catalog: &Catalog<'_>,
    stored: &Stored<'_>,
) -> Result<Deployment, ClassifyError> {
    let Some(member) = text(root, &["Id"], catalog)?.filter(|id| AccountId::is_valid(id)) else {
        return Ok(Deployment::Unclassified);
    };
    if !AccountId::is_valid(stored.account) {
        return Ok(Deployment::Unclassified);
    }
    match field(root, "Arn", catalog)? {
        Some(ValueRef::Text(arn))
            if arn == stored.id && organization_partition(arn, member).is_some() => {}
        None if !stored.id.starts_with("arn:")
            || organization_partition(stored.id, member).is_some() => {}
        _ => return Ok(Deployment::Unclassified),
    }
    if member == stored.account {
        return Ok(Deployment::Excluded);
    }
    let state = match text(root, &["State"], catalog)? {
        Some(state) => Some(state),
        None => text(root, &["Status"], catalog)?,
    };
    Ok(match state {
        Some("ACTIVE" | "PENDING_ACTIVATION") => Deployment::Deployed,
        Some("SUSPENDED" | "PENDING_CLOSURE" | "CLOSED") => Deployment::Excluded,
        _ => Deployment::Unclassified,
    })
}

fn engine_group(
    root: MapRef<'_>,
    catalog: &Catalog<'_>,
    engine: Engine,
    name: &str,
) -> Result<Deployment, ClassifyError> {
    let Some(family) = text(root, &["DBParameterGroupFamily"], catalog)? else {
        return Ok(Deployment::Unclassified);
    };
    if !engine.owns(family) {
        return Ok(Deployment::Excluded);
    }
    Ok(match text(root, &[name], catalog)? {
        Some(group) if group.starts_with("default.") => Deployment::Excluded,
        Some(_) => Deployment::Deployed,
        None => Deployment::Unclassified,
    })
}

fn network_interface(
    root: MapRef<'_>,
    catalog: &Catalog<'_>,
    account: &str,
) -> Result<Deployment, ClassifyError> {
    Ok(match flag(root, "RequesterManaged", catalog)? {
        Some(false) => Deployment::Deployed,
        Some(true)
            if text(root, &["InterfaceType"], catalog)? == Some("vpc_endpoint")
                && AccountId::parse(account).is_ok()
                && text(root, &["OwnerId"], catalog)? == Some(account) =>
        {
            Deployment::Deployed
        }
        _ => Deployment::Unclassified,
    })
}

fn dhcp_options(
    root: MapRef<'_>,
    catalog: &Catalog<'_>,
    region: &str,
) -> Result<Deployment, ClassifyError> {
    let Some(ValueRef::List(configurations)) = field(root, "DhcpConfigurations", catalog)? else {
        return Ok(Deployment::Unclassified);
    };
    let mut domain_seen = false;
    let mut default_domain = true;
    let mut amazon_dns = false;
    let mut other = false;
    for configuration in configurations.try_iter()? {
        let ValueRef::Map(map_configuration) = configuration? else {
            return Ok(Deployment::Unclassified);
        };
        let Some(key) = text(map_configuration, &["Key"], catalog)? else {
            return Ok(Deployment::Unclassified);
        };
        if key != "domain-name" && key != "domain-name-servers" {
            other = true;
        }
        let Some(ValueRef::List(values)) = field(map_configuration, "Values", catalog)? else {
            return Ok(Deployment::Unclassified);
        };
        for entry in values.try_iter()? {
            let ValueRef::Map(map_entry) = entry? else {
                return Ok(Deployment::Unclassified);
            };
            let Some(value) = text(map_entry, &["Value"], catalog)? else {
                return Ok(Deployment::Unclassified);
            };
            if key == "domain-name" {
                domain_seen = true;
                default_domain &= value == "ec2.internal"
                    || value
                        .strip_suffix(".compute.internal")
                        .is_some_and(|region_prefix| region_prefix == region);
            } else if key == "domain-name-servers" && value == "AmazonProvidedDNS" {
                amazon_dns = true;
            } else {
                other = true;
            }
        }
    }
    Ok(if domain_seen && default_domain && amazon_dns && !other {
        Deployment::Excluded
    } else {
        Deployment::Deployed
    })
}

fn flag(
    root: MapRef<'_>,
    name: &str,
    catalog: &Catalog<'_>,
) -> Result<Option<bool>, ClassifyError> {
    Ok(match field(root, name, catalog)? {
        Some(ValueRef::Bool(value)) => Some(value),
        _ => None,
    })
}

fn text<'a>(
    mut root: MapRef<'a>,
    path: &[&str],
    catalog: &Catalog<'_>,
) -> Result<Option<&'a str>, ClassifyError> {
    let Some((name, parents)) = path.split_last() else {
        return Ok(None);
    };
    for parent in parents {
        let Some(ValueRef::Map(child)) = field(root, parent, catalog)? else {
            return Ok(None);
        };
        root = child;
    }
    Ok(match field(root, name, catalog)? {
        Some(ValueRef::Text(text)) => Some(text),
        _ => None,
    })
}

fn field<'a>(
    root: MapRef<'a>,
    name: &str,
    catalog: &Catalog<'_>,
) -> Result<Option<ValueRef<'a>>, ClassifyError> {
    root.try_iter()?
        .find_map(|entry| {
            let (key, value) = match entry {
                Ok(pair) => pair,
                Err(error) => return Some(Err(error.into())),
            };
            let inner_key = match key {
                KeyRef::Name(name_key) => name_key,
                KeyRef::Field(id) => match catalog.field_name(id) {
                    Ok(resolved_key) => resolved_key,
                    Err(error) => return Some(Err(error.into())),
                },
            };
            (inner_key == name).then_some(Ok(value))
        })
        .transpose()
}

#[cfg(test)]
mod tests;
