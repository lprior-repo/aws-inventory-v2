use super::super::{exclude_members, name, path};
use super::{NameError, ServiceOverlay};
use crate::overlay::{ExecutionBranch, FixedValue, Identity, IdentityField, Scope};
use std::collections::BTreeMap;

pub(super) fn adjust(service: &mut ServiceOverlay) -> Result<(), NameError> {
    if let Some(plan) = service
        .operations
        .get_mut(&name("ListOrganizationAdminAccounts")?)
    {
        plan.branches = feature_branches()?;
        plan.identity = Some(Identity::CorrelatedKey(vec![
            IdentityField::Request(path("Feature")?),
            IdentityField::Selected(path("AccountId")?),
        ]));
    }
    exclude_members(service, "ListMembers", &["Members.Email"])
}

fn feature_branches() -> Result<Vec<ExecutionBranch>, NameError> {
    ["SecurityHub", "SecurityHubV2"]
        .into_iter()
        .map(|feature| {
            Ok(ExecutionBranch {
                discriminator: feature.to_owned(),
                fixed: BTreeMap::from([(path("Feature")?, FixedValue::String(feature.to_owned()))]),
                bind: BTreeMap::new(),
                emission: None,
                row_policy: None,
                scope: Scope::Region,
                request_region: None,
            })
        })
        .collect()
}
