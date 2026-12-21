use crate::evidence::fact::{
    FactError, Field, MAX_GENERATION_IDENTITY_BYTES, frame_into,
};
use inventory_core::inventory::ResourceKey;

const GENERATION_DOMAIN: u8 = 0xB2;

/// Encodes every ResourceKey component with a domain tag and canonical length
/// prefixes. Equal resource IDs therefore have distinct origin identities when
/// their account, region, or kind differs.
pub(super) fn generation_identity(
    resource: &ResourceKey,
) -> Result<([u8; MAX_GENERATION_IDENTITY_BYTES], usize), FactError> {
    let mut identity = [0u8; MAX_GENERATION_IDENTITY_BYTES];
    *identity.first_mut().ok_or(FactError::OutputTooSmall {
        needed: 1,
        available: 0,
    })? = GENERATION_DOMAIN;
    let mut len = 1usize;
    for field in [
        resource.account.as_str().as_bytes(),
        resource.region.as_str().as_bytes(),
        resource.kind.as_str().as_bytes(),
        resource.id.as_str().as_bytes(),
    ] {
        let capacity = identity.len();
        let output = identity.get_mut(len..).ok_or(FactError::OutputTooSmall {
            needed: len,
            available: capacity,
        })?;
        let written = frame_into(output, field, Field::GenerationIdentity)?;
        len = len.checked_add(written).ok_or(FactError::FieldTooLong {
            field: Field::GenerationIdentity,
            len: usize::MAX,
            max: MAX_GENERATION_IDENTITY_BYTES,
        })?;
    }
    Ok((identity, len))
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
        let (identity, len) = generation_identity(&resource)?;
        let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?;
        let envelope = Envelope::new(
            context,
            CoverageClass::Fresh,
            ReasonCode::None,
            1_000,
            1_000,
            AmountBasis::Gross { usd_micros: 4_200_000 },
        )?;
        Ok(Finding::new_with_generation(
            b"aiwbalancing02.zero_requests_over_window",
            b"1",
            resource.id.as_str().as_bytes(),
            &identity[..len],
            b"aws.cloudwatch.count.verified.requests",
            EvidenceReference::from_bytes([7; 32]),
            60,
            envelope,
        )?)
    }

    #[test]
    fn kind_changes_origin_identity_without_changing_subject_or_amount(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let balancer = finding_for_kind("AWS::ElasticLoadBalancingV2::LoadBalancer")?;
        let other = finding_for_kind("AWS::ElasticLoadBalancing::LoadBalancer")?;
        assert_eq!(balancer.subject_key(), other.subject_key());
        assert_eq!(balancer.envelope(), other.envelope());
        assert_ne!(balancer, other);
        assert_ne!(balancer.observation_key(), other.observation_key());
        assert_ne!(balancer.stable_id(), other.stable_id());
        Ok(())
    }
}
