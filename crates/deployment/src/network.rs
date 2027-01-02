use super::{ClassifyError, Deployment, VpcEvidenceState, evidence::Scope, field, flag, text};
use inventory_core::{
    catalog::Catalog,
    record::{MapRef, ValueRef},
};

pub(super) fn vpc(
    root: MapRef<'_>,
    catalog: &Catalog<'_>,
    stored: &super::Stored<'_>,
    scope: &Scope,
) -> Result<Deployment, ClassifyError> {
    let id = match text(root, &["VpcId"], catalog)? {
        Some(id) => id,
        None => stored.id,
    };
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
fn in_vpc(vpc: &str, scope: &Scope) -> Deployment {
    match scope.vpc_state(vpc) {
        VpcEvidenceState::Default => Deployment::Excluded,
        VpcEvidenceState::OwnerCreated => Deployment::Deployed,
        VpcEvidenceState::Incomplete | VpcEvidenceState::Ambiguous | VpcEvidenceState::Missing => {
            Deployment::Unclassified
        }
    }
}

pub(super) fn internet_gateway(
    root: MapRef<'_>,
    catalog: &Catalog<'_>,
    scope: &Scope,
) -> Result<Deployment, ClassifyError> {
    let Some(ValueRef::List(attachments)) = field(root, "Attachments", catalog)? else {
        return Ok(Deployment::Unclassified);
    };
    let mut deployment = Deployment::Deployed;
    for attachment in attachments.try_iter()? {
        let ValueRef::Map(map_attachment) = attachment? else {
            return Ok(Deployment::Unclassified);
        };
        let Some(vpc) = text(map_attachment, &["VpcId"], catalog)? else {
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

pub(super) fn route_table(
    root: MapRef<'_>,
    catalog: &Catalog<'_>,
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
    for association in associations.try_iter()? {
        let ValueRef::Map(map_association) = association? else {
            return Ok(Deployment::Unclassified);
        };
        match flag(map_association, "Main", catalog)? {
            Some(true) => return Ok(Deployment::Excluded),
            Some(false) => {}
            None => return Ok(Deployment::Unclassified),
        }
    }
    Ok(Deployment::Deployed)
}

pub(super) fn security_group_rule(
    root: MapRef<'_>,
    catalog: &Catalog<'_>,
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
