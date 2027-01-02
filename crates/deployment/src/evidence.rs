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
const VERSION: &str = "AWS::Lambda::Version";
const ALIAS_KIND: &str = "AWS::Lambda::Alias";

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

    pub(crate) functions: BTreeSet<Box<str>>,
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
        _ => None,
    }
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
        Some(if self.scope(&stored).functions.contains(function) {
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
            _ => {}
        }
                result.sources.sort_unstable_by(source_order);
