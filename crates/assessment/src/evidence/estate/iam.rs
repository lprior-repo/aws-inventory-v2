#[path = "iam/network.rs"]
mod network;
#[path = "iam/services.rs"]
mod services;
#[path = "iam/trust.rs"]
mod trust;

use inventory_core::{
    catalog::Catalog,
    record::{KeyRef, MapRef, ValueRef},
};
use inventory_deployment::{Stored, iam_identity, organization_partition, regional_partition};
use inventory_read::model::{GraphEdge, GraphNode};
use std::collections::BTreeMap;

const ACCOUNT: &str = "AWS::Organizations::Account";
const ASSIGNMENT: &str = "AWS::ApiOnly::SSOAccountAssignment";
const PERMISSION_SET: &str = "AWS::SSO::PermissionSet";
const ROLE: &str = "AWS::IAM::Role";
const USER: &str = "AWS::IAM::User";
const POLICY: &str = "AWS::IAM::ManagedPolicy";
const PROFILE: &str = "AWS::IAM::InstanceProfile";
const INSTANCE: &str = "AWS::EC2::Instance";
const ALIAS: &str = "AWS::Lambda::Alias";
const VERSION: &str = "AWS::Lambda::Version";
const FUNCTION: &str = "AWS::Lambda::Function";
const SUBSCRIPTION: &str = "AWS::SNS::Subscription";
const FLOW_LOG: &str = "AWS::EC2::FlowLog";

type Key<'a> = [&'a str; 4];

#[derive(Clone, Copy)]
struct Fields<'a, 'c> {
    root: MapRef<'a>,
    catalog: Catalog<'c>,
}

impl<'a, 'c> Fields<'a, 'c> {
    fn lookup(self, name: &str) -> Option<Option<ValueRef<'a>>> {
        let mut found = None;
        let Ok(entry_iter) = self.root.try_iter() else {
            return None;
        };
        for entry in entry_iter {
            let (key, value) = entry.ok()?;
            let inner_key = match key {
                KeyRef::Field(id) => self.catalog.field_name(id).ok()?,
                KeyRef::Name(name_key) => name_key,
            };
            if inner_key == name && found.replace(value).is_some() {
                return None;
            }
        }
        Some(found)
    }

    fn field(self, name: &str) -> Option<ValueRef<'a>> {
        self.lookup(name)?
    }

    fn matches_optional_text(self, name: &str, expected: &str) -> bool {
        match self.lookup(name) {
            Some(None) => true,
            Some(Some(ValueRef::Text(value))) => value == expected,
            _ => false,
        }
    }

    fn matches_optional_id(self, name: &str, target: Self, target_name: &str) -> bool {
        match self.lookup(name) {
            Some(None) => true,
            Some(Some(ValueRef::Text(id))) => target.text(target_name) == Some(id),
            _ => false,
        }
    }

    fn text(self, name: &str) -> Option<&'a str> {
        match self.field(name)? {
            ValueRef::Text(value) if !value.is_empty() => Some(value),
            ValueRef::Null
            | ValueRef::Bool(_)
            | ValueRef::Int(_)
            | ValueRef::Float(_)
            | ValueRef::Text(_)
            | ValueRef::Bytes(_)
            | ValueRef::Time(_)
            | ValueRef::List(_)
            | ValueRef::Map(_) => None,
        }
    }

    fn child(self, name: &str) -> Option<Self> {
        let ValueRef::Map(root) = self.field(name)? else {
            return None;
        };
        Some(Self { root, ..self })
    }

    fn profile_role(self) -> Option<Self> {
        let ValueRef::List(roles) = self.field("Roles")? else {
            return None;
        };
        let Ok(mut roles_iter) = roles.try_iter() else {
            return None;
        };
        let ValueRef::Map(root) = roles_iter.next()?.ok()? else {
            return None;
        };
        roles_iter.next().is_none().then_some(Self { root, ..self })
    }
}

