use super::public::BalanceError;
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
    FactError, Finding, ReasonCode,
};
use inventory_core::inventory::ResourceKey;

const GENERATION_IDENTITY_BYTES: usize = 128;

const GENERATION_DOMAIN: u8 = 0xB2;

pub(super) fn generation_identity(
    resource: &ResourceKey,
) -> Result<([u8; GENERATION_IDENTITY_BYTES], usize), FactError> {
    let mut identity = [0u8; GENERATION_IDENTITY_BYTES];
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
        let field_len = field.len();
        let framed_len = 4usize
            .checked_add(field_len)
            .ok_or(FactError::FieldTooLong {
                field: crate::evidence::fact::Field::SubjectKey,
                len: usize::MAX,
                max: GENERATION_IDENTITY_BYTES,
            })?;
        let end = len.checked_add(framed_len).ok_or(FactError::FieldTooLong {
            field: crate::evidence::fact::Field::SubjectKey,
            len: usize::MAX,
            max: GENERATION_IDENTITY_BYTES,
        })?;
        if end > identity.len() {
            return Err(FactError::OutputTooSmall {
                needed: end,
                available: identity.len(),
            });
        }
        let field_len_u32 = u32::try_from(field_len).map_err(|_| FactError::FieldTooLong {
            field: crate::evidence::fact::Field::SubjectKey,
            len: field_len,
            max: GENERATION_IDENTITY_BYTES,
        })?;
        identity[len..len + 4].copy_from_slice(&field_len_u32.to_be_bytes());
        identity[len + 4..end].copy_from_slice(field);
        len = end;
    }
    Ok((identity, len))
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId};
    const _: () = ();

    fn finding_for_kind(kind: &str) -> Result<Finding, Box<dyn std::error::Error>> {
        let resource = ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse("us-east-1")?,
            kind: Kind::parse(kind)?,
            id: ResourceId::parse("net-prod")?,
        };
        let (_identity, _len) = generation_identity(&resource)?;
        let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?;
        let envelope = Envelope::new(
            context,
            CoverageClass::Fresh,
            ReasonCode::None,
            1_000,
            1_000,
            AmountBasis::Gross {
                usd_micros: 4_200_000,
            },
        )?;
        Ok(Finding::new(
            b"aiwbalancing02.zero_requests_over_window",
            b"1",
            resource.id.as_str().as_bytes(),
            b"aws.cloudwatch.count.verified.requests",
            EvidenceReference::from_bytes([7; 32]),
            60,
            envelope,
        )?)
    }

    #[test]
    fn kind_changes_origin_identity_without_changing_subject_or_amount()
    -> Result<(), Box<dyn std::error::Error>> {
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
