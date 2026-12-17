mod decision;

use inventory_core::inventory::{AccountId, Region, ResourceId, ServiceId};
use super::cur_line::CurLine;

pub const MAX_RESOURCE_ID_BYTES: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CurResourceKey {
    account: AccountId,
    region: Region,
    service: ServiceId,
    resource_id: ResourceId,
}

impl CurResourceKey {
    pub fn account(&self) -> &AccountId {
        &self.account
    }

    pub fn region(&self) -> &Region {
        &self.region
    }

    pub fn service(&self) -> &ServiceId {
        &self.service
    }

    pub fn resource_id(&self) -> &ResourceId {
        &self.resource_id
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnmatchedReason {
    MissingResourceId,
    BlankResourceId,
    ResourceIdTooLong,
    InvalidResourceId,
    MissingAccount,
    InvalidAccount,
    MissingRegion,
    InvalidRegion,
    UnknownService,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CurResourceIdentity {
    Matched(CurResourceKey),
    Unmatched(UnmatchedReason),
}

pub fn normalize_cur_resource_identity(
    account: &str,
    region: &str,
    service: &str,
    resource_id: Option<&str>,
) -> CurResourceIdentity {
    let canonical = decision::canonical_service(service);
    let blank = resource_id.is_some_and(|value| {
        value.len() <= MAX_RESOURCE_ID_BYTES && value.chars().all(char::is_whitespace)
    });
    let parts = match decision::identity_decision(
        canonical,
        resource_id,
        blank,
        MAX_RESOURCE_ID_BYTES,
    ) {
        Ok(parts) => parts,
        Err(decision::IdentityFault::Missing) => {
            return CurResourceIdentity::Unmatched(UnmatchedReason::MissingResourceId);
        }
        Err(decision::IdentityFault::Blank) => {
            return CurResourceIdentity::Unmatched(UnmatchedReason::BlankResourceId);
        }
        Err(decision::IdentityFault::TooLong) => {
            return CurResourceIdentity::Unmatched(UnmatchedReason::ResourceIdTooLong);
        }
        Err(decision::IdentityFault::UnknownService) => {
            return CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService);
        }
    };
    let account = match AccountId::parse(account) {
        Ok(account) => account,
        Err(_) if account.is_empty() => {
            return CurResourceIdentity::Unmatched(UnmatchedReason::MissingAccount);
        }
        Err(_) => return CurResourceIdentity::Unmatched(UnmatchedReason::InvalidAccount),
    };
    let region = match Region::parse(region) {
        Ok(region) => region,
        Err(_) if region.is_empty() => {
            return CurResourceIdentity::Unmatched(UnmatchedReason::MissingRegion);
        }
        Err(_) => return CurResourceIdentity::Unmatched(UnmatchedReason::InvalidRegion),
    };
    let service = match ServiceId::parse(parts.service.as_str()) {
        Ok(service) => service,
        Err(_) => return CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
    };
    let resource_id = match ResourceId::parse(parts.resource_id) {
        Ok(resource_id) => resource_id,
        Err(_) => return CurResourceIdentity::Unmatched(UnmatchedReason::InvalidResourceId),
    };
    CurResourceIdentity::Matched(CurResourceKey {
        account,
        region,
        service,
        resource_id,
    })
}

pub fn normalize_cur_line(line: &CurLine<'_>) -> CurResourceIdentity {
    normalize_cur_resource_identity(
        line.usage_account(),
        line.region(),
        line.service(),
        line.resource_id(),
    )
}