fn account_id(id: &str) -> bool {
    id.len() == 12 && id.bytes().all(|b| b.is_ascii_digit())
}

fn arn<'a>(id: &'a str, service: &str, region: &str) -> Option<(&'a str, &'a str, &'a str)> {
    let mut parts = id.splitn(6, ':');
    if parts.next()? != "arn" {
        return None;
    }
    let partition = parts.next()?;
    if !(partition == "aws" || partition.starts_with("aws-"))
        || parts.next()? != service
        || parts.next()? != region
    {
        return None;
    }
    let account = parts.next()?;
    let resource = parts.next()?;
    (account_id(account) && !resource.is_empty()).then_some((partition, account, resource))
}

fn iam_partition([account, region, kind, id]: Key<'_>) -> Option<&str> {
    (region == "global").then_some(iam_identity(id, kind, account)?.partition)
}

fn member<'a>([_, region, _, id]: Key<'a>, fields: &Fields<'a, '_>) -> Option<(&'a str, &'a str)> {
    let member = fields.text("Id")?;
    let partition = organization_partition(id, member)?;
    (region == "global" && fields.text("Arn")? == id).then_some((partition, member))
}

fn assignment<'a>(id: &'a str, fields: &Fields<'a, '_>) -> Option<(&'a str, &'a str, &'a str)> {
    let mut parts = id.split('|');
    let mut component = || {
        let (count, value) = parts.next()?.split_once(':')?;
        (!value.is_empty()
            && count.parse::<usize>().ok()? == value.len()
            && count.starts_with(|ch: char| matches!(ch, '1'..='9')))
        .then_some(value)
    };
    let instance = component()?;
    let permission = component()?;
    let member = component()?;
    let principal = component()?;
    let principal_type = component()?;
    if parts.next().is_some()
        || !account_id(member)
        || !matches!(principal_type, "USER" | "GROUP")
        || fields.text("AccountId")? != member
        || fields.text("PermissionSetArn")? != permission
        || fields.text("PrincipalId")? != principal
        || fields.text("PrincipalType")? != principal_type
    {
        return None;
    }
    let (partition, instance_id) = instance
        .strip_prefix("arn:")?
        .split_once(":sso:::instance/")?;
    let (permission_partition, resource) = permission
        .strip_prefix("arn:")?
        .split_once(":sso:::permissionSet/")?;
    let (owner, set) = resource.split_once('/')?;
    ((partition == "aws" || partition.starts_with("aws-"))
        && partition == permission_partition
        && !instance_id.is_empty()
        && instance_id == owner
        && !set.is_empty()
        && !set.contains('/'))
    .then_some((partition, member, permission))
}

fn node([account, region, kind, id]: Key<'_>) -> GraphNode {
    GraphNode {
        account: account.into(),
        region: region.into(),
        kind: kind.into(),
        id: id.into(),
    }
}

fn edge(from: &Key<'_>, to: &Key<'_>, relation: &str, provenance: &str) -> GraphEdge {
    GraphEdge {
        from: node(*from),
        to: node(*to),
        relation: relation.into(),
        provenance: provenance.into(),
    }
}

