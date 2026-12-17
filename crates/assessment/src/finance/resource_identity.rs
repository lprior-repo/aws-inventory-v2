mod decision;
#[cfg(kani)]
mod proofs;

use super::cur_line::CurLine;
use inventory_core::inventory::{AccountId, Region, ResourceId, ServiceId};

pub const MAX_RESOURCE_ID_BYTES: usize = 4096;
const MAX_REGION_BYTES: usize = 64;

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

impl UnmatchedReason {
    fn from_identity_fault(fault: decision::IdentityFault) -> Self {
        match fault {
            decision::IdentityFault::Missing => Self::MissingResourceId,
            decision::IdentityFault::Blank => Self::BlankResourceId,
            decision::IdentityFault::TooLong => Self::ResourceIdTooLong,
            decision::IdentityFault::UnknownService => Self::UnknownService,
        }
    }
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
    match cur_resource_key(account, region, service, resource_id) {
        Ok(key) => CurResourceIdentity::Matched(key),
        Err(reason) => CurResourceIdentity::Unmatched(reason),
    }
}

fn cur_resource_key(
    account: &str,
    region: &str,
    service: &str,
    resource_id: Option<&str>,
) -> Result<CurResourceKey, UnmatchedReason> {
    let canonical = decision::canonical_service(service).or_else(|| {
        if decision::is_shared_elb_label(service) && region.len() <= MAX_REGION_BYTES {
            resource_id
                .filter(|id| id.len() <= MAX_RESOURCE_ID_BYTES)
                .and_then(|id| decision::elb_arn_service(account, region, id))
        } else {
            None
        }
    });
    let parts = decision::identity_decision(canonical, resource_id, MAX_RESOURCE_ID_BYTES)
        .map_err(UnmatchedReason::from_identity_fault)?;
    let service = parts.service.as_str();
    if region.len() > MAX_REGION_BYTES {
        return Err(UnmatchedReason::InvalidRegion);
    }
    if let Err(reason) = validate_scope(account, region, service) {
        return Err(if ResourceId::is_valid(parts.resource_id) {
            reason
        } else {
            UnmatchedReason::InvalidResourceId
        });
    }
    let resource_id =
        ResourceId::parse(parts.resource_id).map_err(|_| UnmatchedReason::InvalidResourceId)?;
    Ok(CurResourceKey {
        account: AccountId::parse(account).map_err(|_| UnmatchedReason::InvalidAccount)?,
        region: Region::parse(region).map_err(|_| UnmatchedReason::InvalidRegion)?,
        service: ServiceId::parse(service).map_err(|_| UnmatchedReason::UnknownService)?,
        resource_id,
    })
}

fn validate_scope(account: &str, region: &str, service: &str) -> Result<(), UnmatchedReason> {
    if account.is_empty() {
        return Err(UnmatchedReason::MissingAccount);
    }
    if !AccountId::is_valid(account) {
        return Err(UnmatchedReason::InvalidAccount);
    }
    if region.is_empty() {
        return Err(UnmatchedReason::MissingRegion);
    }
    if !Region::is_valid(region) {
        return Err(UnmatchedReason::InvalidRegion);
    }
    if !ServiceId::is_valid(service) {
        return Err(UnmatchedReason::UnknownService);
    }
    Ok(())
}

pub fn normalize_cur_line(line: &CurLine<'_>) -> CurResourceIdentity {
    normalize_cur_resource_identity(
        line.usage_account(),
        line.region(),
        line.service(),
        line.resource_id(),
    )
}

#[cfg(test)]
mod tests {
    use super::{CurResourceIdentity, UnmatchedReason, normalize_cur_resource_identity};

    const ACCOUNT: &str = "123456789012";
    const REGION: &str = "us-west-2";

    fn assert_key(service: &str, id: &str, expected: &str, region: &str) {
        let identity = normalize_cur_resource_identity(ACCOUNT, region, service, Some(id));
        assert!(matches!(
            identity,
            CurResourceIdentity::Matched(key)
                if key.account().as_str() == ACCOUNT
                    && key.region().as_str() == region
                    && key.service().as_str() == expected
                    && key.resource_id().as_str() == id
        ));
    }

