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

mod evidence;
mod network;
mod rules;

pub use evidence::{
    Evidence, EvidenceFamily, EvidenceProvenance, EvidenceSource, VpcEvidenceState, needs_evidence,
};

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
        Some(rule) => decide(
            MapRef::from_bytes(stored.record)?,
            rule,
            catalog,
            stored,
            evidence,
        ),
    }
}

fn decide(
    root: MapRef<'_>,
    rule: Rule,
    catalog: Catalog<'_>,
    stored: Stored<'_>,
    evidence: &Evidence,
) -> Result<Deployment, ClassifyError> {
    let account = stored.account;
    let scope = evidence.scope(stored);
    Ok(match rule {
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
            if let Some(owner_path) = owner_path {
                match text(root, owner_path, catalog)? {
                    Some(owner)
                        if AccountId::parse(owner).is_ok() && AccountId::parse(account).is_ok() =>
                    {
                        if owner != account {
                            return Ok(Deployment::Excluded);
                        }
                    }
                    _ => return Ok(Deployment::Unclassified),
                }
            }
            match text(root, path, catalog)? {
                Some(value)
                    if present
                        .iter()
                        .any(|state| state.eq_ignore_ascii_case(value)) =>
                {
                    Deployment::Deployed
                }
                Some(value)
                    if terminal
                        .iter()
                        .any(|state| state.eq_ignore_ascii_case(value)) =>
                {
                    Deployment::Excluded
                }
                _ => Deployment::Unclassified,
            }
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
        Rule::OrganizationAccount => organization_account(root, catalog, account)?,
        Rule::EngineGroup { engine, name } => engine_group(root, catalog, engine, name)?,
        Rule::Role => {
            let name = role_name(root, catalog)?;
            match text(root, &["Path"], catalog)?.filter(|path| !path.is_empty()) {
                Some(path) if evidence::aws_role(name, path) => Deployment::Excluded,
                Some(_) => Deployment::Deployed,
                None => Deployment::Unclassified,
            }
        }
        Rule::RolePolicy => evidence::role_policy(root, stored.id, catalog, scope)?,
        Rule::KmsKey => evidence::kms_key(root, catalog, scope)?,
    })
}

fn role_name<'a>(root: MapRef<'a>, catalog: Catalog<'_>) -> Result<&'a str, ClassifyError> {
    text(root, &["RoleName"], catalog)?
        .filter(|name| !name.is_empty())
        .ok_or(ClassifyError::InvalidField { field: "RoleName" })
}

fn organization_account(
    root: MapRef<'_>,
    catalog: Catalog<'_>,
    account: &str,
) -> Result<Deployment, ClassifyError> {
    if text(root, &["Id"], catalog)? == Some(account) {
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
    catalog: Catalog<'_>,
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
    catalog: Catalog<'_>,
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
    catalog: Catalog<'_>,
    region: &str,
) -> Result<Deployment, ClassifyError> {
    let Some(ValueRef::List(configurations)) = field(root, "DhcpConfigurations", catalog)? else {
        return Ok(Deployment::Unclassified);
    };
    let mut domain_seen = false;
    let mut default_domain = true;
    let mut amazon_dns = false;
    let mut other = false;
    for configuration in configurations.iter()? {
        let ValueRef::Map(configuration) = configuration? else {
            return Ok(Deployment::Unclassified);
        };
        let Some(key) = text(configuration, &["Key"], catalog)? else {
            return Ok(Deployment::Unclassified);
        };
        if key != "domain-name" && key != "domain-name-servers" {
            other = true;
        }
        let Some(ValueRef::List(values)) = field(configuration, "Values", catalog)? else {
            return Ok(Deployment::Unclassified);
        };
        for entry in values.iter()? {
            let ValueRef::Map(entry) = entry? else {
                return Ok(Deployment::Unclassified);
            };
            let Some(value) = text(entry, &["Value"], catalog)? else {
                return Ok(Deployment::Unclassified);
            };
            match key {
                "domain-name" => {
                    domain_seen = true;
                    default_domain &= value == "ec2.internal"
                        || value
                            .strip_suffix(".compute.internal")
                            .is_some_and(|region_prefix| region_prefix == region);
                }
                "domain-name-servers" if value == "AmazonProvidedDNS" => amazon_dns = true,
                _ => other = true,
            }
        }
    }
    Ok(if domain_seen && default_domain && amazon_dns && !other {
        Deployment::Excluded
    } else {
        Deployment::Deployed
    })
}

fn flag(root: MapRef<'_>, name: &str, catalog: Catalog<'_>) -> Result<Option<bool>, ClassifyError> {
    Ok(match field(root, name, catalog)? {
        Some(ValueRef::Bool(value)) => Some(value),
        _ => None,
    })
}

fn text<'a>(
    mut root: MapRef<'a>,
    path: &[&str],
    catalog: Catalog<'_>,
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
    catalog: Catalog<'_>,
) -> Result<Option<ValueRef<'a>>, ClassifyError> {
    root.iter()?
        .find_map(|entry| {
            let (key, value) = match entry {
                Ok(pair) => pair,
                Err(error) => return Some(Err(error.into())),
            };
            let key = match key {
                KeyRef::Name(key) => key,
                KeyRef::Field(id) => match catalog.field_name(id) {
                    Ok(key) => key,
                    Err(error) => return Some(Err(error.into())),
                },
            };
            (key == name).then_some(Ok(value))
        })
        .transpose()
}

#[cfg(test)]
mod tests;
