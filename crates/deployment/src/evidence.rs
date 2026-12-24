//! What other records of a snapshot say about a record: a VPC's internet
//! gateway and route tables, a security group's rules, a role's inline
//! policies and a KMS key are AWS-created or owner-created according to the
//! VPC, security group, role or alias records they belong to. Evidence only
//! applies within the account and Region it was observed in.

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

/// Role paths IAM reserves for roles AWS creates: service-linked roles and
/// the roles IAM Identity Center provisions for permission sets.
const AWS_ROLE_PATHS: &[&str] = &["/aws-service-role/", "/aws-reserved/"];

/// Roles (and same-named instance profiles) Systems Manager Quick Setup
/// creates on the owner's behalf.
pub(crate) const QUICK_SETUP_ROLES: &[&str] = &[
    "AmazonSSMRoleForInstancesQuickSetup",
    "AmazonSSMRoleForAutomationAssumeQuickSetup",
];

/// Whether AWS created the role named `name` at `path`.
pub(crate) fn aws_role(name: &str, path: &str) -> bool {
    AWS_ROLE_PATHS.iter().any(|prefix| path.starts_with(prefix))
        || QUICK_SETUP_ROLES.contains(&name)
}
/// Alias prefix KMS reserves for the keys AWS services create on first use.
pub(crate) const AWS_ALIAS_PREFIX: &str = "alias/aws/";

/// The VPCs, security groups, roles and key aliases of one snapshot,
/// collected by a pass over its records before classifying the records that
/// depend on them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Evidence {
    /// Account to Region to what that account holds there.
    scopes: HashMap<String, HashMap<String, Scope>>,
    /// The scope of an account and Region the snapshot holds no evidence for.
    empty: Scope,
}

/// A source record supporting an evidence-dependent classification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvidenceSource {
    pub account: String,
    pub region: String,
    pub kind: String,
    pub id: String,
}

/// Family of external evidence supporting an evidence-dependent record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceFamily {
    Vpc,
    SecurityGroup,
    Role,
    KmsAlias,
}

/// Evidence linked to one classified record.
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

/// Whether one VPC is known to be default, owner-created, missing or ambiguous.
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

/// The evidence of one account and Region.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct VpcSources {
    default: Option<EvidenceSource>,
    owner_created: Option<EvidenceSource>,
    incomplete: Option<EvidenceSource>,
    ambiguous: Option<EvidenceSource>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Scope {
    /// VPC id to one source for each independently supported status.
    vpc_sources: HashMap<String, VpcSources>,
    /// Security group id to its AWS-default status and source record.
    pub(crate) security_groups: HashMap<String, LinkedFlag>,
    /// Role name to its AWS-created status and source record.
    roles: HashMap<String, LinkedFlag>,
    /// Key id to its AWS-alias status and source record.
    keys: HashMap<String, LinkedFlag>,
}

impl Scope {
    pub(crate) fn vpc_state(&self, vpc: &str) -> VpcEvidenceState {
        self.vpc_sources
            .get(vpc)
            .map(vpc_state)
            .unwrap_or(VpcEvidenceState::Missing)
    }
}

fn evidence_source(stored: Stored<'_>) -> EvidenceSource {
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
        _ => None,
    }
}

fn linked_provenance(
    key: Result<Option<&str>, ClassifyError>,
    values: &HashMap<String, LinkedFlag>,
    result: &mut EvidenceProvenance,
) {
    match key {
        Ok(Some(key)) => match values.get(key) {
            Some(evidence) => result.sources.push(evidence.source.clone()),
            None => result.missing = true,
        },
        Ok(None) => result.missing = true,
        Err(_) => result.unresolved_field = true,
    }
}

