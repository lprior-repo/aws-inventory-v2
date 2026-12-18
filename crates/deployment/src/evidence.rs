//! What other records of a snapshot say about a record: a VPC's internet
//! gateway and route tables, a security group's rules, a role's inline
//! policies and a KMS key are AWS-created or owner-created according to the
//! VPC, security group, role or alias records they belong to. Evidence only
//! applies within the account and Region it was observed in.

use super::{ClassifyError, Deployment, Stored, flag, text};
use inventory_core::{catalog::Catalog, record::MapRef};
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

/// The evidence of one account and Region.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Scope {
    /// VPC id to whether AWS created it as the Region's default VPC.
    pub(crate) vpcs: HashMap<String, bool>,
    /// Security group id to whether AWS created it as the VPC's default.
    pub(crate) security_groups: HashMap<String, bool>,
    /// Role name to whether AWS created the role.
    roles: HashMap<String, bool>,
    /// Key id to whether an AWS-reserved alias names it (an AWS managed key).
    keys: HashMap<String, bool>,
}

impl Evidence {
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
                if let (Some(id), Some(default)) = (
                    text(root, &["VpcId"], catalog)?,
                    flag(root, "IsDefault", catalog)?,
                ) {
                    self.scope_mut(stored).vpcs.insert(id.to_owned(), default);
                }
            }
            SECURITY_GROUP => {
                if let (Some(id), Some(name)) = (
                    text(root, &["GroupId"], catalog)?,
                    text(root, &["GroupName"], catalog)?,
                ) {
                    self.scope_mut(stored)
                        .security_groups
                        .insert(id.to_owned(), name == "default");
                }
            }
            ROLE => {
                let name = super::role_name(root, catalog)?;
                let Some(path) = text(root, &["Path"], catalog)?.filter(|path| !path.is_empty()) else {
                    return Ok(());
                };
                let aws = aws_role(name, path);
                self.scope_mut(stored).roles.insert(name.to_owned(), aws);
            }
            _ => {
                if let (Some(alias), Some(key)) = (
                    text(root, &["AliasName"], catalog)?,
                    text(root, &["TargetKeyId"], catalog)?,
                ) {
                    let aws = alias.starts_with(AWS_ALIAS_PREFIX);
                    let keys = &mut self.scope_mut(stored).keys;
                    let entry = keys.entry(key.to_owned()).or_insert(aws);
                    *entry |= aws;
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
        "AWS::EC2::InternetGateway"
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
    Ok(match scope.roles.get(role) {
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
        match text(root, &["KeyId"], catalog)?.and_then(|key| scope.keys.get(key)) {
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

