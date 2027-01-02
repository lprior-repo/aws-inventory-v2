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
type Records<'a, 'c> = BTreeMap<Key<'a>, Option<Fields<'a, 'c>>>;
type Accounts<'a> = BTreeMap<(&'a str, &'a str), Option<Key<'a>>>;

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
    if matches!(kind, FUNCTION | VERSION) && fields.text("FunctionArn")? == id {
        return function_reference(account, region, kind, id, fields);
    }
    if kind == SUBSCRIPTION {
        return subscription_reference(account, region, id, fields);
    }
    if kind == FLOW_LOG && fields.text("FlowLogId")? == id && region != "global" {
        return Some((
            fields.text("DeliverLogsPermissionArn")?,
            "USES_ROLE",
            "record:DeliverLogsPermissionArn",
        ));
    }
    None
}

fn function_reference<'a>(
    account: &'a str,
    region: &str,
    kind: &str,
    id: &'a str,
    fields: &Fields<'a, '_>,
) -> Option<(&'a str, &'static str, &'static str)> {
    let (partition, owner, resource) = arn(id, "lambda", region)?;
    let function = resource.strip_prefix("function:")?;
    let provenance = if kind == VERSION {
        version_provenance(function, fields)?
    } else {
        function_provenance(function)?
    };
    let role = fields.text("Role")?;
    (account == owner && region != "global" && arn(role, "iam", "")?.0 == partition).then_some((
        role,
        "ASSUMES_ROLE",
        provenance,
    ))
}

fn version_provenance<'a>(function: &str, fields: &Fields<'a, '_>) -> Option<&'static str> {
    let (name, version) = function.split_once(':')?;
    if name.is_empty()
        || fields.text("Version")? != version
        || !version.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    Some("record:Version.Role")
}

fn function_provenance(function: &str) -> Option<&'static str> {
    if function.is_empty() || function.contains(':') {
        return None;
    }
    Some("record:Function.Role")
}

fn subscription_reference<'a>(
    account: &'a str,
    region: &str,
    id: &'a str,
    fields: &Fields<'a, '_>,
) -> Option<(&'a str, &'static str, &'static str)> {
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

struct Context<'a, 'c> {
    records: Records<'a, 'c>,
    accounts: Accounts<'a>,
}

impl<'a, 'c> Context<'a, 'c> {
    fn global(
        &self,
        account: &'a str,
        kind: &'static str,
        id: &'a str,
    ) -> Option<(Key<'a>, Fields<'a, 'c>)> {
        let target = [account, "global", kind, id];
        self.records
            .get(&target)
            .copied()
            .flatten()
            .map(|record| (target, record))
    }
}

pub fn iam_edges<'a>(
    rows: impl IntoIterator<Item = Stored<'a>>,
    catalog: Catalog<'_>,
) -> Vec<GraphEdge> {
    let mut context = Context {
        records: Records::new(),
        accounts: Accounts::new(),
    };
    collect_records(&mut context.records, rows, catalog);
    context.accounts = account_scopes(&context.records);
    let mut edges = Vec::new();
    for (key, value) in &context.records {
        let Some(fields) = value else { continue };
        append_edges(&context, *key, fields, &mut edges);
    }
    services::append(&context.records, &mut edges);
    network::append(&context.records, &mut edges);
    edges
}

fn collect_records<'a, 'c>(
    records: &mut Records<'a, 'c>,
    rows: impl IntoIterator<Item = Stored<'a>>,
    catalog: Catalog<'c>,
) {
    for row in rows {
        if !relevant_row(&row) {
            continue;
        }
        let key = [row.account, row.region, row.kind, row.id];
        records
            .entry(key)
            .and_modify(|previous| *previous = None)
            .or_insert_with(|| parse_record(row, catalog));
    }
}

fn relevant_row(row: &Stored<'_>) -> bool {
    !(row.kind == VERSION && row.id.ends_with(":$LATEST"))
        && (network::relevant(row.kind)
            || services::relevant(row.kind)
            || matches!(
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
            ))
}

fn parse_record<'a, 'c>(row: Stored<'a>, catalog: Catalog<'c>) -> Option<Fields<'a, 'c>> {
    let root = MapRef::from_bytes_bounded(row.record).ok()?;
    let fields = Fields { root, catalog };
    if matches!(row.kind, ROLE | USER | POLICY | PROFILE) {
        return identity_fields(row, fields);
    }
    Some(fields)
}