fn vpc_state(sources: &VpcSources) -> VpcEvidenceState {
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
    /// The state of evidence that a VPC record establishes.
    #[must_use]
    pub fn vpc_state(&self, stored: Stored<'_>, vpc: &str) -> VpcEvidenceState {
        self.scope(stored).vpc_state(vpc)
    }

    /// Source records referenced by an evidence-dependent row.
    pub fn provenance(&self, stored: Stored<'_>, catalog: Catalog<'_>) -> EvidenceProvenance {
        let mut result = EvidenceProvenance {
            family: evidence_family(stored.kind),
            ..EvidenceProvenance::default()
        };
        let Ok(root) = MapRef::from_bytes(stored.record) else {
            return result;
        };
        match stored.kind {
            VPC => self.vpc_provenance(root, stored, catalog, &mut result),
            "AWS::EC2::RouteTable" => {
                self.route_table_provenance(root, stored, catalog, &mut result)
            }
            "AWS::EC2::InternetGateway" => {
                self.gateway_provenance(root, stored, catalog, &mut result)
            }
            SECURITY_GROUP => self.group_provenance(root, stored, catalog, &mut result),
            "AWS::ApiOnly::Ec2SecurityGroupRule" => {
                linked_provenance(
                    text(root, &["GroupId"], catalog),
                    &self.scope(stored).security_groups,
                    &mut result,
                );
            }
            ROLE => self.role_provenance(root, stored, catalog, &mut result),
            ALIAS => self.alias_provenance(root, stored, catalog, &mut result),
            "AWS::IAM::RolePolicy" => match components(stored.id) {
                Some((role, _)) => {
                    linked_provenance(Ok(Some(role)), &self.scope(stored).roles, &mut result)
                }
                None => result.missing = true,
            },
            "AWS::KMS::Key" => self.key_provenance(root, stored, catalog, &mut result),
            _ => {}
        }
        result.sources.sort_unstable_by(source_order);
        result
    }

    fn group_provenance(
        &self,
        root: MapRef<'_>,
        stored: Stored<'_>,
        catalog: Catalog<'_>,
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
        stored: Stored<'_>,
        catalog: Catalog<'_>,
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
        stored: Stored<'_>,
        catalog: Catalog<'_>,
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
        stored: Stored<'_>,
        catalog: Catalog<'_>,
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
        stored: Stored<'_>,
        catalog: Catalog<'_>,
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
        let Ok(associations) = associations.iter() else {
            result.incomplete_resource = true;
            return;
        };
        for association in associations {
            match association {
                Ok(ValueRef::Map(association)) => match flag(association, "Main", catalog) {
                    Ok(Some(true)) => result.main_route_table = true,
                    Ok(Some(false)) => {}
                    Ok(None) => result.incomplete_resource = true,
                    Err(_) => result.unresolved_field = true,
                },
                Ok(_) | Err(_) => result.incomplete_resource = true,
            }
        }
    }

    fn gateway_provenance(
        &self,
        root: MapRef<'_>,
        stored: Stored<'_>,
        catalog: Catalog<'_>,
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
        let Ok(attachments) = attachments.iter() else {
            result.incomplete_resource = true;
            return;
        };
        for attachment in attachments {
            match attachment {
                Ok(ValueRef::Map(attachment)) => match text(attachment, &["VpcId"], catalog) {
                    Ok(Some(vpc)) => self.add_vpc_provenance(stored, vpc, result),
                    Ok(None) => result.missing = true,
                    Err(_) => result.unresolved_field = true,
                },
                Ok(_) | Err(_) => result.incomplete_resource = true,
            }
        }
    }

    fn key_provenance(
        &self,
        root: MapRef<'_>,
        stored: Stored<'_>,
        catalog: Catalog<'_>,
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

    fn add_vpc_provenance(&self, stored: Stored<'_>, vpc: &str, result: &mut EvidenceProvenance) {
        match self.vpc_state(stored, vpc) {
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

    /// Whether [`Self::observe`] reads records of `kind`; callers can skip
    /// decoding every other record during the collection pass.
    #[must_use]
    pub fn observes(kind: &str) -> bool {
        matches!(kind, VPC | SECURITY_GROUP | ROLE | ALIAS)
    }

    /// Records the VPC, security group, role or key alias in
    /// `stored`, if it is one, under the account and Region it was observed in.
    ///
    /// # Errors
    /// Returns [`ClassifyError`] when the record is malformed or names a field
    /// id the catalog does not define.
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
                let id = text(root, &["VpcId"], catalog)?.unwrap_or(stored.id);
                {
                    let default = flag(root, "IsDefault", catalog)?;
                    let scope = self.scope_mut(stored);
                    let sources = scope.vpc_sources.entry(id.to_owned()).or_default();
                    let source = EvidenceSource {
                        account: stored.account.to_owned(),
                        region: stored.region.to_owned(),
                        kind: stored.kind.to_owned(),
                        id: stored.id.to_owned(),
                    };
                    match default {
                        Some(true) if sources.owner_created.is_some() => {
                            sources.ambiguous.get_or_insert(source);
                        }
                        Some(false) if sources.default.is_some() => {
                            sources.ambiguous.get_or_insert(source);
                        }
                        Some(true) => {
                            sources.default.get_or_insert(source);
                        }
                        Some(false) => {
                            sources.owner_created.get_or_insert(source);
                        }
                        None => {
                            sources.incomplete.get_or_insert(source);
                        }
                    }
                }
            }
            SECURITY_GROUP => {
                if let (Some(id), Some(name)) = (
                    text(root, &["GroupId"], catalog)?,
                    text(root, &["GroupName"], catalog)?,
                ) {
                    observe_linked(
                        &mut self.scope_mut(stored).security_groups,
                        id,
                        name == "default",
                        evidence_source(stored),
                    );
                }
            }
            ROLE => {
                let name = super::role_name(root, catalog)?;
                let Some(path) = text(root, &["Path"], catalog)?.filter(|path| !path.is_empty())
                else {
                    return Ok(());
                };
                let aws = aws_role(name, path);
                observe_linked(
                    &mut self.scope_mut(stored).roles,
                    name,
                    aws,
                    evidence_source(stored),
                );
            }
            _ => {
                if let (Some(alias), Some(key)) = (
                    text(root, &["AliasName"], catalog)?,
                    text(root, &["TargetKeyId"], catalog)?,
                ) {
                    let aws = alias.starts_with(AWS_ALIAS_PREFIX);
                    observe_linked(
                        &mut self.scope_mut(stored).keys,
                        key,
                        aws,
                        evidence_source(stored),
                    );
                }
            }
        }
        Ok(())
    }

    /// The evidence of the account and Region `stored` was observed in.
    pub(crate) fn scope(&self, stored: Stored<'_>) -> &Scope {
        self.scopes
            .get(stored.account)
            .and_then(|regions| regions.get(stored.region))
            .unwrap_or(&self.empty)
    }

    fn scope_mut(&mut self, stored: Stored<'_>) -> &mut Scope {
        self.scopes
            .entry(stored.account.to_owned())
            .or_default()
            .entry(stored.region.to_owned())
            .or_default()
    }
}

/// Whether classifying a record of `kind` reads [`Evidence`]; such a record
/// must be classified after every record of the snapshot was observed.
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
    )
}

pub(super) fn role_policy(
    root: MapRef<'_>,
    id: &str,
    catalog: Catalog<'_>,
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

/// A KMS key: its own `KeyManager` decides when stored; otherwise an
/// AWS-reserved alias marks an AWS managed key and only owner aliases an
/// owner-created key. A key no alias names stays unclassified.
pub(super) fn kms_key(
    root: MapRef<'_>,
    catalog: Catalog<'_>,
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
