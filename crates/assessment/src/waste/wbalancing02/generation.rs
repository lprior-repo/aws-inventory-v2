use crate::evidence::fact::{FactError, MAX_RULE_VERSION_BYTES};
use inventory_core::inventory::ResourceKey;

const GENERATION_DOMAIN: u8 = 0xB2;

pub(super) fn resource_bound_version(
    rule_version: &[u8],
    resource: &ResourceKey,
) -> Result<([u8; MAX_RULE_VERSION_BYTES], usize), FactError> {
    let digest = generation_digest(resource)?;
    let digest_start = rule_version
        .len()
        .checked_add(1)
        .ok_or(FactError::OutputTooSmall {
            needed: usize::MAX,
            available: MAX_RULE_VERSION_BYTES,
        })?;
    let len = digest_start
        .checked_add(digest.len())
        .ok_or(FactError::OutputTooSmall {
            needed: usize::MAX,
            available: MAX_RULE_VERSION_BYTES,
        })?;
    if len > MAX_RULE_VERSION_BYTES {
        return Err(FactError::OutputTooSmall {
            needed: len,
            available: MAX_RULE_VERSION_BYTES,
        });
    }
    let mut version = [0u8; MAX_RULE_VERSION_BYTES];
    version
        .get_mut(..rule_version.len())
        .ok_or(FactError::OutputTooSmall {
            needed: rule_version.len(),
            available: MAX_RULE_VERSION_BYTES,
        })?
        .copy_from_slice(rule_version);
    *version
        .get_mut(rule_version.len())
        .ok_or(FactError::OutputTooSmall {
            needed: digest_start,
            available: MAX_RULE_VERSION_BYTES,
        })? = 0;
    version
        .get_mut(digest_start..len)
        .ok_or(FactError::OutputTooSmall {
            needed: len,
            available: MAX_RULE_VERSION_BYTES,
        })?
        .copy_from_slice(&digest);
    Ok((version, len))
}

fn generation_digest(resource: &ResourceKey) -> Result<[u8; 32], FactError> {
    let mut hasher = blake3::Hasher::new();
    hasher.update(&[GENERATION_DOMAIN]);
    for field in [
        resource.account.as_str().as_bytes(),
        resource.region.as_str().as_bytes(),
        resource.kind.as_str().as_bytes(),
        resource.id.as_str().as_bytes(),
    ] {
        let field_len = u64::try_from(field.len()).map_err(|_| FactError::FieldTooLong {
            field: crate::evidence::fact::Field::SubjectKey,
            len: field.len(),
            max: usize::MAX,
        })?;
        hasher.update(&field_len.to_be_bytes());
        hasher.update(field);
    }
    let mut digest = [0u8; 32];
    digest.copy_from_slice(hasher.finalize().as_bytes());
    Ok(digest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evidence::fact::{
        AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
        Finding, ReasonCode,
    };
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId};

    fn finding_for_kind(kind: &str) -> Result<Finding, Box<dyn std::error::Error>> {
        let resource = ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse("us-east-1")?,
            kind: Kind::parse(kind)?,
            id: ResourceId::parse("net-prod")?,
        };
        let (version, version_len) = resource_bound_version(b"1", &resource)?;
        let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?;
        let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
            context,
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::None,
            observed_at_ms: 1_000,
            confidence_permille: 1_000,
            amount_basis: AmountBasis::Gross {
                usd_micros: 4_200_000,
            },
        })?;
        Ok(Finding::new(&crate::evidence::fact::FindingInput {
            rule_id: b"aiwbalancing02.zero_requests_over_window",
            rule_version: &version[..version_len],
            subject_key: resource.id.as_str().as_bytes(),
            evidence_source: b"aws.cloudwatch.count.verified.requests",
            evidence_reference: EvidenceReference::from_bytes([7; 32]),
            period: 60,
            envelope,
        })?)
    }

    #[test]
    fn kind_changes_origin_identity_without_changing_subject_or_amount()
    -> Result<(), Box<dyn std::error::Error>> {
        let balancer = finding_for_kind("AWS::ElasticLoadBalancingV2::LoadBalancer")?;
        let other = finding_for_kind("AWS::ElasticLoadBalancing::LoadBalancer")?;
        assert_eq!(balancer.subject_key(), other.subject_key());
        assert_eq!(balancer.envelope(), other.envelope());
        assert_ne!(balancer, other);
        assert_ne!(balancer.rule_version(), other.rule_version());
        assert_ne!(balancer.observation_key(), other.observation_key());
        assert_ne!(balancer.stable_id(), other.stable_id());
        Ok(())
    }
}