fn identity_fields<'a, 'c>(row: Stored<'a>, fields: Fields<'a, 'c>) -> Option<Fields<'a, 'c>> {
    let identity = iam_identity(row.id, row.kind, row.account)?;
    if row.region != "global"
        || fields.text("Arn")? != row.id
        || !fields.matches_optional_text("Path", identity.path)
        || !fields.matches_optional_text(identity.name_field, identity.name)
    {
        return None;
    }
    Some(fields)
}

fn account_scopes<'a, 'c>(records: &Records<'a, 'c>) -> Accounts<'a> {
    let mut accounts = Accounts::new();
    for (key, value) in records {
        if matches!(key, [_, _, ACCOUNT, _])
            && let Some(scope) = value.as_ref().and_then(|f| member(*key, f))
        {
            accounts
                .entry(scope)
                .and_modify(|entry| *entry = None)
                .or_insert(Some(*key));
        }
    }
    accounts
}

fn append_edges<'a, 'c>(
    context: &Context<'a, 'c>,
    key: Key<'a>,
    fields: &Fields<'a, 'c>,
    edges: &mut Vec<GraphEdge>,
) {
    let [_, _, kind, _] = key;
    match kind {
        ALIAS => alias_edges(context, key, fields, edges),
        ASSIGNMENT => assignment_edges(context, key, fields, edges),
        ROLE | USER => role_edges(context, key, fields, edges),
        PROFILE => profile_edges(context, key, fields, edges),
        INSTANCE => instance_edges(context, key, fields, edges),
        _ => reference_edges(context, key, fields, edges),
    }
}

fn alias_edges<'a, 'c>(
    context: &Context<'a, 'c>,
    key: Key<'a>,
    fields: &Fields<'a, 'c>,
    edges: &mut Vec<GraphEdge>,
) {
    let [account, region, _, id] = key;
    if fields.text("AliasArn") == Some(id)
        && let Some(name) = fields.text("Name")
        && let Some(parent) = inventory_deployment::lambda_alias_parent(id, name, account, region)
        && let Some(Some(function)) = context.records.get(&[account, region, FUNCTION, parent])
        && function.text("FunctionArn") == Some(parent)
    {
        edges.push(edge(
            &key,
            &[account, region, FUNCTION, parent],
            "ALIAS_OF",
            "record:Alias.AliasArn",
        ));
    }
}

fn assignment_edges<'a, 'c>(
    context: &Context<'a, 'c>,
    key: Key<'a>,
    fields: &Fields<'a, 'c>,
    edges: &mut Vec<GraphEdge>,
) {
    let [account, region, _, id] = key;
    let Some((partition, member, permission)) = assignment(id, fields) else {
        return;
    };
    if regional_partition(region) != Some(partition) {
        return;
    }
    let target = [account, region, PERMISSION_SET, permission];
    if let Some(Some(record)) = context.records.get(&target)
        && record.text("$") == Some(permission)
    {
        edges.push(edge(
            &key,
            &target,
            "ASSIGNS_PERMISSION_SET",
            "record:AccountAssignment.PermissionSetArn",
        ));
    }
    if let Some(&Some(org)) = context.accounts.get(&(partition, member))
        && matches!(org, [collector, _, _, _] if collector == account)
    {
        edges.push(edge(
            &key,
            &org,
            "ASSIGNED_TO_ACCOUNT",
            "record:AccountAssignment.AccountId",
        ));
    }
}

fn role_edges<'a, 'c>(
    context: &Context<'a, 'c>,
    key: Key<'a>,
    fields: &Fields<'a, 'c>,
    edges: &mut Vec<GraphEdge>,
) {
    let [_, _, kind, _] = key;
    if kind == ROLE {
        role_scope_edges(context, key, fields, edges);
    }
    boundary_edges(context, key, fields, edges);
}

