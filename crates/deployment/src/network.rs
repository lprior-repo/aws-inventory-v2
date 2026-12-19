//! AWS-created VPC defaults, which only other records of the snapshot can
//! identify: an internet gateway or route table is AWS-created when it belongs
//! to a default VPC, and a security group rule when its group is a default
//! security group. Each looks only at its own account and Region's evidence.

use super::{ClassifyError, Deployment, VpcEvidenceState, evidence::Scope, field, flag, text};
use inventory_core::{
    catalog::Catalog,
    record::{MapRef, ValueRef},
};

/// Classifies a VPC only when all observed records for its scoped ID agree.
pub(super) fn vpc(
    root: MapRef<'_>,
    catalog: Catalog<'_>,
    stored: super::Stored<'_>,
    scope: &Scope,
) -> Result<Deployment, ClassifyError> {
    let id = text(root, &["VpcId"], catalog)?.unwrap_or(stored.id);
    if matches!(
        scope.vpc_state(id),
        VpcEvidenceState::Incomplete | VpcEvidenceState::Ambiguous
    ) {
        return Ok(Deployment::Unclassified);
    }
    Ok(match flag(root, "IsDefault", catalog)? {
        Some(true) => Deployment::Excluded,
        Some(false) => Deployment::Deployed,
        None => Deployment::Unclassified,
    })
}
/// Excluded when AWS created the VPC, deployed when its owner did, and
/// unclassified when the scope holds no such VPC.
fn in_vpc(vpc: &str, scope: &Scope) -> Deployment {
    match scope.vpc_state(vpc) {
        VpcEvidenceState::Default => Deployment::Excluded,
        VpcEvidenceState::OwnerCreated => Deployment::Deployed,
        VpcEvidenceState::Incomplete | VpcEvidenceState::Ambiguous | VpcEvidenceState::Missing => {
            Deployment::Unclassified
        }
    }
}

/// Deployed when detached or attached to a VPC the owner created; excluded
/// when attached to a default VPC.
pub(super) fn internet_gateway(
    root: MapRef<'_>,
    catalog: Catalog<'_>,
    scope: &Scope,
) -> Result<Deployment, ClassifyError> {
    let Some(ValueRef::List(attachments)) = field(root, "Attachments", catalog)? else {
        return Ok(Deployment::Unclassified);
    };
    let mut deployment = Deployment::Deployed;
    for attachment in attachments.iter()? {
        let ValueRef::Map(attachment) = attachment? else {
            return Ok(Deployment::Unclassified);
        };
        let Some(vpc) = text(attachment, &["VpcId"], catalog)? else {
            return Ok(Deployment::Unclassified);
        };
        match in_vpc(vpc, scope) {
            Deployment::Deployed => {}
            Deployment::Excluded => deployment = Deployment::Excluded,
            Deployment::Unclassified => return Ok(Deployment::Unclassified),
        }
    }
    Ok(deployment)
}

/// Excluded when in a default VPC or when it is its VPC's main route table,
/// which AWS creates with every VPC; deployed otherwise.
pub(super) fn route_table(
    root: MapRef<'_>,
    catalog: Catalog<'_>,
    scope: &Scope,
) -> Result<Deployment, ClassifyError> {
    let Some(vpc) = text(root, &["VpcId"], catalog)? else {
        return Ok(Deployment::Unclassified);
    };
    let deployment = in_vpc(vpc, scope);
    if deployment != Deployment::Deployed {
        return Ok(deployment);
    }
    let Some(ValueRef::List(associations)) = field(root, "Associations", catalog)? else {
        return Ok(Deployment::Unclassified);
    };
    for association in associations.iter()? {
        let ValueRef::Map(association) = association? else {
            return Ok(Deployment::Unclassified);
        };
        match flag(association, "Main", catalog)? {
            Some(true) => return Ok(Deployment::Excluded),
            Some(false) => {}
            None => return Ok(Deployment::Unclassified),
        }
    }
    Ok(Deployment::Deployed)
}

/// A rule owned by `account`: excluded for a default security group,
/// deployed for an owner-created group, and unclassified without evidence.
pub(super) fn security_group_rule(
    root: MapRef<'_>,
    catalog: Catalog<'_>,
    account: &str,
    scope: &Scope,
) -> Result<Deployment, ClassifyError> {
    if text(root, &["GroupOwnerId"], catalog)? != Some(account) {
        return Ok(Deployment::Unclassified);
    }
    let group = text(root, &["GroupId"], catalog)?
        .and_then(|id| scope.security_groups.get(id))
        .map(|evidence| evidence.value);
    Ok(match group {
        Some(true) => Deployment::Excluded,
        Some(false) => Deployment::Deployed,
        None => Deployment::Unclassified,
    })
}