fn reference<'a>(
    [account, region, kind, id]: Key<'a>,
    fields: &Fields<'a, '_>,
) -> Option<(&'a str, &'static str, &'static str)> {
    match kind {
        FUNCTION | VERSION if fields.text("FunctionArn")? == id => {
            let (partition, owner, resource) = arn(id, "lambda", region)?;
            let function = resource.strip_prefix("function:")?;
            let provenance = if kind == VERSION {
                let (name, version) = function.split_once(':')?;
                if name.is_empty()
                    || fields.text("Version")? != version
                    || !version.bytes().all(|byte| byte.is_ascii_digit())
                {
                    return None;
                }
                "record:Version.Role"
            } else {
                if function.is_empty() || function.contains(':') {
                    return None;
                }
                "record:Function.Role"
            };
            let role = fields.text("Role")?;
            (account == owner && region != "global" && arn(role, "iam", "")?.0 == partition)
                .then_some((role, "ASSUMES_ROLE", provenance))
        }
        SUBSCRIPTION => {
            let attributes = fields.child("Attributes")?;
            let (partition, _, _) = arn(id, "sns", region)?;
            let principal = attributes.text("SubscriptionPrincipal")?;
            (attributes.text("SubscriptionArn")? == id
                && attributes.text("Owner")? == account
                && region != "global"
                && arn(principal, "iam", "")?.0 == partition)
                .then_some((
                    principal,
                    "SUBSCRIPTION_PRINCIPAL",
                    "record:Attributes.SubscriptionPrincipal",
                ))
        }
        FLOW_LOG if fields.text("FlowLogId")? == id && region != "global" => Some((
            fields.text("DeliverLogsPermissionArn")?,
            "USES_ROLE",
            "record:DeliverLogsPermissionArn",
        )),
        _ => None,
    }
}