fn role_scope_edges<'a, 'c>(
    context: &Context<'a, 'c>,
    key: Key<'a>,
    fields: &Fields<'a, 'c>,
    edges: &mut Vec<GraphEdge>,
) {
    let [account, _, _, _] = key;
    let Some(partition) = iam_partition(key) else {
        return;
    };
    if let Some(&Some(org)) = context.accounts.get(&(partition, account)) {
        edges.push(edge(
            &org,
            &key,
            "SCOPES",
            "scope:Organizations.Account.Id = Role.account",
        ));
    }
    declare_trust_edges(context, key, fields, partition, edges);
}

fn declare_trust_edges<'a, 'c>(
    context: &Context<'a, 'c>,
    key: Key<'a>,
    fields: &Fields<'a, 'c>,
    partition: &'a str,
    edges: &mut Vec<GraphEdge>,
) {
    let Some(trusted) = trust::accounts(fields, partition) else {
        return;
    };
    for member in trusted {
        if let Some(&Some(org)) = context.accounts.get(&(partition, member)) {
            edges.push(edge(
                &key,
                &org,
                "DECLARES_TRUST",
                "record:AssumeRolePolicyDocument.trust_statements.principals.AWS",
            ));
        }
    }
}

fn boundary_edges<'a, 'c>(
    context: &Context<'a, 'c>,
    key: Key<'a>,
    fields: &Fields<'a, 'c>,
    edges: &mut Vec<GraphEdge>,
) {
    let [account, _, _, _] = key;
    let Some(boundary) = fields.child("PermissionsBoundary") else {
        return;
    };
    if !matches!(
        boundary.lookup("PermissionsBoundaryType"),
        Some(None | Some(ValueRef::Text("Policy" | "PermissionsBoundaryPolicy")))
    ) {
        return;
    }
    let Some(policy) = boundary.text("PermissionsBoundaryArn") else {
        return;
    };
    let Some((target, _)) = context.global(account, POLICY, policy) else {
        return;
    };
    if iam_partition(key) != iam_partition(target) {
        return;
    }
    edges.push(edge(
        &target,
        &key,
        "PERMISSIONS_BOUNDARY_FOR",
        "record:PermissionsBoundary.PermissionsBoundaryArn",
    ));
}

fn profile_edges<'a, 'c>(
    context: &Context<'a, 'c>,
    key: Key<'a>,
    fields: &Fields<'a, 'c>,
    edges: &mut Vec<GraphEdge>,
) {
    let [account, _, _, _] = key;
    if let Some(role) = fields.profile_role()
        && let Some(role_arn) = role.text("Arn")
        && let Some((target, record)) = context.global(account, ROLE, role_arn)
        && iam_partition(key) == iam_partition(target)
        && let Some(identity) = iam_identity(role_arn, ROLE, account)
        && role.matches_optional_text("Path", identity.path)
        && role.matches_optional_text("RoleName", identity.name)
        && role.matches_optional_id("RoleId", record, "RoleId")
    {
        edges.push(edge(&key, &target, "HAS_ROLE", "record:Roles[].Arn"));
    }
}

fn instance_edges<'a, 'c>(
    context: &Context<'a, 'c>,
    key: Key<'a>,
    fields: &Fields<'a, 'c>,
    edges: &mut Vec<GraphEdge>,
) {
    let [account, region, _, id] = key;
    if region == "global" || fields.text("InstanceId") != Some(id) {
        return;
    }
    if let Some(profile) = fields.child("IamInstanceProfile")
        && let Some(profile_arn) = profile.text("Arn")
        && let Some((target, record)) = context.global(account, PROFILE, profile_arn)
        && iam_partition(target) == regional_partition(region)
        && profile.matches_optional_id("Id", record, "InstanceProfileId")
    {
        edges.push(edge(
            &key,
            &target,
            "USES_INSTANCE_PROFILE",
            "record:IamInstanceProfile.Arn",
        ));
    }
}

fn reference_edges<'a, 'c>(
    context: &Context<'a, 'c>,
    key: Key<'a>,
    fields: &Fields<'a, 'c>,
    edges: &mut Vec<GraphEdge>,
) {
    let [account, region, _, _] = key;
    if let Some((role, relation, provenance)) = reference(key, fields)
        && let Some((target, _)) = context.global(account, ROLE, role)
        && iam_partition(target) == regional_partition(region)
    {
        edges.push(edge(&key, &target, relation, provenance));
    }
}

#[cfg(test)]
#[path = "iam/tests.rs"]
mod tests;
