use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey, ScopeOutcome};

pub(super) fn outcome_code(value: ScopeOutcome) -> u8 {
    match value {
        ScopeOutcome::Complete => 0,
        ScopeOutcome::Partial => 1,
        ScopeOutcome::Inaccessible => 2,
        ScopeOutcome::Unsupported => 3,
        ScopeOutcome::Failed => 4,
        ScopeOutcome::Unobserved => 5,
    }
}

pub(super) fn outcome_from_code(code: u8) -> Option<ScopeOutcome> {
    match code {
        0 => Some(ScopeOutcome::Complete),
        1 => Some(ScopeOutcome::Partial),
        2 => Some(ScopeOutcome::Inaccessible),
        3 => Some(ScopeOutcome::Unsupported),
        4 => Some(ScopeOutcome::Failed),
        5 => Some(ScopeOutcome::Unobserved),
        _ => None,
    }
}

pub(super) fn resource_key_valid(account: &str, region: &str, kind: &str, id: &str) -> bool {
    AccountId::is_valid(account)
        && Region::is_valid(region)
        && Kind::is_valid(kind)
        && ResourceId::is_valid(id)
}

pub(super) fn parse_resource_key(
    account: &str,
    region: &str,
    kind: &str,
    id: &str,
) -> Option<ResourceKey> {
    Some(ResourceKey {
        account: AccountId::parse(account).ok()?,
        region: Region::parse(region).ok()?,
        kind: Kind::parse(kind).ok()?,
        id: ResourceId::parse(id).ok()?,
    })
}
