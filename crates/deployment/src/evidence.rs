use super::{ClassifyError, Deployment, Stored, field, flag, text};
use inventory_core::{
    catalog::Catalog,
    record::{MapRef, ValueRef},
};
use std::collections::HashMap;

const VPC: &str = "AWS::EC2::VPC";
const SECURITY_GROUP: &str = "AWS::EC2::SecurityGroup";
const ROLE: &str = "AWS::IAM::Role";
const ALIAS: &str = "AWS::KMS::Alias";
const FUNCTION: &str = "AWS::Lambda::Function";
const FUNCTION_VERSION: &str = "AWS::Lambda::Version";
const VERSION: &str = "AWS::Lambda::Version";
const ALIAS_KIND: &str = "AWS::Lambda::Alias";
const FUNCTION_ALIAS: &str = "AWS::Lambda::Alias";

const AWS_ROLE_PATHS: &[&str] = &["/aws-service-role/", "/aws-reserved/"];

pub(crate) const QUICK_SETUP_ROLES: &[&str] = &[
    "AmazonSSMRoleForInstancesQuickSetup",
    "AmazonSSMRoleForAutomationAssumeQuickSetup",
];

pub(crate) fn aws_role(name: &str, path: &str) -> bool {
    AWS_ROLE_PATHS.iter().any(|prefix| path.starts_with(prefix))
        || QUICK_SETUP_ROLES.contains(&name)
}