pub fn iam_edges<'a>(
    rows: impl IntoIterator<Item = Stored<'a>>,
    catalog: Catalog<'_>,
) -> Vec<GraphEdge> {
    let mut records = BTreeMap::new();
    for row in rows {
        if row.kind == VERSION && row.id.ends_with(":$LATEST") {
            continue;
        }
        if !network::relevant(row.kind)
            && !services::relevant(row.kind)
            && !matches!(
                row.kind,
                ACCOUNT
                    | ASSIGNMENT
                    | PERMISSION_SET
                    | ROLE
                    | USER
                    | POLICY
                    | PROFILE
                    | INSTANCE
                    | FUNCTION
                    | ALIAS
                    | VERSION
                    | SUBSCRIPTION
                    | FLOW_LOG
            )
        {
            continue;
        }
        let key = [row.account, row.region, row.kind, row.id];
        records
            .entry(key)
            .and_modify(|previous| *previous = None)
            .or_insert_with(|| {
                let root = MapRef::from_bytes_bounded(row.record).ok()?;
                let fields = Fields { root, catalog };
                if matches!(row.kind, ROLE | USER | POLICY | PROFILE) {
                    let identity = iam_identity(row.id, row.kind, row.account)?;
                    if row.region != "global"
                        || fields.text("Arn")? != row.id
                        || !fields.matches_optional_text("Path", identity.path)
                        || !fields.matches_optional_text(identity.name_field, identity.name)
                    {
                        return None;
                    }
                }
                Some(fields)
            });
    }
    let mut accounts = BTreeMap::new();
    for (key, value) in &records {
        if matches!(key, [_, _, ACCOUNT, _])
            && let Some(scope) = value.as_ref().and_then(|f| member(*key, f))
        {
            accounts
                .entry(scope)
                .and_modify(|entry| *entry = None)
                .or_insert(Some(*key));
        }
    }
    let mut edges = Vec::new();
    for (key, value) in &records {
        let Some(fields) = value else { continue };
        let [account, region, kind, id] = *key;
        let global = |target_kind, target_id| {
            let target = [account, "global", target_kind, target_id];
            records
                .get(&target)
                .copied()
                .flatten()
                .map(|record| (target, record))
        };
        match kind {
            ALIAS => {
                if fields.text("AliasArn") == Some(id)
                    && let Some(name) = fields.text("Name")
                    && let Some(parent) =
                        inventory_deployment::lambda_alias_parent(id, name, account, region)
                    && let Some(Some(function)) = records.get(&[account, region, FUNCTION, parent])
                    && function.text("FunctionArn") == Some(parent)
                {
                    edges.push(edge(
                        key,
                        &[account, region, FUNCTION, parent],
                        "ALIAS_OF",
                        "record:Alias.AliasArn",
                    ));
                }
            }
            ASSIGNMENT => {
                let Some((partition, member, permission)) = assignment(id, fields) else {
                    continue;
                };
                if regional_partition(region) != Some(partition) {
                    continue;
                }
                let target = [account, region, PERMISSION_SET, permission];
                if let Some(Some(record)) = records.get(&target)
                    && record.text("$") == Some(permission)
                {
                    edges.push(edge(
                        key,
                        &target,
                        "ASSIGNS_PERMISSION_SET",
                        "record:AccountAssignment.PermissionSetArn",
                    ));
                }
                if let Some(&Some(org)) = accounts.get(&(partition, member))
                    && matches!(org, [collector, _, _, _] if collector == account)
                {
                    edges.push(edge(
                        key,
                        &org,
                        "ASSIGNED_TO_ACCOUNT",
                        "record:AccountAssignment.AccountId",
                    ));
                }
            }
            ROLE | USER => {
                if kind == ROLE
                    && let Some(partition) = iam_partition(*key)
                {
                    if let Some(&Some(org)) = accounts.get(&(partition, account)) {
                        edges.push(edge(
                            &org,
                            key,
                            "SCOPES",
                            "scope:Organizations.Account.Id = Role.account",
                        ));
                    }
                    if let Some(trusted) = trust::accounts(*fields, partition) {
                        for member in trusted {
                            if let Some(&Some(org)) = accounts.get(&(partition, member)) {
                                edges.push(edge(
                                    key,
                                    &org,
                                    "DECLARES_TRUST",
                                    "record:AssumeRolePolicyDocument.trust_statements.principals.AWS",
                                ));
                            }
                        }
                    }
                }
                if let Some(boundary) = fields.child("PermissionsBoundary")
                    && matches!(
                        boundary.lookup("PermissionsBoundaryType"),
                        Some(None | Some(ValueRef::Text("Policy" | "PermissionsBoundaryPolicy")))
                    )
                    && let Some(policy) = boundary.text("PermissionsBoundaryArn")
                    && let Some((target, _)) = global(POLICY, policy)
                    && iam_partition(*key) == iam_partition(target)
                {
                    edges.push(edge(
                        &target,
                        key,
                        "PERMISSIONS_BOUNDARY_FOR",
                        "record:PermissionsBoundary.PermissionsBoundaryArn",
                    ));
                }
            }
            PROFILE => {
                if let Some(role) = fields.profile_role()
                    && let Some(role_arn) = role.text("Arn")
                    && let Some((target, record)) = global(ROLE, role_arn)
                    && iam_partition(*key) == iam_partition(target)
                    && let Some(identity) = iam_identity(role_arn, ROLE, account)
                    && role.matches_optional_text("Path", identity.path)
                    && role.matches_optional_text("RoleName", identity.name)
                    && role.matches_optional_id("RoleId", record, "RoleId")
                {
                    edges.push(edge(key, &target, "HAS_ROLE", "record:Roles[].Arn"));
                }
            }
            INSTANCE if region != "global" && fields.text("InstanceId") == Some(id) => {
                if let Some(profile) = fields.child("IamInstanceProfile")
                    && let Some(profile_arn) = profile.text("Arn")
                    && let Some((target, record)) = global(PROFILE, profile_arn)
                    && iam_partition(target) == regional_partition(region)
                    && profile.matches_optional_id("Id", record, "InstanceProfileId")
                {
                    edges.push(edge(
                        key,
                        &target,
                        "USES_INSTANCE_PROFILE",
                        "record:IamInstanceProfile.Arn",
                    ));
                }
            }
            _ => {
                if let Some((role, relation, provenance)) = reference(*key, fields)
                    && let Some((target, _)) = global(ROLE, role)
                    && iam_partition(target) == regional_partition(region)
                {
                    edges.push(edge(key, &target, relation, provenance));
                }
            }
        }
    }
    services::append(&records, &mut edges);
    network::append(&records, &mut edges);
    edges
}

#[cfg(test)]
#[path = "iam/tests.rs"]
mod tests;