    #[test]
    fn exact_cur_aliases_use_catalog_scopes_without_rewriting_id_or_region() {
        assert_key("EC2", "i-1", "ec2", REGION);
        assert_key("Amazon CloudFront", "E1ABCD23EFGHIJ", "cloudfront", "global");
        assert_key("AmazonCloudFront", "E1ABCD23EFGHIJ", "cloudfront", "global");
        assert_key("Amazon Route 53", "/hostedzone/Z123", "route-53", "global");
        assert_key("AmazonRoute53", "Z123", "route-53", REGION);
        assert_key("route53", "Z123", "route-53", "global");
        assert_key("route-53", "/hostedzone/Z123", "route-53", "global");
        assert_eq!(
            normalize_cur_resource_identity(ACCOUNT, "", "AmazonRoute53", Some("Z123")),
            CurResourceIdentity::Unmatched(UnmatchedReason::MissingRegion),
        );
    }

    #[test]
    fn shared_elb_labels_require_a_scoped_arn_with_generation_evidence() {
        let classic = "arn:aws:elasticloadbalancing:us-west-2:123456789012:loadbalancer/Example";
        let v2 = "arn:aws:elasticloadbalancing:us-west-2:123456789012:\
                  loadbalancer/app/Example/50dc6c495c0c9188";
        assert_key(
            "Elastic Load Balancing",
            classic,
            "elastic-load-balancing",
            REGION,
        );
        assert_key("AWSELB", v2, "elastic-load-balancing-v2", REGION);
        assert_key(
            "elastic-load-balancing",
            "Example",
            "elastic-load-balancing",
            REGION,
        );
        assert_key(
            "elastic-load-balancing-v2",
            v2,
            "elastic-load-balancing-v2",
            REGION,
        );
        assert_key(
            "elasticloadbalancing",
            "arn:aws:elasticloadbalancing:us-west-2:123456789012:targetgroup/Example/73e2d6bc24d8a067",
            "elastic-load-balancing-v2",
            REGION,
        );
        assert_key(
            "Amazon Elastic Load Balancing",
            "arn:aws-us-gov:elasticloadbalancing:us-gov-west-1:123456789012:\
             loadbalancer/net/Example/50dc6c495c0c9188",
            "elastic-load-balancing-v2",
            "us-gov-west-1",
        );
        for id in [
            "Example",
            "loadbalancer/app/Example/50dc6c495c0c9188",
            "arn:aws:elasticloadbalancing:us-west-2:210987654321:loadbalancer/Example",
            "arn:aws-cn:elasticloadbalancing:us-west-2:123456789012:loadbalancer/Example",
            "arn:aws:elasticloadbalancing:us-west-2:123456789012:loadbalancer/app/Example",
            "arn:aws:elasticloadbalancing:us-west-2:123456789012:loadbalancer/app/Example/1",
        ] {
            assert_eq!(
                normalize_cur_resource_identity(ACCOUNT, REGION, "AWSELB", Some(id)),
                CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
            );
        }
        assert_eq!(
            normalize_cur_resource_identity(ACCOUNT, "us-east-1", "AWSELB", Some(v2)),
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
        );
    }

    #[test]
    fn unicode_whitespace_is_rejected_without_rewriting_nearby_identifiers() {
        let whitespace = "\u{b}\u{85}\u{a0}\u{1680}\u{2000}\u{200a}\
                          \u{2028}\u{2029}\u{202f}\u{205f}\u{3000}";
        assert_eq!(
            normalize_cur_resource_identity(ACCOUNT, REGION, "EC2", Some(whitespace)),
            CurResourceIdentity::Unmatched(UnmatchedReason::BlankResourceId),
        );
        assert_key("EC2", "\u{2003}\u{200b}", "ec2", REGION);
    }

    #[test]
    fn invalid_borrowed_fields_are_rejected_with_exact_reasons() {
        let id = "A".repeat(super::MAX_RESOURCE_ID_BYTES);
        for (account, region, reason) in [
            ("", REGION, UnmatchedReason::MissingAccount),
            ("12345678901x", REGION, UnmatchedReason::InvalidAccount),
            (ACCOUNT, "", UnmatchedReason::MissingRegion),
            (ACCOUNT, "bad_region", UnmatchedReason::InvalidRegion),
        ] {
            assert_eq!(
                normalize_cur_resource_identity(account, region, "EC2", Some(&id)),
                CurResourceIdentity::Unmatched(reason),
            );
        }
        assert_eq!(
            normalize_cur_resource_identity("", "bad_region", "EC2", Some("i-\0")),
            CurResourceIdentity::Unmatched(UnmatchedReason::InvalidResourceId),
        );
        assert_eq!(
            normalize_cur_resource_identity("", &"x".repeat(65), "EC2", Some("i-\0")),
            CurResourceIdentity::Unmatched(UnmatchedReason::InvalidRegion),
        );
    }
}