pub(crate) const AWS_ALIAS_PREFIX: &str = "alias/aws/";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Evidence {
    scopes: HashMap<String, HashMap<String, Scope>>,

    empty: Scope,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvidenceSource {
    pub account: String,
    pub region: String,
    pub kind: String,
    pub id: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceFamily {
    Vpc,
    SecurityGroup,
    Role,
    KmsAlias,
    LambdaFunction,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EvidenceProvenance {
    pub sources: Vec<EvidenceSource>,
    pub family: Option<EvidenceFamily>,
    pub ambiguous: bool,
    pub missing: bool,
    pub default_vpc: bool,
    pub owner_created_vpc: bool,
    pub main_route_table: bool,
    pub incomplete_resource: bool,
    pub incomplete_vpc: bool,
    pub unresolved_field: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VpcEvidenceState {
    Missing,
    Default,
    OwnerCreated,
    Incomplete,
    Ambiguous,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LinkedFlag {
    pub(crate) value: bool,
    pub(crate) source: EvidenceSource,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct VpcSources {
    default: Option<EvidenceSource>,
    owner_created: Option<EvidenceSource>,
    incomplete: Option<EvidenceSource>,
    ambiguous: Option<EvidenceSource>,
}

impl VpcSources {
    fn observe(&mut self, default: Option<bool>, source: EvidenceSource) {
        let slot = match default {
            Some(true) if self.owner_created.is_some() => &mut self.ambiguous,
            Some(false) if self.default.is_some() => &mut self.ambiguous,
            Some(true) => &mut self.default,
            Some(false) => &mut self.owner_created,
            None => &mut self.incomplete,
        };
        slot.get_or_insert(source);
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Scope {
    vpc_sources: HashMap<String, VpcSources>,

    pub(crate) security_groups: HashMap<String, LinkedFlag>,

    roles: HashMap<String, LinkedFlag>,

    keys: HashMap<String, LinkedFlag>,

    pub(crate) functions: HashMap<String, EvidenceSource>,
}

impl Scope {
    pub(crate) fn vpc_state(&self, vpc: &str) -> VpcEvidenceState {
        self.vpc_sources
            .get(vpc)
            .map_or(VpcEvidenceState::Missing, vpc_state)
    }
}

fn evidence_source(stored: &Stored<'_>) -> EvidenceSource {
    EvidenceSource {
        account: stored.account.to_owned(),
        region: stored.region.to_owned(),
        kind: stored.kind.to_owned(),
        id: stored.id.to_owned(),
    }
}

fn source_order(left: &EvidenceSource, right: &EvidenceSource) -> std::cmp::Ordering {
    (&left.account, &left.region, &left.kind, &left.id).cmp(&(
        &right.account,
        &right.region,
        &right.kind,
        &right.id,
    ))
}

fn observe_linked(
    values: &mut HashMap<String, LinkedFlag>,
    key: &str,
    value: bool,
    source: EvidenceSource,
) {
    let candidate = LinkedFlag { value, source };
    match values.entry(key.to_owned()) {
        std::collections::hash_map::Entry::Vacant(entry) => {
            entry.insert(candidate);
        }
        std::collections::hash_map::Entry::Occupied(mut entry) => {
            let current = entry.get_mut();
            if (candidate.value && !current.value)
                || (candidate.value == current.value
                    && source_order(&candidate.source, &current.source).is_lt())
            {
                *current = candidate;
            }
        }
    }
}

fn evidence_family(kind: &str) -> Option<EvidenceFamily> {
    match kind {
        VPC | "AWS::EC2::RouteTable" | "AWS::EC2::InternetGateway" => Some(EvidenceFamily::Vpc),
        SECURITY_GROUP | "AWS::ApiOnly::Ec2SecurityGroupRule" => {
            Some(EvidenceFamily::SecurityGroup)
        }
        ROLE | "AWS::IAM::RolePolicy" => Some(EvidenceFamily::Role),
        ALIAS | "AWS::KMS::Key" => Some(EvidenceFamily::KmsAlias),
        FUNCTION | FUNCTION_VERSION | FUNCTION_ALIAS => Some(EvidenceFamily::LambdaFunction),
        _ => None,
    }
}

fn lambda_parent_key(function_arn: &str, account: &str, region: &str) -> Option<String> {
    let function = super::lambda_function_name(function_arn, account, region)?;
    Some(format!("{account}\u{0}{region}\u{0}{function}"))
}

fn linked_provenance(
    key: Result<Option<&str>, ClassifyError>,
    values: &HashMap<String, LinkedFlag>,
    result: &mut EvidenceProvenance,
) {
    match key {
        Ok(Some(present_key)) => match values.get(present_key) {
            Some(evidence) => result.sources.push(evidence.source.clone()),
            None => result.missing = true,
        },
        Ok(None) => result.missing = true,
        Err(_) => result.unresolved_field = true,
    }
}

const fn vpc_state(sources: &VpcSources) -> VpcEvidenceState {
    if sources.ambiguous.is_some() || (sources.default.is_some() && sources.owner_created.is_some())
    {
        VpcEvidenceState::Ambiguous
    } else if sources.incomplete.is_some() {
        VpcEvidenceState::Incomplete
    } else if sources.default.is_some() {
        VpcEvidenceState::Default
    } else if sources.owner_created.is_some() {
        VpcEvidenceState::OwnerCreated
    } else {
        VpcEvidenceState::Missing
    }
}
impl Evidence {
    pub fn lambda_parent(&self, stored: Stored<'_>) -> Option<Deployment> {
        if stored.kind != VERSION && stored.kind != ALIAS_KIND {
            return None;
        }
        if stored.kind == VERSION && stored.id.ends_with(":$LATEST") {
            return Some(Deployment::Excluded);
        }
        let function = super::lambda_function_of(stored.id, stored.account, stored.region)?;
        Some(if self.scope(&stored).functions.contains_key(function) {
            Deployment::Deployed
        } else {
            Deployment::Unclassified
        })
    }

    #[must_use]
    pub fn vpc_state(&self, stored: Stored<'_>, vpc: &str) -> VpcEvidenceState {
        self.scope(&stored).vpc_state(vpc)
    #[must_use]
    pub fn vpc_state(&self, stored: Stored<'_>, vpc: &str) -> VpcEvidenceState {
        self.scope(&stored).vpc_state(vpc)
    }

    pub fn provenance(&self, stored: Stored<'_>, catalog: Catalog<'_>) -> EvidenceProvenance {
        let mut result = EvidenceProvenance {
            family: evidence_family(stored.kind),
            ..EvidenceProvenance::default()
        };
        let Ok(root) = MapRef::from_bytes(stored.record) else {
            return result;
        };
        match stored.kind {
            VPC => self.vpc_provenance(root, &stored, &catalog, &mut result),
            "AWS::EC2::RouteTable" => {
                self.route_table_provenance(root, &stored, &catalog, &mut result)
            }
            "AWS::EC2::InternetGateway" => {
                self.gateway_provenance(root, &stored, &catalog, &mut result)
            }
            SECURITY_GROUP => self.group_provenance(root, &stored, &catalog, &mut result),
            "AWS::ApiOnly::Ec2SecurityGroupRule" => {
                linked_provenance(
                    text(root, &["GroupId"], &catalog),
                    &self.scope(&stored).security_groups,
                    &mut result,
                );
            }
            ROLE => self.role_provenance(root, &stored, &catalog, &mut result),
            ALIAS => self.alias_provenance(root, &stored, &catalog, &mut result),
            "AWS::IAM::RolePolicy" => match components(stored.id) {
                Some((role, _)) => {
                    linked_provenance(Ok(Some(role)), &self.scope(&stored).roles, &mut result)
                }
                None => result.missing = true,
            },
            "AWS::KMS::Key" => self.key_provenance(root, &stored, &catalog, &mut result),
            FUNCTION_VERSION => match text(root, &["FunctionName"], &catalog) {
                Ok(Some(name)) if !name.is_empty() => {
                    let key = format!("{}\u{0}{}\u{0}{name}", stored.account, stored.region);
                    match self.scope(&stored).functions.get(&key) {
                        Some(source) => result.sources.push(source.clone()),
                        None => result.missing = true,
                    }
                }
                Ok(_) => result.missing = true,
                Err(_) => result.unresolved_field = true,
            },
            FUNCTION_ALIAS => match super::lambda_alias_function_arn(root, &stored, &catalog) {
                Ok(Some(arn)) => match lambda_parent_key(arn, stored.account, stored.region) {
                    Some(key) => match self.scope(&stored).functions.get(&key) {
                        Some(source) => result.sources.push(source.clone()),
                        None => result.missing = true,
                    },
                    None => result.unresolved_field = true,
                },
                Ok(None) => result.missing = true,
                Err(_) => result.unresolved_field = true,
            },
            _ => {}
        }
        result.sources.sort_unstable_by(source_order);
        result
    }

    fn group_provenance(
        &self,
        root: MapRef<'_>,
        stored: &Stored<'_>,
        catalog: &Catalog<'_>,
        result: &mut EvidenceProvenance,
    ) {
        match text(root, &["GroupId"], catalog) {
            Ok(Some(group)) => {
                linked_provenance(Ok(Some(group)), &self.scope(stored).security_groups, result)
            }
            Ok(None) => result.missing = true,
            Err(_) => result.unresolved_field = true,
        }
    }

    fn role_provenance(
        &self,
        root: MapRef<'_>,
        stored: &Stored<'_>,
        catalog: &Catalog<'_>,
        result: &mut EvidenceProvenance,
    ) {
        match super::role_name(root, catalog) {
            Ok(role) => linked_provenance(Ok(Some(role)), &self.scope(stored).roles, result),
            Err(_) => result.unresolved_field = true,
        }
    }

    fn alias_provenance(
        &self,
        root: MapRef<'_>,
        stored: &Stored<'_>,
        catalog: &Catalog<'_>,
        result: &mut EvidenceProvenance,
    ) {
        match text(root, &["TargetKeyId"], catalog) {
            Ok(Some(key)) => linked_provenance(Ok(Some(key)), &self.scope(stored).keys, result),
            Ok(None) => result.missing = true,
            Err(_) => result.unresolved_field = true,
        }
    }

    fn vpc_provenance(
        &self,
        root: MapRef<'_>,
        stored: &Stored<'_>,
        catalog: &Catalog<'_>,
        result: &mut EvidenceProvenance,
    ) {
        match text(root, &["VpcId"], catalog) {
            Ok(Some(vpc)) => self.add_vpc_provenance(stored, vpc, result),
            Ok(None) => self.add_vpc_provenance(stored, stored.id, result),
            Err(_) => result.unresolved_field = true,
        }
        match flag(root, "IsDefault", catalog) {
            Ok(Some(_)) => {}
            Ok(None) => result.incomplete_vpc = true,
            Err(_) => result.unresolved_field = true,
        }
    }

    fn route_table_provenance(
        &self,
        root: MapRef<'_>,
        stored: &Stored<'_>,
        catalog: &Catalog<'_>,
        result: &mut EvidenceProvenance,
    ) {
        match text(root, &["VpcId"], catalog) {
            Ok(Some(vpc)) => self.add_vpc_provenance(stored, vpc, result),
            Ok(None) => result.missing = true,
            Err(_) => result.unresolved_field = true,
        }
        let associations = match field(root, "Associations", catalog) {
            Ok(Some(ValueRef::List(associations))) => associations,
            Ok(_) => {
                result.incomplete_resource = true;
                return;
            }
            Err(_) => {
                result.unresolved_field = true;
                return;
            }
        };
        let Ok(resolved_associations) = associations.try_iter() else {
            result.incomplete_resource = true;
            return;
        };
        for association in resolved_associations {
            let Ok(ValueRef::Map(map_association)) = association else {
                result.incomplete_resource = true;
                continue;
            };
            match flag(map_association, "Main", catalog) {
                Ok(Some(true)) => result.main_route_table = true,
                Ok(Some(false)) => {}
                Ok(None) => result.incomplete_resource = true,
                Err(_) => result.unresolved_field = true,
            }
        }
    }

    fn gateway_provenance(
        &self,
        root: MapRef<'_>,
        stored: &Stored<'_>,
        catalog: &Catalog<'_>,
        result: &mut EvidenceProvenance,
    ) {
        let attachments = match field(root, "Attachments", catalog) {
            Ok(Some(ValueRef::List(attachments))) => attachments,
            Ok(_) => {
                result.incomplete_resource = true;
                return;
            }
            Err(_) => {
                result.unresolved_field = true;
                return;
            }
        };
        let Ok(resolved_attachments) = attachments.try_iter() else {
            result.incomplete_resource = true;
            return;
        };
        for attachment in resolved_attachments {
            match attachment {
                Ok(ValueRef::Map(map_attachment)) => {
                    match text(map_attachment, &["VpcId"], catalog) {
                        Ok(Some(vpc)) => self.add_vpc_provenance(stored, vpc, result),
                        Ok(None) => result.missing = true,
                        Err(_) => result.unresolved_field = true,
                    }
                }
                Ok(_) | Err(_) => result.incomplete_resource = true,
            }
        }
    }

    fn key_provenance(
        &self,
        root: MapRef<'_>,
        stored: &Stored<'_>,
        catalog: &Catalog<'_>,
        result: &mut EvidenceProvenance,
    ) {
        match text(root, &["KeyManager"], catalog) {
            Ok(Some("AWS" | "CUSTOMER")) => {}
            Err(_) => result.unresolved_field = true,
            _ => linked_provenance(
                text(root, &["KeyId"], catalog),
                &self.scope(stored).keys,
                result,
            ),
        }
    }

    fn add_vpc_provenance(&self, stored: &Stored<'_>, vpc: &str, result: &mut EvidenceProvenance) {
        match self.scope(stored).vpc_state(vpc) {
            VpcEvidenceState::Missing => result.missing = true,
            VpcEvidenceState::Default => result.default_vpc = true,
            VpcEvidenceState::OwnerCreated => result.owner_created_vpc = true,
            VpcEvidenceState::Incomplete => result.incomplete_vpc = true,
            VpcEvidenceState::Ambiguous => result.ambiguous = true,
        }
        if let Some(sources) = self.scope(stored).vpc_sources.get(vpc) {
            result.sources.extend(
                sources
                    .default
                    .iter()
                    .chain(&sources.owner_created)
                    .chain(&sources.incomplete)
                    .chain(&sources.ambiguous)
                    .cloned(),
            );
        }
    }

    #[must_use]
    pub fn observes(kind: &str) -> bool {
        matches!(kind, VPC | SECURITY_GROUP | ROLE | ALIAS | FUNCTION)
    }

    pub fn observe(
        &mut self,
        stored: Stored<'_>,
        catalog: Catalog<'_>,
    ) -> Result<(), ClassifyError> {
        if !Self::observes(stored.kind) {
            return Ok(());
        }
        let root = MapRef::from_bytes(stored.record)?;
        match stored.kind {
            VPC => {
                let id = match text(root, &["VpcId"], &catalog)? {
                    Some(vpc_id) => vpc_id,
                    None => stored.id,
                };
                let default = flag(root, "IsDefault", &catalog)?;
                let scope = self.scope_mut(&stored);
                let sources = scope.vpc_sources.entry(id.to_owned()).or_default();
                sources.observe(default, evidence_source(&stored));
            }
            SECURITY_GROUP => {
                if let (Some(id), Some(name)) = (
                    text(root, &["GroupId"], &catalog)?,
                    text(root, &["GroupName"], &catalog)?,
                ) {
                    observe_linked(
                        &mut self.scope_mut(&stored).security_groups,
                        id,
                        name == "default",
                        evidence_source(&stored),
                    );
                }
            }
            ROLE => {
                if !super::identity::consistent(&stored, root, &catalog)? {
                    return Ok(());
                }
                let name = super::role_name(root, &catalog)?;
                let Some(path) = text(root, &["Path"], &catalog)?.filter(|path| !path.is_empty())
                else {
                    return Ok(());
                };
                let aws = aws_role(name, path);
                observe_linked(
                    &mut self.scope_mut(&stored).roles,
                    name,
                    aws,
                    evidence_source(&stored),
                );
            }
            ALIAS => {
                if let (Some(alias), Some(key)) = (
                    text(root, &["AliasName"], &catalog)?,
                    text(root, &["TargetKeyId"], &catalog)?,
                ) {
                    let aws = alias.starts_with(AWS_ALIAS_PREFIX);
                    observe_linked(
                        &mut self.scope_mut(&stored).keys,
                        key,
                        aws,
                        evidence_source(&stored),
                    );
                }
            }
            FUNCTION => {
                let name = text(root, &["FunctionName"], &catalog)?
                    .filter(|name| !name.is_empty())
                    .unwrap_or(stored.id);
                let key = format!("{}\u{0}{}\u{0}{name}", stored.account, stored.region);
                self.scope_mut(&stored)
                    .functions
                    .entry(key)
                    .or_insert_with(|| evidence_source(&stored));
            }
            _ => {}
        }
        Ok(())
    }

    pub(crate) fn scope(&self, stored: &Stored<'_>) -> &Scope {
        match self
            .scopes
            .get(stored.account)
            .and_then(|regions| regions.get(stored.region))
        {
            Some(scope) => scope,
            None => &self.empty,
        }
    }

    fn scope_mut(&mut self, stored: &Stored<'_>) -> &mut Scope {
        self.scopes
            .entry(stored.account.to_owned())
            .or_default()
            .entry(stored.region.to_owned())
            .or_default()
    }
}

#[must_use]
pub fn needs_evidence(kind: &str) -> bool {
    matches!(
        kind,
        "AWS::EC2::VPC"
            | "AWS::EC2::InternetGateway"
            | "AWS::EC2::RouteTable"
            | "AWS::ApiOnly::Ec2SecurityGroupRule"
            | "AWS::IAM::RolePolicy"
            | "AWS::KMS::Key"
            | FUNCTION_VERSION
            | FUNCTION_ALIAS
    )
}

pub(super) fn lambda_version(
    root: MapRef<'_>,
    stored: &Stored<'_>,
    catalog: &Catalog<'_>,
    scope: &Scope,
) -> Result<Deployment, ClassifyError> {
    let version = match text(root, &["Version"], catalog)? {
        Some("$LATEST") => return Ok(Deployment::Excluded),
        Some(version) if !version.is_empty() => version,
        _ => return Ok(Deployment::Unclassified),
    };
    let Some(name) = text(root, &["FunctionName"], catalog)?.filter(|name| !name.is_empty()) else {
        return Ok(Deployment::Unclassified);
    };
    if !super::lambda_version_arn(root, stored, catalog, name, version)? {
        return Ok(Deployment::Unclassified);
    }
    let key = format!("{}\u{0}{}\u{0}{name}", stored.account, stored.region);
    Ok(match scope.functions.contains_key(&key) {
        true => Deployment::Deployed,
        false => Deployment::Unclassified,
    })
}

pub(super) fn lambda_function_alias(
    root: MapRef<'_>,
    stored: &Stored<'_>,
    catalog: &Catalog<'_>,
    scope: &Scope,
) -> Result<Deployment, ClassifyError> {
    let Some(arn) = super::lambda_alias_function_arn(root, stored, catalog)? else {
        return Ok(Deployment::Unclassified);
    };
    let Some(key) = lambda_parent_key(arn, stored.account, stored.region) else {
        return Ok(Deployment::Unclassified);
    };
    Ok(match scope.functions.contains_key(&key) {
        true => Deployment::Deployed,
        false => Deployment::Unclassified,
    })
}

pub(super) fn role_policy(
    root: MapRef<'_>,
    id: &str,
    catalog: &Catalog<'_>,
    scope: &Scope,
) -> Result<Deployment, ClassifyError> {
    let policy_name = text(root, &["$"], catalog)?
        .filter(|name| !name.is_empty())
        .ok_or(ClassifyError::InvalidField { field: "$" })?;
    let Some((role, policy)) = components(id) else {
        return Ok(Deployment::Unclassified);
    };
    if policy != policy_name {
        return Ok(Deployment::Unclassified);
    }
    Ok(match scope.roles.get(role).map(|evidence| evidence.value) {
        Some(true) => Deployment::Excluded,
        Some(false) => Deployment::Deployed,
        None => Deployment::Unclassified,
    })
}

pub(super) fn kms_key(
    root: MapRef<'_>,
    catalog: &Catalog<'_>,
    scope: &Scope,
) -> Result<Deployment, ClassifyError> {
    match text(root, &["KeyManager"], catalog)? {
        Some("CUSTOMER") => return Ok(Deployment::Deployed),
        Some("AWS") => return Ok(Deployment::Excluded),
        Some(_) => return Ok(Deployment::Unclassified),
        None => {}
    }
    Ok(
        match text(root, &["KeyId"], catalog)?
            .and_then(|key| scope.keys.get(key))
            .map(|evidence| evidence.value)
        {
            Some(true) => Deployment::Excluded,
            Some(false) => Deployment::Deployed,
            None => Deployment::Unclassified,
        },
    )
}

fn components(id: &str) -> Option<(&str, &str)> {
    let (role, rest) = component(id)?;
    if role.is_empty() {
        return None;
    }
    let (policy, trailing) = component(rest.strip_prefix('|')?)?;
    if policy.is_empty() || !trailing.is_empty() {
        return None;
    }
    Some((role, policy))
}

fn component(input: &str) -> Option<(&str, &str)> {
    let (length, rest) = input.split_once(':')?;
    if !matches!(length.as_bytes().first(), Some(b'1'..=b'9')) {
        return None;
    }
    rest.split_at_checked(length.parse().ok()?)
}

#[cfg(test)]
mod invariant_tests;
